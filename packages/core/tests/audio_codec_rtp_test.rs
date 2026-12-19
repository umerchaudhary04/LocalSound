#![cfg(all(feature = "audio-codec", feature = "http"))]

use localsound_core::audio_codec::{
    CHANNELS, MAX_BITRATE_BPS, MIN_BITRATE_BPS, OpusDecoderWrapper, OpusEncoderWrapper, RTP_HEADER_LEN, RTP_VERSION,
    RtpCursor, RtpHeader, RtpPacketRef, rtp_flags,
};
use localsound_core::error::LocalSoundError;
use localsound_core::http::SessionCoordinator;

#[test]
fn rtp_header_12_byte_roundtrip_and_malformed_rejection() {
    let header = RtpHeader {
        version: RTP_VERSION,
        flags: rtp_flags::SILENCE | rtp_flags::FRAME_10MS,
        sequence_number: 0x1234,
        timestamp: 0xAABB_CCDD,
        session_token: 0x5566_7788,
    };
    let payload = [0x01u8, 0x02, 0x03, 0x04];
    let mut wire = [0u8; RTP_HEADER_LEN + 4];
    let len = header.encode_into(&payload, &mut wire).unwrap();
    assert_eq!(len, 16);

    let parsed = RtpPacketRef::parse(&wire).unwrap();
    assert_eq!(parsed.header, header);
    assert!(parsed.header.is_silence());
    assert_eq!(parsed.header.frame_duration_ms(), 10);
    assert_eq!(parsed.payload, &payload);

    assert!(matches!(
        RtpPacketRef::parse(&wire[..11]),
        Err(LocalSoundError::MalformedRtpPacket(_))
    ));

    let mut bad_ver = wire;
    bad_ver[0] = 9;
    assert!(matches!(
        RtpPacketRef::parse(&bad_ver),
        Err(LocalSoundError::MalformedRtpPacket(_))
    ));
}

#[test]
fn rtp_cursor_enforces_strict_monotonic_48khz_cadence_and_qpc_reconciliation() {
    let mut cursor_10 = RtpCursor::new(42, 10).unwrap();
    let h0 = cursor_10.next_header(false);
    let h1 = cursor_10.next_header(true);
    let h2 = cursor_10.next_header(false);

    assert_eq!(h0.sequence_number, 0);
    assert_eq!(h0.timestamp, 0);
    assert!(!h0.is_silence());

    assert_eq!(h1.sequence_number, 1);
    assert_eq!(h1.timestamp, 480);
    assert!(h1.is_silence());

    assert_eq!(h2.sequence_number, 2);
    assert_eq!(h2.timestamp, 960);
    assert_eq!(cursor_10.total_emitted_samples(), 1_440);

    // If QPC advanced to 2_400 samples while 1_440 were already synthesized, reconcile with 2 more 10 ms frames.
    assert_eq!(cursor_10.missing_silence_frames_for_qpc_target(2_400), 2);

    let mut cursor_20 = RtpCursor::new(42, 20).unwrap();
    assert_eq!(cursor_20.next_header(false).timestamp, 0);
    assert_eq!(cursor_20.next_header(true).timestamp, 960);
    assert_eq!(cursor_20.next_header(false).timestamp, 1_920);
}

#[test]
fn rtp_session_token_validates_against_active_stream_guard() {
    let coordinator = SessionCoordinator::default();
    let pending = coordinator.begin_pending("SENDER_FP".to_string()).unwrap();
    let token = pending.session_token;
    let active_guard = pending.promote_to_active(50000).unwrap();

    let mut cursor = RtpCursor::new(token, 20).unwrap();
    let hdr = cursor.next_header(false);
    let mut buf = [0u8; RTP_HEADER_LEN + 2];
    hdr.encode_into(&[0xAA, 0xBB], &mut buf).unwrap();

    let packet = RtpPacketRef::parse(&buf).unwrap();
    packet.validate_against_coordinator(&coordinator).unwrap();

    let mut wrong = buf;
    wrong[8..12].copy_from_slice(&token.wrapping_add(1).to_be_bytes());
    let bad_packet = RtpPacketRef::parse(&wrong).unwrap();
    assert!(matches!(
        bad_packet.validate_against_coordinator(&coordinator),
        Err(LocalSoundError::InvalidSessionToken)
    ));

    // Dropping ActiveStreamGuard immediately invalidates subsequent media packets.
    drop(active_guard);
    assert!(matches!(
        packet.validate_against_coordinator(&coordinator),
        Err(LocalSoundError::InvalidSessionToken)
    ));
}

#[test]
fn opus_encode_decode_silence_and_plc_across_presets() {
    for &(frame_ms, bitrate) in &[(10u16, MIN_BITRATE_BPS), (20u16, MAX_BITRATE_BPS)] {
        let samples_per_ch = usize::from(frame_ms) * 48;
        let mut encoder = OpusEncoderWrapper::new(frame_ms, bitrate).unwrap();
        let mut decoder = OpusDecoderWrapper::new().unwrap();

        let mut sine = vec![0.0f32; samples_per_ch * CHANNELS];
        for i in 0..samples_per_ch {
            let v = ((i as f32) * 0.05).sin() * 0.3;
            sine[i * 2] = v;
            sine[i * 2 + 1] = -v;
        }

        let mut encoded = [0u8; 1500];
        let enc_len = encoder.encode_frame(&sine, &mut encoded).unwrap();
        assert!(enc_len > 0);

        let mut decoded = vec![0.0f32; samples_per_ch * CHANNELS];
        let dec_samples = decoder.decode_frame(&encoded[..enc_len], &mut decoded).unwrap();
        assert_eq!(dec_samples, samples_per_ch);
        assert!(decoded.iter().all(|s| s.is_finite()));

        // Continuous silence frame encoding (DTX disabled -> non-empty valid Opus packet).
        let silence_len = encoder.encode_silence_frame(&mut encoded).unwrap();
        assert!(silence_len > 0);
        let silence_dec = decoder.decode_frame(&encoded[..silence_len], &mut decoded).unwrap();
        assert_eq!(silence_dec, samples_per_ch);

        // Built-in Opus PLC on missing packet.
        let plc_samples = decoder.decode_plc(samples_per_ch, &mut decoded).unwrap();
        assert_eq!(plc_samples, samples_per_ch);
        assert!(decoded.iter().all(|s| s.is_finite()));
    }
}
