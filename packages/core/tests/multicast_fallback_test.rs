#![cfg(all(feature = "multicast", feature = "http"))]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use localsound_core::crypto::IdentityCert;
use localsound_core::discovery::PeerStore;
use localsound_core::http::{ControlPlaneServer, ControlPlaneState, SessionCoordinator};
use localsound_core::model::{DeviceType, PeerIp, RegisterDto};
use localsound_core::multicast::cidr_probe::{enumerate_ipv4_hosts, probe_targets_https};
use localsound_core::multicast::parse_announce_packet;

fn make_dto(alias: &str, version: &str, fp: &str, port: u16) -> RegisterDto {
    RegisterDto {
        alias: alias.to_string(),
        version: version.to_string(),
        device_model: None,
        device_type: DeviceType::Desktop,
        fingerprint: fp.to_string(),
        port,
        protocol: "https".to_string(),
        download: false,
        announce: Some(true),
    }
}

#[test]
fn multicast_parser_ignores_v1_and_self_announcements() {
    let source = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)), 53317);

    let v1_bytes = serde_json::to_vec(&make_dto("OldV1", "1.1", "PEER_FP", 53317)).unwrap();
    assert!(parse_announce_packet(&v1_bytes, source, 0, "LOCAL_FP").is_none());

    let self_bytes = serde_json::to_vec(&make_dto("Self", "2.2", "LOCAL_FP", 53317)).unwrap();
    assert!(parse_announce_packet(&self_bytes, source, 0, "local_fp").is_none());

    let valid_bytes = serde_json::to_vec(&make_dto("ValidV2", "2.2", "REMOTE_FP", 53317)).unwrap();
    let parsed = parse_announce_packet(&valid_bytes, source, 0, "LOCAL_FP").unwrap();
    assert_eq!(parsed.dto.alias, "ValidV2");
}

#[test]
fn cidr_enumeration_excludes_self_and_caps_at_slash_24() {
    let hosts = enumerate_ipv4_hosts(Ipv4Addr::new(192, 168, 1, 42), 16);
    assert_eq!(hosts.len(), 253);
    assert!(!hosts.contains(&Ipv4Addr::new(192, 168, 1, 42)));
}

#[tokio::test]
async fn manual_ip_and_cidr_probe_succeed_without_multicast() {
    let server_id = IdentityCert::generate_self_signed("ios-dev-peer").unwrap();
    let client_id = IdentityCert::generate_self_signed("pc-sender").unwrap();

    let server_store = PeerStore::new();
    let client_store = PeerStore::new();

    let server_state = ControlPlaneState::new(
        server_id.clone(),
        make_dto("iPhone No-Multicast", "2.2", &server_id.fingerprint, 53317),
        server_store,
        SessionCoordinator::default(),
    );

    let server = ControlPlaneServer::start(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0), server_state)
        .await
        .unwrap();

    let local_dto = make_dto("PC", "2.2", &client_id.fingerprint, 53317);
    let discovered = probe_targets_https(
        vec![(PeerIp::V4 { addr: Ipv4Addr::LOCALHOST }, server.local_addr.port(), None)],
        &client_id,
        &local_dto,
        &client_store,
        Duration::from_secs(2),
        4,
    )
    .await;

    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].alias, "iPhone No-Multicast");
    assert!(client_store.get(&server_id.fingerprint).is_some());
}
