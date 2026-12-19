use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};

use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use hyper::server::conn::http1;
use hyper_util::rt::TokioIo;
use hyper_util::service::TowerToHyperService;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio_rustls::TlsAcceptor;

use crate::crypto::{IdentityCert, build_server_config, sha256_der_upper_hex};
use crate::discovery::PeerStore;
use crate::error::LocalSoundError;
use crate::http::guards::{ActiveStreamGuard, SessionCoordinator};
use crate::model::{
    KeepaliveRequest, PeerIp, PrepareStreamRequest, PrepareStreamResponse, RegisterDto, StopStreamRequest, VerifiedPeer,
};

#[derive(Clone, Debug)]
struct TlsPeerContext {
    peer_addr: SocketAddr,
    client_cert_fingerprint: Option<String>,
}

pub type StreamPreparedHook = Arc<dyn Fn(&str, u32, &PrepareStreamRequest) -> crate::error::Result<u16> + Send + Sync>;
pub type StreamStoppedHook = Arc<dyn Fn() + Send + Sync>;

/// Shared state for the HTTPS control-plane server.
#[derive(Clone)]
pub struct ControlPlaneState {
    pub identity: IdentityCert,
    pub local_dto: RegisterDto,
    pub peer_store: PeerStore,
    pub coordinator: SessionCoordinator,
    pub active_guard: Arc<Mutex<Option<ActiveStreamGuard>>>,
    pub on_stream_prepared: Option<StreamPreparedHook>,
    pub on_stream_stopped: Option<StreamStoppedHook>,
}

impl ControlPlaneState {
    pub fn new(
        identity: IdentityCert,
        local_dto: RegisterDto,
        peer_store: PeerStore,
        coordinator: SessionCoordinator,
    ) -> Self {
        Self {
            identity,
            local_dto,
            peer_store,
            coordinator,
            active_guard: Arc::new(Mutex::new(None)),
            on_stream_prepared: None,
            on_stream_stopped: None,
        }
    }
}

/// Handle to a running HTTPS control-plane server.
pub struct ControlPlaneServer {
    pub local_addr: SocketAddr,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

impl ControlPlaneServer {
    /// Starts the HTTPS-only control-plane server on `bind_addr` (pass `0` port for ephemeral test port).
    pub async fn start(bind_addr: SocketAddr, state: ControlPlaneState) -> crate::error::Result<Self> {
        let server_cfg = build_server_config(&state.identity)?;
        let acceptor = TlsAcceptor::from(server_cfg);
        let listener = TcpListener::bind(bind_addr).await?;
        let local_addr = listener.local_addr()?;

        let (shutdown_tx, mut shutdown_rx) = oneshot::channel::<()>();
        let router = build_router(state);

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => {
                        break;
                    }
                    accepted = listener.accept() => {
                        let Ok((tcp_stream, peer_addr)) = accepted else {
                            continue;
                        };
                        let acceptor = acceptor.clone();
                        let app = router.clone();
                        tokio::spawn(async move {
                            // Plain HTTP connections fail the TLS handshake here and are dropped.
                            let Ok(tls_stream) = acceptor.accept(tcp_stream).await else {
                                return;
                            };
                            let (_, server_conn) = tls_stream.get_ref();
                            let client_cert_fingerprint = server_conn
                                .peer_certificates()
                                .and_then(|certs| certs.first())
                                .map(|cert| sha256_der_upper_hex(cert.as_ref()));

                            let ctx = TlsPeerContext {
                                peer_addr,
                                client_cert_fingerprint,
                            };
                            let svc = TowerToHyperService::new(app.layer(Extension(ctx)));
                            let io = TokioIo::new(tls_stream);
                            let _ = http1::Builder::new().serve_connection(io, svc).await;
                        });
                    }
                }
            }
        });

        Ok(Self {
            local_addr,
            shutdown_tx: Some(shutdown_tx),
        })
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for ControlPlaneServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn build_router(state: ControlPlaneState) -> Router {
    Router::new()
        .route("/api/localsend/v2/register", post(handle_register))
        .route("/api/localsend/v2/audio/prepare-stream", post(handle_prepare_stream))
        .route("/api/localsend/v2/audio/keepalive", post(handle_keepalive))
        .route("/api/localsend/v2/audio/stop", post(handle_stop))
        .with_state(state)
}

async fn handle_register(
    State(state): State<ControlPlaneState>,
    Extension(ctx): Extension<TlsPeerContext>,
    Json(payload): Json<RegisterDto>,
) -> std::result::Result<Json<RegisterDto>, (StatusCode, String)> {
    let Some(actual_fp) = ctx.client_cert_fingerprint else {
        return Err((StatusCode::FORBIDDEN, "Missing TLS client certificate".to_string()));
    };

    if !actual_fp.eq_ignore_ascii_case(&payload.fingerprint) {
        return Err((
            StatusCode::FORBIDDEN,
            format!(
                "TLS certificate fingerprint mismatch: cert={actual_fp}, payload={}",
                payload.fingerprint
            ),
        ));
    }

    let peer_ip = match ctx.peer_addr {
        SocketAddr::V4(v4) => PeerIp::V4 { addr: *v4.ip() },
        SocketAddr::V6(v6) => PeerIp::V6 {
            addr: *v6.ip(),
            scope_id: v6.scope_id(),
        },
    };

    state.peer_store.upsert_verified(VerifiedPeer {
        alias: payload.alias,
        version: payload.version,
        device_model: payload.device_model,
        device_type: payload.device_type,
        fingerprint: actual_fp,
        ip: peer_ip,
        port: payload.port,
        is_favorite: false,
        last_seen_epoch_ms: PeerStore::now_epoch_ms(),
    });

    Ok(Json(state.local_dto.clone()))
}

async fn handle_prepare_stream(
    State(state): State<ControlPlaneState>,
    Json(req): Json<PrepareStreamRequest>,
) -> std::result::Result<Json<PrepareStreamResponse>, (StatusCode, String)> {
    let pending = state
        .coordinator
        .begin_pending(req.sender_fingerprint.clone())
        .map_err(map_error_to_http)?;

    let receiver_udp_port = if let Some(ref hook) = state.on_stream_prepared {
        hook(&pending.session_id, pending.session_token, &req).map_err(map_error_to_http)?
    } else {
        // Allocate an ephemeral UDP media port when no external playout hook is attached.
        let udp_probe = UdpSocket::bind("0.0.0.0:0").map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let port = udp_probe
            .local_addr()
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
            .port();
        drop(udp_probe);
        port
    };

    let session_id = pending.session_id.clone();
    let session_token = pending.session_token;
    let active = pending.promote_to_active(receiver_udp_port).map_err(map_error_to_http)?;

    if let Ok(mut slot) = state.active_guard.lock() {
        *slot = Some(active);
    }

    Ok(Json(PrepareStreamResponse {
        session_id,
        session_token,
        receiver_udp_port,
        sample_rate_hz: req.sample_rate_hz,
        channels: req.channels,
        frame_duration_ms: req.frame_duration_ms,
    }))
}

async fn handle_keepalive(
    State(state): State<ControlPlaneState>,
    Json(req): Json<KeepaliveRequest>,
) -> std::result::Result<StatusCode, (StatusCode, String)> {
    state.coordinator.record_keepalive(&req).map_err(map_error_to_http)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn handle_stop(
    State(state): State<ControlPlaneState>,
    Json(req): Json<StopStreamRequest>,
) -> std::result::Result<StatusCode, (StatusCode, String)> {
    state
        .coordinator
        .stop_session(&req.session_id, req.session_token)
        .map_err(map_error_to_http)?;

    if let Ok(mut slot) = state.active_guard.lock() {
        *slot = None;
    }
    if let Some(ref hook) = state.on_stream_stopped {
        hook();
    }
    Ok(StatusCode::NO_CONTENT)
}

fn map_error_to_http(err: LocalSoundError) -> (StatusCode, String) {
    match err {
        LocalSoundError::SessionConflict => (StatusCode::CONFLICT, err.to_string()),
        LocalSoundError::ForegroundAcceptanceRequired => (StatusCode::ACCEPTED, err.to_string()),
        LocalSoundError::InvalidSessionToken => (StatusCode::UNAUTHORIZED, err.to_string()),
        LocalSoundError::TlsFingerprintMismatch { .. } | LocalSoundError::MissingClientCertificate => {
            (StatusCode::FORBIDDEN, err.to_string())
        }
        other => (StatusCode::BAD_REQUEST, other.to_string()),
    }
}
