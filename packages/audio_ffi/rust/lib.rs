mod frb_generated;

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

use localsound_core::crypto::IdentityCert;
use localsound_core::discovery::PeerStore;
use localsound_core::ffi_hooks::{clear_headless_controls, register_headless_controls};
use localsound_core::http::client::register_with_peer;
use localsound_core::http::{ControlPlaneServer, ControlPlaneState, SessionCoordinator};
use localsound_core::model::{DeviceType, PeerIp, RegisterDto};
use localsound_core::multicast::{DEFAULT_PORT, bind_multicast_sockets};

/// Summary returned to Dart after initializing `localsound_core` inside the dedicated FRB worker.
#[derive(Debug, Clone)]
pub struct FfiInitResult {
    pub local_fingerprint: String,
    pub multicast_warning: Option<String>,
}

/// Immutable peer summary projected from `discovery/store.rs` across FRB.
#[derive(Debug, Clone)]
pub struct FfiPeerSummary {
    pub alias: String,
    pub fingerprint: String,
    pub ip: String,
    pub port: u16,
    pub is_favorite: bool,
}

struct CoreRuntime {
    tokio_rt: tokio::runtime::Runtime,
    identity: IdentityCert,
    local_dto: RegisterDto,
    peer_store: PeerStore,
    _server: ControlPlaneServer,
}

static CORE_RUNTIME: OnceLock<RwLock<Option<CoreRuntime>>> = OnceLock::new();

fn runtime_slot() -> &'static RwLock<Option<CoreRuntime>> {
    CORE_RUNTIME.get_or_init(|| RwLock::new(None))
}

/// Initializes `localsound_core` (identity cert, HTTPS control plane, graceful multicast bind)
/// inside the dedicated FRB worker isolate.
pub fn init_core_state(alias: String, port: u16, is_mobile_receiver: bool) -> Result<FfiInitResult, String> {
    let tokio_rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Failed to create Tokio runtime: {e}"))?;

    let identity = IdentityCert::generate_self_signed(&alias).map_err(|e| e.to_string())?;
    let local_fingerprint = identity.fingerprint.clone();
    let effective_port = if port == 0 { DEFAULT_PORT } else { port };

    let local_dto = RegisterDto {
        alias,
        version: "2.2".to_string(),
        device_model: None,
        device_type: if is_mobile_receiver {
            DeviceType::Mobile
        } else {
            DeviceType::Desktop
        },
        fingerprint: local_fingerprint.clone(),
        port: effective_port,
        protocol: "https".to_string(),
        download: false,
        announce: Some(true),
    };

    let peer_store = PeerStore::new();
    let coordinator = SessionCoordinator::default();
    let state = ControlPlaneState::new(identity.clone(), local_dto.clone(), peer_store.clone(), coordinator.clone());
    register_headless_controls(coordinator, Some(Arc::clone(&state.active_guard)));

    let bind_addr = SocketAddr::from(([0, 0, 0, 0], port));
    let server = tokio_rt
        .block_on(ControlPlaneServer::start(bind_addr, state))
        .map_err(|e| e.to_string())?;

    let multicast_outcome = tokio_rt.block_on(async { bind_multicast_sockets(effective_port) });
    let multicast_warning = if multicast_outcome.is_degraded() {
        Some(multicast_outcome.warnings.join("; "))
    } else {
        None
    };

    if let Ok(mut guard) = runtime_slot().write() {
        *guard = Some(CoreRuntime {
            tokio_rt,
            identity,
            local_dto,
            peer_store,
            _server: server,
        });
    }

    Ok(FfiInitResult {
        local_fingerprint,
        multicast_warning,
    })
}

/// Returns verified peers from `localsound_core`'s canonical `discovery/store.rs`.
pub fn list_verified_peers() -> Vec<FfiPeerSummary> {
    let Ok(guard) = runtime_slot().read() else {
        return Vec::new();
    };
    let Some(rt) = guard.as_ref() else {
        return Vec::new();
    };
    rt.peer_store
        .list()
        .into_iter()
        .map(|peer| FfiPeerSummary {
            alias: peer.alias,
            fingerprint: peer.fingerprint,
            ip: peer.ip.ip().to_string(),
            port: peer.port,
            is_favorite: peer.is_favorite,
        })
        .collect()
}

/// Manually probes an IP/port via HTTPS `POST /api/localsend/v2/register` (no multicast needed).
pub fn probe_manual_peer(ip: String, port: u16) -> Result<FfiPeerSummary, String> {
    let parsed_ip: IpAddr = ip.parse().map_err(|e| format!("Invalid IP address '{ip}': {e}"))?;
    let peer_ip = PeerIp::from_ip(parsed_ip, 0);
    let target_addr = peer_ip.to_socket_addr(port);

    let guard = runtime_slot()
        .read()
        .map_err(|_| "Core runtime lock poisoned".to_string())?;
    let rt = guard
        .as_ref()
        .ok_or_else(|| "Core runtime is not initialized".to_string())?;

    let verified = rt
        .tokio_rt
        .block_on(tokio::time::timeout(
            Duration::from_secs(3),
            register_with_peer(target_addr, peer_ip, &rt.identity, &rt.local_dto, None, &rt.peer_store),
        ))
        .map_err(|_| format!("Timed out probing {target_addr}"))?
        .map_err(|e| e.to_string())?;

    Ok(FfiPeerSummary {
        alias: verified.alias,
        fingerprint: verified.fingerprint,
        ip: verified.ip.ip().to_string(),
        port: verified.port,
        is_favorite: verified.is_favorite,
    })
}

/// Deterministically shuts down the Rust control plane and clears headless hooks.
pub fn shutdown_core() {
    clear_headless_controls();
    if let Ok(mut guard) = runtime_slot().write() {
        *guard = None;
    }
}
