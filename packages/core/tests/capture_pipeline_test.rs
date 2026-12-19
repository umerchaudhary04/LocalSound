#![cfg(all(feature = "audio-capture", feature = "jitter", feature = "http"))]

use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use localsound_core::audio_codec::{CHANNELS, OpusDecoderWrapper, RtpPacketRef};
use localsound_core::capture::{
    AudioCaptureBackend, CaptureEvent, CaptureTarget, CapturedBatchStatus, UdpAudioSender,
};
use localsound_core::error::{LocalSoundError, Result};
use localsound_core::http::SessionCoordinator;
use localsound_core::jitter::{ReceiverDspPipeline, SpscAudioRing};
use localsound_core::model::{AudioPreset, DriftMode};

const QPC_FREQ_10MHZ: u64 = 10_000_000;

struct MockCaptureBackend {
    is_aarch64: bool,
    qpc: u64,
    muted: Option<bool>,
    pid_exited: bool,
    events: Vec<CaptureEvent>,
    scripted: VecDeque<std::result::Result<(CapturedBatchStatus, Vec<f32>), LocalSoundError>>,
}

impl MockCaptureBackend {
    fn new(is_aarch64: bool) -> Self {
        Self {
            is_aarch64,
            qpc: 0,
            muted: Some(false),
            pid_exited: false,
            events: Vec::new(),
            scripted: VecDeque::new(),
        }
    }

    fn push_audio_sine(&mut self, frames_per_ch: usize, qpc_delta_ms: u64, discontinuity: bool) {
        self.qpc += qpc_delta_ms * 10_000;
        let mut pcm = vec![0.0f32; frames_per_ch * CHANNELS];
        for i in 0..frames_per_ch {
            let v = ((i as f32) * 0.08).sin() * 0.4;
            pcm[i * 2] = v;
            pcm[i * 2 + 1] = -v;
        }
        self.scripted.push_back(Ok((
            CapturedBatchStatus::Audio {
                qpc_position: self.qpc,
                data_discontinuity: discontinuity,
            },
            pcm,
        )));
    }

    fn push_empty(&mut self, elapsed_ms: u64, meter_peak: Option<f32>) {
        self.qpc += elapsed_ms * 10_000;
        self.scripted.push_back(Ok((
            CapturedBatchStatus::Empty {
                current_qpc: self.qpc,
                elapsed_ms,
                meter_peak,
            },
            Vec::new(),
        )));
    }

    fn push_exclusive_conflict(&mut self, elapsed_ms: u64) {
        self.qpc += elapsed_ms * 10_000;
        self.scripted
            .push_back(Err(LocalSoundError::ExclusiveModeConflict("AUDCLNT_E_DEVICE_IN_USE".to_string())));
    }
}

impl AudioCaptureBackend for MockCaptureBackend {
    fn start(&mut self, _frame_duration_ms: u16, _target: CaptureTarget) -> Result<()> {
        Ok(())
    }

    fn stop(&mut self) {}

    fn is_aarch64_host(&self) -> bool {
        self.is_aarch64
    }

    fn qpc_frequency_hz(&self) -> u64 {
        QPC_FREQ_10MHZ
    }

    fn current_qpc(&self) -> u64 {
        self.qpc
    }

    fn poll_batch(&mut self, pcm_out: &mut Vec<f32>) -> Result<CapturedBatchStatus> {
        let Some(next) = self.scripted.pop_front() else {
            return Ok(CapturedBatchStatus::Empty {
                current_qpc: self.qpc,
                elapsed_ms: 0,
                meter_peak: None,
            });
        };
        let (status, pcm) = next?;
        pcm_out.extend_from_slice(&pcm);
        Ok(status)
    }

    fn is_hardware_muted(&mut self) -> Option<bool> {
        self.muted
    }

    fn is_target_process_exited(&mut self) -> bool {
        self.pid_exited
    }

    fn take_events(&mut self) -> Vec<CaptureEvent> {
        std::mem::take(&mut self.events)
    }
}

fn recv_all_packets(rx_sock: &UdpSocket) -> Vec<Vec<u8>> {
    rx_sock.set_nonblocking(true).unwrap();
    let mut out = Vec::new();
    let mut buf = [0u8; 2048];
    while let Ok((n, _)) = rx_sock.recv_from(&mut buf) {
        out.push(buf[..n].to_vec());
    }
    out
}

#[test]
fn silence_gap_qpc_cadence_and_discontinuity_preserve_strict_rtp_monotonicity() {
    let tx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_addr: SocketAddr = rx_sock.local_addr().unwrap();

    let mut backend = MockCaptureBackend::new(false);
    let mut sender = UdpAudioSender::new(tx_sock, rx_addr, 777, 20, 192_000, &backend, CaptureTarget::DefaultOutput).unwrap();

    // 2 active frames (40 ms), then 3 empty 20 ms polls (60 ms silence), then a 100 ms stall
    // before audio resumes with AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.
    backend.push_audio_sine(960, 20, false);
    backend.push_audio_sine(960, 20, false);
    backend.push_empty(20, Some(0.0));
    backend.push_empty(20, Some(0.0));
    backend.push_empty(20, Some(0.0));
    backend.push_audio_sine(960, 120, true); // 100 ms silent gap + 20 ms resumed audio

    for _ in 0..6 {
        let _ = sender.step_backend(&mut backend).unwrap();
    }

    let packets = recv_all_packets(&rx_sock);
    assert_eq!(packets.len(), 11); // 2 audio + 3 polled silence + 5 discontinuity-reconciled silence + 1 resumed audio

    for (idx, raw) in packets.iter().enumerate() {
        let pkt = RtpPacketRef::parse(raw).unwrap();
        assert_eq!(pkt.header.sequence_number, idx as u16);
        assert_eq!(pkt.header.timestamp, (idx as u32) * 960);
        assert_eq!(pkt.header.session_token, 777);
        let expect_silence = (2..10).contains(&idx);
        assert_eq!(pkt.header.is_silence(), expect_silence, "frame {idx} silence flag mismatch");
    }
}

#[test]
fn hardware_mute_and_exclusive_mode_conflict_emit_telemetry_and_recover() {
    let tx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_addr = rx_sock.local_addr().unwrap();

    let mut backend = MockCaptureBackend::new(false);
    let mut sender = UdpAudioSender::new(tx_sock, rx_addr, 55, 20, 128_000, &backend, CaptureTarget::DefaultOutput).unwrap();

    backend.muted = Some(true);
    backend.push_exclusive_conflict(20);
    let sent_conflict = sender.step_backend(&mut backend).unwrap();
    assert_eq!(sent_conflict, 1); // Keeps streaming silence while conflicted

    let ka = sender.keepalive_telemetry();
    assert!(ka.pc_muted);
    assert!(ka.device_error.is_some());

    let events = sender.drain_events();
    assert!(events.iter().any(|e| matches!(e, CaptureEvent::HardwareMuted(true))));
    assert!(events.iter().any(|e| matches!(e, CaptureEvent::ExclusiveModeConflict { .. })));

    // Recovery: unmute + valid audio clears device_error cleanly.
    backend.muted = Some(false);
    backend.push_audio_sine(960, 20, false);
    let sent_ok = sender.step_backend(&mut backend).unwrap();
    assert_eq!(sent_ok, 1);

    let ka_after = sender.keepalive_telemetry();
    assert!(!ka_after.pc_muted);
    assert!(ka_after.device_error.is_none());
}

#[test]
fn arm64_mixer_bypass_heuristic_triggers_after_3s_empty_or_nonzero_peak_meter() {
    let tx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_addr = rx_sock.local_addr().unwrap();

    let mut backend = MockCaptureBackend::new(true);
    let mut sender = UdpAudioSender::new(tx_sock, rx_addr, 88, 20, 192_000, &backend, CaptureTarget::DefaultOutput).unwrap();

    // 3,020 ms of empty capture while peak meter reports > 0.0 -> must trigger warning and keep streaming silence.
    backend.push_empty(1_500, Some(0.25));
    let _ = sender.step_backend(&mut backend).unwrap();
    assert!(!sender.keepalive_telemetry().arm64_bypass_suspected);

    backend.push_empty(1_520, Some(0.35));
    let _ = sender.step_backend(&mut backend).unwrap();
    assert!(sender.keepalive_telemetry().arm64_bypass_suspected);

    let events = sender.drain_events();
    assert!(events.iter().any(|e| matches!(e, CaptureEvent::Arm64MixerBypassSuspected { .. })));
    assert!(sender.silence_packets_sent() > 0);
}

#[test]
fn target_process_exited_streams_silence_without_default_fallback() {
    let tx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_addr = rx_sock.local_addr().unwrap();

    let target = CaptureTarget::ProcessTree {
        pid: 4242,
        include_tree: true,
    };
    let mut backend = MockCaptureBackend::new(false);
    let mut sender = UdpAudioSender::new(tx_sock, rx_addr, 99, 10, 192_000, &backend, target).unwrap();

    backend.push_audio_sine(480, 10, false);
    let _ = sender.step_backend(&mut backend).unwrap();

    backend.pid_exited = true;
    backend.push_empty(10, Some(0.0));
    backend.push_empty(10, Some(0.0));
    let _ = sender.step_backend(&mut backend).unwrap();
    let _ = sender.step_backend(&mut backend).unwrap();

    assert!(sender.keepalive_telemetry().target_pid_exited);
    let events = sender.drain_events();
    assert!(events.contains(&CaptureEvent::TargetProcessExited { pid: 4242 }));
    assert!(!events.iter().any(|e| matches!(e, CaptureEvent::DefaultDeviceRerouted { .. })));
    assert_eq!(sender.silence_packets_sent(), 2);
}

#[test]
fn end_to_end_capture_opus_rtp_udp_to_receiver_dsp_roundtrip() {
    let coordinator = SessionCoordinator::default();
    let pending = coordinator.begin_pending("PC_FP".to_string()).unwrap();
    let token = pending.session_token;
    let _active_guard = pending.promote_to_active(0).unwrap();

    let tx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    rx_sock.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    let rx_addr = rx_sock.local_addr().unwrap();

    let mut backend = MockCaptureBackend::new(false);
    let mut sender = UdpAudioSender::new(tx_sock, rx_addr, token, 20, 192_000, &backend, CaptureTarget::DefaultOutput).unwrap();

    for _ in 0..4 {
        backend.push_audio_sine(960, 20, false);
        let sent = sender.step_backend(&mut backend).unwrap();
        assert_eq!(sent, 1);
    }

    let (producer, mut consumer) = SpscAudioRing::with_frame_capacity(8192);
    let decoder = OpusDecoderWrapper::new().unwrap();
    let mut rx_pipeline = ReceiverDspPipeline::new(
        decoder,
        producer,
        AudioPreset::Balanced20ms,
        DriftMode::PiResampling,
        120,
        64,
    );

    let packets = recv_all_packets(&rx_sock);
    assert_eq!(packets.len(), 4);

    for (idx, raw) in packets.iter().enumerate() {
        let pkt = RtpPacketRef::parse(raw).unwrap();
        pkt.validate_against_coordinator(&coordinator).unwrap();
        let _ = rx_pipeline.ingest_packet(pkt.header.sequence_number, pkt.header.timestamp, pkt.payload, (idx as f64) * 20.0);
    }

    let pushed = rx_pipeline.step_playout_tick().unwrap();
    assert!(pushed >= 960 * CHANNELS);

    let mut out_pcm = vec![0.0f32; 960 * CHANNELS];
    let popped = consumer.pop_interleaved(&mut out_pcm);
    assert_eq!(popped, out_pcm.len());
    assert!(out_pcm.iter().any(|s| s.abs() > 0.01), "Decoded PCM should contain the sine signal");
}
