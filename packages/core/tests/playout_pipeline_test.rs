use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use localsound_core::audio_codec::{CHANNELS, OpusEncoderWrapper, RtpCursor};
use localsound_core::ffi_hooks::{
    clear_headless_controls, localsound_pause_stream, localsound_set_background_state, localsound_stop_stream,
    register_headless_background_state, register_headless_controls, register_headless_pause_flag,
    register_headless_stop_hook,
};
use localsound_core::http::guards::SessionCoordinator;
use localsound_core::model::{AudioPreset, DriftMode};
use localsound_core::playout::{
    AudioPlayoutBackend, BackgroundState, MockPlayoutBackend, UdpAudioReceiver, UdpReceiverConfig,
};

fn make_sine_pcm_20ms(freq_hz: f32, start_frame: usize) -> Vec<f32> {
    let frames = 960;
    let mut pcm = vec![0.0_f32; frames * CHANNELS];
    for i in 0..frames {
        let t = ((start_frame + i) as f32) / 48_000.0;
        let sample = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * 0.4;
        pcm[i * 2] = sample;
        pcm[i * 2 + 1] = sample;
    }
    pcm
}

fn send_opus_packet(
    tx_sock: &UdpSocket,
    dest: SocketAddr,
    encoder: &mut OpusEncoderWrapper,
    cursor: &mut RtpCursor,
    pcm: &[f32],
    is_silence: bool,
) {
    let mut opus_buf = [0u8; 1500];
    let opus_len = encoder.encode_frame(pcm, &mut opus_buf).expect("encode opus");
    let hdr = cursor.next_header(is_silence);
    let mut wire = [0u8; 1512];
    let wire_len = hdr.encode_into(&opus_buf[..opus_len], &mut wire).expect("encode rtp");
    tx_sock.send_to(&wire[..wire_len], dest).expect("send udp");
}

#[test]
fn udp_receiver_end_to_end_pipeline_and_underrun_silence_fill() {
    let coordinator = SessionCoordinator::default();
    let pending = coordinator.begin_pending("AA:BB:CC".to_string()).expect("begin pending");
    let session_token = pending.session_token;

    let background_state = BackgroundState::new(false);
    let cfg = UdpReceiverConfig::default();
    let (mut receiver, consumer) = UdpAudioReceiver::bind(
        "127.0.0.1:0".parse().expect("addr"),
        coordinator.clone(),
        background_state,
        cfg,
    )
    .expect("bind receiver");

    let rx_addr: SocketAddr = format!("127.0.0.1:{}", receiver.local_port()).parse().expect("rx addr");
    let _active = pending.promote_to_active(receiver.local_port()).expect("promote active");

    let mut backend = MockPlayoutBackend::new();
    backend
        .start(consumer, receiver.paused_flag(), receiver.underrun_counter())
        .expect("start mock playout");

    let tx_sock = UdpSocket::bind("127.0.0.1:0").expect("tx sock");
    let mut encoder = OpusEncoderWrapper::new(20, 128_000).expect("opus encoder");
    let mut cursor = RtpCursor::new(session_token, 20).expect("rtp cursor");

    // Send 8 frames (160 ms) to exceed the 50 ms initial Balanced20ms priming threshold.
    for i in 0..8 {
        let pcm = make_sine_pcm_20ms(440.0, i * 960);
        send_opus_packet(&tx_sock, rx_addr, &mut encoder, &mut cursor, &pcm, false);
    }

    // Wait briefly for loopback datagrams to reach the kernel socket buffer.
    let mut received_total = 0;
    for step in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(2));
        received_total += receiver.drain_socket((step as f64) * 20.0);
        if received_total >= 8 {
            break;
        }
    }
    assert_eq!(received_total, 8);

    // Advance several DSP ticks to push audio into SpscAudioRing.
    let mut pushed_total = 0usize;
    for _ in 0..6 {
        pushed_total += receiver.step_tick().expect("step tick");
    }
    assert!(pushed_total >= 960 * 2);

    // Drain through MockPlayoutBackend lock-free consumer.
    let mut playout_buf = vec![0.0_f32; 960 * 2];
    let read = backend.drain_interleaved(&mut playout_buf);
    assert_eq!(read, playout_buf.len());
    let energy: f32 = playout_buf.iter().map(|s| s.abs()).sum();
    assert!(energy > 10.0, "Expected decoded non-zero sine energy, got {energy}");

    // Drain until ring underflows and verify zero-fill + callback_underruns increment.
    let mut giant_buf = vec![1.0_f32; 24_000 * 2];
    let popped = backend.drain_interleaved(&mut giant_buf);
    assert!(popped < giant_buf.len());
    assert!(
        giant_buf[popped..].iter().all(|&s| s == 0.0),
        "Underrun tail must be strictly zero-filled"
    );
    let _ = receiver.step_tick();
    assert!(receiver.stats().callback_underruns >= 1);
    assert_eq!(receiver.stats().packets_received, 8);
}

#[test]
fn udp_receiver_rejects_wrong_or_expired_session_token() {
    let coordinator = SessionCoordinator::default();
    let pending = coordinator.begin_pending("SENDER1".to_string()).expect("begin pending");
    let valid_token = pending.session_token;
    let background_state = BackgroundState::new(false);
    let (mut receiver, _consumer) = UdpAudioReceiver::bind(
        "127.0.0.1:0".parse().expect("addr"),
        coordinator,
        background_state,
        UdpReceiverConfig::default(),
    )
    .expect("bind");

    let active = pending.promote_to_active(receiver.local_port()).expect("promote");
    let rx_addr: SocketAddr = format!("127.0.0.1:{}", receiver.local_port()).parse().expect("rx addr");
    let tx_sock = UdpSocket::bind("127.0.0.1:0").expect("tx sock");
    let mut encoder = OpusEncoderWrapper::new(20, 128_000).expect("opus encoder");
    let pcm = make_sine_pcm_20ms(440.0, 0);

    // Packet with bogus session token must be rejected.
    let mut bad_cursor = RtpCursor::new(valid_token.wrapping_add(99), 20).expect("bad cursor");
    send_opus_packet(&tx_sock, rx_addr, &mut encoder, &mut bad_cursor, &pcm, true);
    std::thread::sleep(std::time::Duration::from_millis(5));
    let accepted = receiver.drain_socket(0.0);
    assert_eq!(accepted, 0);
    assert_eq!(receiver.stats().packets_rejected_token, 1);
    assert_eq!(receiver.stats().packets_received, 0);

    // Dropping ActiveStreamGuard invalidates the token; subsequent packets must also reject.
    drop(active);
    let mut previously_valid_cursor = RtpCursor::new(valid_token, 20).expect("cursor");
    send_opus_packet(
        &tx_sock,
        rx_addr,
        &mut encoder,
        &mut previously_valid_cursor,
        &pcm,
        false,
    );
    std::thread::sleep(std::time::Duration::from_millis(5));
    let accepted_after_stop = receiver.drain_socket(20.0);
    assert_eq!(accepted_after_stop, 0);
    assert_eq!(receiver.stats().packets_rejected_token, 2);
}

#[test]
fn two_tier_jitter_ceiling_switches_with_background_state() {
    let coordinator = SessionCoordinator::default();
    let background = BackgroundState::new(false);

    // Balanced 20ms: foreground 120 ms <-> background/screen-off 200 ms.
    let (mut balanced_rx, _cons1) = UdpAudioReceiver::bind(
        "127.0.0.1:0".parse().expect("addr"),
        coordinator.clone(),
        background.clone(),
        UdpReceiverConfig {
            preset: AudioPreset::Balanced20ms,
            drift_mode: DriftMode::PiResampling,
            foreground_ceiling_ms: 120,
            ..Default::default()
        },
    )
    .expect("bind balanced");

    assert_eq!(balanced_rx.active_ceiling_ms(), 120);
    background.set(true);
    let _ = balanced_rx.step_tick().expect("step tick");
    assert_eq!(balanced_rx.active_ceiling_ms(), 200);
    background.set(false);
    let _ = balanced_rx.step_tick().expect("step tick");
    assert_eq!(balanced_rx.active_ceiling_ms(), 120);

    // LowLatency 10ms: strictly capped at preset ceiling (80 ms) even when backgrounded.
    let bg_low_latency = BackgroundState::new(false);
    let (mut low_latency_rx, _cons2) = UdpAudioReceiver::bind(
        "127.0.0.1:0".parse().expect("addr"),
        coordinator,
        bg_low_latency.clone(),
        UdpReceiverConfig {
            preset: AudioPreset::LowLatency10ms,
            drift_mode: DriftMode::PiResampling,
            foreground_ceiling_ms: 80,
            ..Default::default()
        },
    )
    .expect("bind low latency");

    assert_eq!(low_latency_rx.active_ceiling_ms(), 80);
    bg_low_latency.set(true);
    let _ = low_latency_rx.step_tick().expect("step tick");
    assert_eq!(low_latency_rx.active_ceiling_ms(), 80);
}

#[test]
fn headless_c_abi_pause_stop_and_background_hooks_control_receiver() {
    clear_headless_controls();

    let coordinator = SessionCoordinator::default();
    let pending = coordinator.begin_pending("PC-HEADLESS".to_string()).expect("pending");
    let background = BackgroundState::new(false);
    let (mut receiver, consumer) = UdpAudioReceiver::bind(
        "127.0.0.1:0".parse().expect("addr"),
        coordinator.clone(),
        background.clone(),
        UdpReceiverConfig::default(),
    )
    .expect("bind");
    let _active = pending.promote_to_active(receiver.local_port()).expect("active");

    let mut backend = MockPlayoutBackend::new();
    backend
        .start(consumer, receiver.paused_flag(), receiver.underrun_counter())
        .expect("start");

    let stopped_signal = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopped_clone = Arc::clone(&stopped_signal);

    register_headless_controls(coordinator.clone(), None);
    register_headless_background_state(Some(background.flag()));
    register_headless_pause_flag(Some(receiver.paused_flag()));
    register_headless_stop_hook(Some(Arc::new(move || {
        stopped_clone.store(true, Ordering::Release);
    })));

    // C-ABI background toggle updates active receiver ceiling cleanly.
    localsound_set_background_state(true);
    let _ = receiver.step_tick().expect("step");
    assert_eq!(receiver.active_ceiling_ms(), 200);
    localsound_set_background_state(false);
    let _ = receiver.step_tick().expect("step");
    assert_eq!(receiver.active_ceiling_ms(), 120);

    // C-ABI pause forces silence output on MockPlayoutBackend without tearing down session.
    assert!(localsound_pause_stream(true));
    let mut buf = vec![0.75_f32; 480];
    let drained_while_paused = backend.drain_interleaved(&mut buf);
    assert_eq!(drained_while_paused, 0);
    assert!(buf.iter().all(|&s| s == 0.0));
    assert!(coordinator.active_session_token().is_some());

    assert!(localsound_pause_stream(false));
    assert!(localsound_stop_stream());
    assert!(stopped_signal.load(Ordering::Acquire));
    assert!(coordinator.active_session_token().is_none());

    clear_headless_controls();
}
