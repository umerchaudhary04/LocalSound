#![cfg(all(target_os = "windows", feature = "audio-capture"))]

use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

use localsound_core::audio_codec::RtpPacketRef;
use localsound_core::capture::windows::WasapiCaptureBackend;
use localsound_core::capture::{AudioCaptureBackend, CaptureTarget, UdpAudioSender};

#[test]
fn windows_wasapi_loopback_smoke_across_idle_silence_and_packets() {
    let mut backend = WasapiCaptureBackend::new();
    if let Err(err) = backend.start(20, CaptureTarget::DefaultOutput) {
        eprintln!("Skipping WASAPI hardware smoke test (no active render endpoint or locked): {err}");
        return;
    }

    let tx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let rx_sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    rx_sock.set_nonblocking(true).unwrap();
    let rx_addr = rx_sock.local_addr().unwrap();

    let mut sender = UdpAudioSender::new(tx_sock, rx_addr, 31337, 20, 192_000, &backend, CaptureTarget::DefaultOutput).unwrap();

    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(260) {
        let _ = sender.step_backend(&mut backend).unwrap();
    }
    backend.stop();

    let mut buf = [0u8; 2048];
    let mut count = 0u64;
    let mut last_seq: Option<u16> = None;
    let mut last_ts: Option<u32> = None;

    while let Ok((n, _)) = rx_sock.recv_from(&mut buf) {
        let pkt = RtpPacketRef::parse(&buf[..n]).unwrap();
        assert_eq!(pkt.header.session_token, 31337);
        if let Some(prev) = last_seq {
            assert_eq!(pkt.header.sequence_number, prev.wrapping_add(1));
        }
        if let Some(prev_ts) = last_ts {
            assert_eq!(pkt.header.timestamp, prev_ts.wrapping_add(960));
        }
        last_seq = Some(pkt.header.sequence_number);
        last_ts = Some(pkt.header.timestamp);
        count += 1;
    }

    assert!(count >= 5, "Expected >= 5 synthesized/captured RTP packets in 260 ms, got {count}");
    let _telemetry = sender.keepalive_telemetry();
}
