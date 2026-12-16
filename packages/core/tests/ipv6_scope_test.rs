#![cfg(feature = "multicast")]

use std::net::{Ipv6Addr, SocketAddr, SocketAddrV6};

use localsound_core::discovery::PeerStore;
use localsound_core::model::{DeviceType, PeerIp, RegisterDto, VerifiedPeer};
use localsound_core::multicast::parse_announce_packet;

#[test]
fn peer_ip_preserves_ipv6_scope_id_across_announce_and_store() {
    let link_local = Ipv6Addr::new(0xfe80, 0, 0, 0, 0x1a2b, 0x3c4d, 0x5e6f, 0x7788);
    let source = SocketAddr::V6(SocketAddrV6::new(link_local, 53317, 0, 0));

    let dto = RegisterDto {
        alias: "LinkLocalPC".to_string(),
        version: "2.2".to_string(),
        device_model: Some("Windows".to_string()),
        device_type: DeviceType::Desktop,
        fingerprint: "ABCD1234".to_string(),
        port: 53317,
        protocol: "https".to_string(),
        download: false,
        announce: Some(true),
    };
    let bytes = serde_json::to_vec(&dto).unwrap();

    // When OS source SocketAddr has scope_id == 0, socket's interface index (e.g. 14) is preserved.
    let candidate = parse_announce_packet(&bytes, source, 14, "DIFFERENT_FP").unwrap();
    assert_eq!(
        candidate.ip,
        PeerIp::V6 {
            addr: link_local,
            scope_id: 14,
        }
    );

    let resolved = candidate.ip.to_socket_addr(53317);
    assert_eq!(resolved, SocketAddr::V6(SocketAddrV6::new(link_local, 53317, 0, 14)));

    let store = PeerStore::new();
    store.upsert_verified(VerifiedPeer {
        alias: candidate.dto.alias,
        version: candidate.dto.version,
        device_model: candidate.dto.device_model,
        device_type: candidate.dto.device_type,
        fingerprint: candidate.dto.fingerprint,
        ip: candidate.ip,
        port: candidate.dto.port,
        is_favorite: false,
        last_seen_epoch_ms: 1_000,
    });

    let stored = store.get("ABCD1234").unwrap();
    assert_eq!(stored.ip.to_socket_addr(stored.port), resolved);
}
