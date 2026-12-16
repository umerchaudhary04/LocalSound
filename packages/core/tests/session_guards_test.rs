#![cfg(feature = "http")]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use localsound_core::crypto::IdentityCert;
use localsound_core::discovery::PeerStore;
use localsound_core::error::LocalSoundError;
use localsound_core::ffi_hooks::{clear_headless_controls, localsound_pause_stream, localsound_stop_stream, register_headless_controls};
use localsound_core::http::client::{prepare_stream, send_keepalive, send_stop};
use localsound_core::http::{
    ControlPlaneServer, ControlPlaneState, MobileForegroundGate, SessionCoordinator, SessionState,
};
use localsound_core::model::{
    AudioPreset, DeviceType, KeepaliveRequest, KeepaliveTelemetry, PeerIp, PrepareStreamRequest, RegisterDto,
    StopStreamRequest, VerifiedPeer,
};

struct ToggleForegroundGate {
    ready: AtomicBool,
    notified: AtomicBool,
}

impl MobileForegroundGate for ToggleForegroundGate {
    fn is_foreground_ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    fn notify_incoming_request(&self, _sender_fingerprint: &str) {
        self.notified.store(true, Ordering::Release);
    }
}

fn make_dto(alias: &str, fp: &str, port: u16) -> RegisterDto {
    RegisterDto {
        alias: alias.to_string(),
        version: "2.2".to_string(),
        device_model: None,
        device_type: DeviceType::Mobile,
        fingerprint: fp.to_string(),
        port,
        protocol: "https".to_string(),
        download: false,
        announce: Some(false),
    }
}

#[test]
fn pending_and_active_raii_guards_enforce_single_session() {
    let coordinator = SessionCoordinator::default();
    let pending = coordinator.begin_pending("FP_A".to_string()).unwrap();

    // Concurrent acquire must fail with SessionConflict.
    assert!(matches!(
        coordinator.begin_pending("FP_B".to_string()),
        Err(LocalSoundError::SessionConflict)
    ));

    // Dropping PendingAudioSessionGuard releases back to Idle.
    drop(pending);
    assert!(matches!(coordinator.snapshot(), SessionState::Idle));

    let pending2 = coordinator.begin_pending("FP_A".to_string()).unwrap();
    let active = pending2.promote_to_active(41234).unwrap();
    assert!(matches!(
        coordinator.begin_pending("FP_B".to_string()),
        Err(LocalSoundError::SessionConflict)
    ));

    // Dropping ActiveStreamGuard resets back to Idle.
    drop(active);
    assert!(matches!(coordinator.snapshot(), SessionState::Idle));
}

#[test]
fn option_a_background_gate_rejects_silent_start_and_notifies() {
    let gate = Arc::new(ToggleForegroundGate {
        ready: AtomicBool::new(false),
        notified: AtomicBool::new(false),
    });
    let coordinator = SessionCoordinator::new(gate.clone());

    let res = coordinator.begin_pending("SENDER_FP".to_string());
    assert!(matches!(res, Err(LocalSoundError::ForegroundAcceptanceRequired)));
    assert!(gate.notified.load(Ordering::Acquire));

    gate.ready.store(true, Ordering::Release);
    let _pending = coordinator.begin_pending("SENDER_FP".to_string()).unwrap();
}

#[tokio::test]
async fn http_prepare_keepalive_stop_and_headless_c_hooks() {
    let receiver_id = IdentityCert::generate_self_signed("mobile-rx").unwrap();
    let sender_id = IdentityCert::generate_self_signed("pc-tx").unwrap();
    let store = PeerStore::new();
    let coordinator = SessionCoordinator::default();
    let state = ControlPlaneState::new(
        receiver_id.clone(),
        make_dto("Pixel", &receiver_id.fingerprint, 53317),
        store,
        coordinator.clone(),
    );

    register_headless_controls(coordinator.clone(), Some(Arc::clone(&state.active_guard)));

    let server = ControlPlaneServer::start(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), state)
        .await
        .unwrap();

    let receiver_peer = VerifiedPeer {
        alias: "Pixel".to_string(),
        version: "2.2".to_string(),
        device_model: None,
        device_type: DeviceType::Mobile,
        fingerprint: receiver_id.fingerprint.clone(),
        ip: PeerIp::V4 { addr: Ipv4Addr::LOCALHOST },
        port: server.local_addr.port(),
        is_favorite: false,
        last_seen_epoch_ms: 0,
    };

    let req = PrepareStreamRequest {
        sender_fingerprint: sender_id.fingerprint.clone(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_duration_ms: 20,
        bitrate_kbps: 192,
        preset: AudioPreset::Balanced20ms,
    };

    let resp = prepare_stream(&receiver_peer, &sender_id, &req).await.unwrap();
    assert!(resp.receiver_udp_port > 0);

    // Second concurrent prepare-stream must return HTTP 409 Conflict.
    let conflict = prepare_stream(&receiver_peer, &sender_id, &req).await;
    assert!(matches!(conflict, Err(LocalSoundError::SessionConflict)));

    // Keepalive with wrong token is rejected.
    let bad_ka = send_keepalive(
        &receiver_peer,
        &sender_id,
        &KeepaliveRequest {
            session_id: resp.session_id.clone(),
            session_token: resp.session_token.wrapping_add(99),
            telemetry: KeepaliveTelemetry::default(),
        },
    )
    .await;
    assert!(matches!(bad_ka, Err(LocalSoundError::InvalidSessionToken)));

    // Valid keepalive succeeds and propagates telemetry.
    send_keepalive(
        &receiver_peer,
        &sender_id,
        &KeepaliveRequest {
            session_id: resp.session_id.clone(),
            session_token: resp.session_token,
            telemetry: KeepaliveTelemetry {
                pc_muted: true,
                arm64_bypass_suspected: false,
                target_pid_exited: false,
                device_error: None,
            },
        },
    )
    .await
    .unwrap();

    if let SessionState::Active(info) = coordinator.snapshot() {
        assert!(info.last_telemetry.pc_muted);
    } else {
        panic!("Expected Active session");
    }

    // Headless C-ABI pause hook updates active state without Flutter UI attached.
    assert!(localsound_pause_stream(true));
    if let SessionState::Active(info) = coordinator.snapshot() {
        assert!(info.paused);
    } else {
        panic!("Expected Active session");
    }

    // Headless C-ABI stop hook tears down session; subsequent prepare-stream succeeds.
    assert!(localsound_stop_stream());
    assert!(matches!(coordinator.snapshot(), SessionState::Idle));

    let resp2 = prepare_stream(&receiver_peer, &sender_id, &req).await.unwrap();
    send_stop(
        &receiver_peer,
        &sender_id,
        &StopStreamRequest {
            session_id: resp2.session_id,
            session_token: resp2.session_token,
        },
    )
    .await
    .unwrap();
    assert!(matches!(coordinator.snapshot(), SessionState::Idle));

    clear_headless_controls();
}
