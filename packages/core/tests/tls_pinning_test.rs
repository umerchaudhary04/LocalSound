#![cfg(feature = "http")]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::http::StatusCode;
use localsound_core::crypto::IdentityCert;
use localsound_core::discovery::PeerStore;
use localsound_core::http::client::{post_https_json, register_with_peer};
use localsound_core::http::{ControlPlaneServer, ControlPlaneState, SessionCoordinator};
use localsound_core::model::{DeviceType, PeerIp, RegisterDto};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

fn make_dto(alias: &str, fingerprint: &str, port: u16) -> RegisterDto {
    RegisterDto {
        alias: alias.to_string(),
        version: "2.2".to_string(),
        device_model: Some("TestHost".to_string()),
        device_type: DeviceType::Desktop,
        fingerprint: fingerprint.to_string(),
        port,
        protocol: "https".to_string(),
        download: false,
        announce: Some(false),
    }
}

#[tokio::test]
async fn plain_http_is_dropped_at_tls_layer() {
    let server_id = IdentityCert::generate_self_signed("server-node").unwrap();
    let store = PeerStore::new();
    let state = ControlPlaneState::new(
        server_id.clone(),
        make_dto("Server", &server_id.fingerprint, 53317),
        store,
        SessionCoordinator::default(),
    );

    let server = ControlPlaneServer::start(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), state)
        .await
        .unwrap();

    let mut stream = TcpStream::connect(server.local_addr).await.unwrap();
    stream
        .write_all(b"POST /api/localsend/v2/register HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n{}")
        .await
        .unwrap();

    let mut buf = [0u8; 256];
    let read_res = stream.read(&mut buf).await;
    // TLS acceptor rejects plaintext HTTP: server returns TLS alert / EOF or connection reset, never HTTP 200.
    match read_res {
        Ok(0) | Err(_) => {}
        Ok(n) => {
            let text = String::from_utf8_lossy(&buf[..n]);
            assert!(!text.starts_with("HTTP/"), "Plain HTTP should never receive an HTTP response");
        }
    }
}

#[tokio::test]
async fn fingerprint_mismatch_returns_403_and_does_not_promote_peer() {
    let server_id = IdentityCert::generate_self_signed("server-node").unwrap();
    let client_id = IdentityCert::generate_self_signed("client-node").unwrap();
    let store = PeerStore::new();
    let state = ControlPlaneState::new(
        server_id.clone(),
        make_dto("Server", &server_id.fingerprint, 53317),
        store.clone(),
        SessionCoordinator::default(),
    );

    let server = ControlPlaneServer::start(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), state)
        .await
        .unwrap();

    // Claim a forged fingerprint different from client_id.cert_der SHA-256.
    let forged_dto = make_dto("Spoofed", &"0".repeat(64), 53317);
    let (status, _body, _observed) = post_https_json(
        server.local_addr,
        "/api/localsend/v2/register",
        &client_id,
        Some(server_id.fingerprint.clone()),
        &forged_dto,
    )
    .await
    .unwrap();

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(store.list().is_empty(), "Unverified peer must not be promoted into PeerStore");
}

#[tokio::test]
async fn matching_tls_fingerprint_promotes_and_deduplicates_peer() {
    let server_id = IdentityCert::generate_self_signed("server-node").unwrap();
    let client_id = IdentityCert::generate_self_signed("client-node").unwrap();
    let server_store = PeerStore::new();
    let client_store = PeerStore::new();

    let state = ControlPlaneState::new(
        server_id.clone(),
        make_dto("Nice Orange", &server_id.fingerprint, 53317),
        server_store.clone(),
        SessionCoordinator::default(),
    );

    let server = ControlPlaneServer::start(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), state)
        .await
        .unwrap();

    let client_dto = make_dto("Cool Mint", &client_id.fingerprint, 53318);
    let peer_ip = PeerIp::V4 { addr: Ipv4Addr::LOCALHOST };

    let verified = register_with_peer(
        server.local_addr,
        peer_ip,
        &client_id,
        &client_dto,
        Some(server_id.fingerprint.clone()),
        &client_store,
    )
    .await
    .unwrap();

    assert_eq!(verified.fingerprint, server_id.fingerprint);
    assert_eq!(server_store.list().len(), 1);
    assert_eq!(server_store.get(&client_id.fingerprint).unwrap().alias, "Cool Mint");

    // Re-registering same fingerprint deduplicates cleanly.
    let mut updated_dto = client_dto.clone();
    updated_dto.alias = "Cool Mint Updated".to_string();
    let _ = register_with_peer(
        server.local_addr,
        peer_ip,
        &client_id,
        &updated_dto,
        Some(server_id.fingerprint.clone()),
        &client_store,
    )
    .await
    .unwrap();

    assert_eq!(server_store.list().len(), 1);
    assert_eq!(server_store.get(&client_id.fingerprint).unwrap().alias, "Cool Mint Updated");
}
