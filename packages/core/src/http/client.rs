use std::net::SocketAddr;

use axum::http::{Request, StatusCode};
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use crate::crypto::{IdentityCert, build_client_config};
use crate::discovery::PeerStore;
use crate::error::{LocalSoundError, Result};
use crate::model::{
    KeepaliveRequest, PeerIp, PrepareStreamRequest, PrepareStreamResponse, RegisterDto, StopStreamRequest, VerifiedPeer,
};

/// Sends an HTTPS POST JSON request to `target_addr` (preserving IPv6 `scope_id`), verifying
/// the server's TLS certificate fingerprint when pinned and returning `(status, body_bytes, observed_fp)`.
pub async fn post_https_json<Req: Serialize>(
    target_addr: SocketAddr,
    path: &str,
    identity: &IdentityCert,
    expected_server_fingerprint: Option<String>,
    payload: &Req,
) -> Result<(StatusCode, Vec<u8>, Option<String>)> {
    let (client_cfg, observed_fp) = build_client_config(identity, expected_server_fingerprint)?;
    let connector = TlsConnector::from(client_cfg);

    let tcp = TcpStream::connect(target_addr).await?;
    let server_name = ServerName::try_from("localhost")
        .map_err(|e| LocalSoundError::Crypto(e.to_string()))?
        .to_owned();

    let tls = connector
        .connect(server_name, tcp)
        .await
        .map_err(|e| LocalSoundError::Crypto(format!("TLS handshake failed with {target_addr}: {e}")))?;

    let io = TokioIo::new(tls);
    let (mut sender, conn) = http1::handshake(io)
        .await
        .map_err(|e| LocalSoundError::InvalidState(format!("HTTP/1.1 handshake error: {e}")))?;

    tokio::spawn(async move {
        let _ = conn.await;
    });

    let json_bytes = serde_json::to_vec(payload).map_err(|e| LocalSoundError::InvalidState(e.to_string()))?;
    let req = Request::builder()
        .method("POST")
        .uri(path)
        .header("Host", target_addr.ip().to_string())
        .header("Content-Type", "application/json")
        .body(Full::new(Bytes::from(json_bytes)))
        .map_err(|e| LocalSoundError::InvalidState(e.to_string()))?;

    let resp = sender
        .send_request(req)
        .await
        .map_err(|e| LocalSoundError::InvalidState(format!("HTTPS request error: {e}")))?;

    let status = resp.status();
    let body = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| LocalSoundError::InvalidState(e.to_string()))?
        .to_bytes()
        .to_vec();

    let observed = observed_fp.lock().ok().and_then(|g| g.clone());
    Ok((status, body, observed))
}

fn parse_json_response<Resp: DeserializeOwned>(status: StatusCode, body: &[u8]) -> Result<Resp> {
    if status == StatusCode::CONFLICT {
        return Err(LocalSoundError::SessionConflict);
    }
    if status == StatusCode::FORBIDDEN {
        return Err(LocalSoundError::TlsFingerprintMismatch {
            expected: "matching cert".to_string(),
            actual: String::from_utf8_lossy(body).to_string(),
        });
    }
    if status == StatusCode::ACCEPTED {
        return Err(LocalSoundError::ForegroundAcceptanceRequired);
    }
    if !status.is_success() {
        return Err(LocalSoundError::InvalidState(format!(
            "HTTP {status}: {}",
            String::from_utf8_lossy(body)
        )));
    }
    serde_json::from_slice(body).map_err(|e| LocalSoundError::InvalidState(e.to_string()))
}

/// Calls `POST /api/localsend/v2/register`, verifies that the server's TLS certificate SHA-256
/// matches its returned `RegisterDto.fingerprint`, and promotes the peer into `peer_store`.
pub async fn register_with_peer(
    target_addr: SocketAddr,
    peer_ip: PeerIp,
    identity: &IdentityCert,
    local_dto: &RegisterDto,
    expected_server_fingerprint: Option<String>,
    peer_store: &PeerStore,
) -> Result<VerifiedPeer> {
    let (status, body, observed_fp) = post_https_json(
        target_addr,
        "/api/localsend/v2/register",
        identity,
        expected_server_fingerprint,
        local_dto,
    )
    .await?;

    let remote_dto: RegisterDto = parse_json_response(status, &body)?;
    let observed = observed_fp.ok_or_else(|| LocalSoundError::Crypto("No server certificate observed".to_string()))?;

    if !observed.eq_ignore_ascii_case(&remote_dto.fingerprint) {
        return Err(LocalSoundError::TlsFingerprintMismatch {
            expected: remote_dto.fingerprint,
            actual: observed,
        });
    }

    let verified = VerifiedPeer {
        alias: remote_dto.alias,
        version: remote_dto.version,
        device_model: remote_dto.device_model,
        device_type: remote_dto.device_type,
        fingerprint: observed,
        ip: peer_ip,
        port: remote_dto.port,
        is_favorite: false,
        last_seen_epoch_ms: PeerStore::now_epoch_ms(),
    };
    peer_store.upsert_verified(verified.clone());
    Ok(verified)
}

/// Calls `POST /api/localsend/v2/audio/prepare-stream` against a verified peer.
pub async fn prepare_stream(
    peer: &VerifiedPeer,
    identity: &IdentityCert,
    req: &PrepareStreamRequest,
) -> Result<PrepareStreamResponse> {
    let target_addr = peer.ip.to_socket_addr(peer.port);
    let (status, body, _) = post_https_json(
        target_addr,
        "/api/localsend/v2/audio/prepare-stream",
        identity,
        Some(peer.fingerprint.clone()),
        req,
    )
    .await?;
    parse_json_response(status, &body)
}

/// Calls `POST /api/localsend/v2/audio/keepalive` against a verified peer.
pub async fn send_keepalive(peer: &VerifiedPeer, identity: &IdentityCert, req: &KeepaliveRequest) -> Result<()> {
    let target_addr = peer.ip.to_socket_addr(peer.port);
    let (status, body, _) = post_https_json(
        target_addr,
        "/api/localsend/v2/audio/keepalive",
        identity,
        Some(peer.fingerprint.clone()),
        req,
    )
    .await?;
    if status == StatusCode::UNAUTHORIZED {
        return Err(LocalSoundError::InvalidSessionToken);
    }
    if !status.is_success() {
        return Err(LocalSoundError::InvalidState(format!(
            "HTTP {status}: {}",
            String::from_utf8_lossy(&body)
        )));
    }
    Ok(())
}

/// Calls `POST /api/localsend/v2/audio/stop` against a verified peer.
pub async fn send_stop(peer: &VerifiedPeer, identity: &IdentityCert, req: &StopStreamRequest) -> Result<()> {
    let target_addr = peer.ip.to_socket_addr(peer.port);
    let (status, body, _) = post_https_json(
        target_addr,
        "/api/localsend/v2/audio/stop",
        identity,
        Some(peer.fingerprint.clone()),
        req,
    )
    .await?;
    if status == StatusCode::UNAUTHORIZED {
        return Err(LocalSoundError::InvalidSessionToken);
    }
    if !status.is_success() {
        return Err(LocalSoundError::InvalidState(format!(
            "HTTP {status}: {}",
            String::from_utf8_lossy(&body)
        )));
    }
    Ok(())
}
