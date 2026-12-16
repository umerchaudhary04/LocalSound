use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use ipnet::Ipv4Net;
use tokio::task::JoinSet;

use crate::crypto::IdentityCert;
use crate::discovery::PeerStore;
use crate::http::client::register_with_peer;
use crate::model::{PeerIp, RegisterDto, VerifiedPeer};

/// Generates host IPv4 targets within a `/24` (or smaller) LAN subnet, excluding `local_ip`.
pub fn enumerate_ipv4_hosts(local_ip: Ipv4Addr, prefix_len: u8) -> Vec<Ipv4Addr> {
    let clamped_prefix = prefix_len.max(24);
    let Ok(net) = Ipv4Net::new(local_ip, clamped_prefix) else {
        return Vec::new();
    };
    net.hosts().filter(|ip| *ip != local_ip).collect()
}

/// Probes a list of explicit IP targets (manual IP, saved Favorites, or CIDR hosts) via unicast
/// HTTPS `POST /api/localsend/v2/register` and promotes verified peers into `peer_store`.
pub async fn probe_targets_https(
    targets: Vec<(PeerIp, u16, Option<String>)>,
    identity: &IdentityCert,
    local_dto: &RegisterDto,
    peer_store: &PeerStore,
    timeout: Duration,
    max_concurrency: usize,
) -> Vec<VerifiedPeer> {
    let mut verified = Vec::new();
    let mut join_set = JoinSet::new();
    let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(max_concurrency.max(1)));

    for (peer_ip, port, expected_fp) in targets {
        let permit = semaphore.clone();
        let identity_cloned = identity.clone();
        let dto_cloned = local_dto.clone();
        let store_cloned = peer_store.clone();
        join_set.spawn(async move {
            let Ok(_guard) = permit.acquire_owned().await else {
                return None;
            };
            let addr: SocketAddr = peer_ip.to_socket_addr(port);
            match tokio::time::timeout(
                timeout,
                register_with_peer(addr, peer_ip, &identity_cloned, &dto_cloned, expected_fp, &store_cloned),
            )
            .await
            {
                Ok(Ok(peer)) => Some(peer),
                _ => None,
            }
        });
    }

    while let Some(res) = join_set.join_next().await {
        if let Ok(Some(peer)) = res {
            verified.push(peer);
        }
    }

    verified
}
