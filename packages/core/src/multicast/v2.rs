use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, UdpSocket as StdUdpSocket};

use if_addrs::{IfAddr, get_if_addrs};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;

use crate::error::{LocalSoundError, Result};
use crate::model::{PeerIp, RegisterDto};

/// LocalSend v2.2 IPv4 multicast address (224.0.0.0/24 link-local scope for Android compatibility).
pub const MULTICAST_V4: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);
/// LocalSend v2.2 IPv6 multicast address (`ff12::fd3a:e420`).
pub const MULTICAST_V6: Ipv6Addr = Ipv6Addr::new(0xff12, 0, 0, 0, 0, 0, 0xfd3a, 0xe420);
/// Default LocalSend discovery & control-plane port.
pub const DEFAULT_PORT: u16 = 53317;

/// Candidate peer parsed from a LocalSend v2.2 multicast UDP packet prior to TLS `/register` verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredCandidate {
    pub dto: RegisterDto,
    pub ip: PeerIp,
}

/// Active multi-interface multicast socket handle.
#[derive(Debug)]
pub struct InterfaceMulticastSocket {
    pub socket: UdpSocket,
    pub family: MulticastFamily,
    pub interface_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MulticastFamily {
    V4(Ipv4Addr),
    V6(u32),
}

/// Result of binding multi-interface multicast sockets with graceful entitlement/OS degradation.
#[derive(Debug)]
pub struct MulticastBindOutcome {
    pub sockets: Vec<InterfaceMulticastSocket>,
    pub warnings: Vec<String>,
}

impl MulticastBindOutcome {
    pub fn is_degraded(&self) -> bool {
        self.sockets.is_empty()
    }
}

/// Parses a raw UDP announce packet, ignoring LocalSend v1 packets and self-announcements.
pub fn parse_announce_packet(
    bytes: &[u8],
    source: SocketAddr,
    socket_scope_id: u32,
    local_fingerprint: &str,
) -> Option<DiscoveredCandidate> {
    let dto: RegisterDto = serde_json::from_slice(bytes).ok()?;
    if !dto.is_supported_v2() {
        return None;
    }
    if dto.fingerprint.eq_ignore_ascii_case(local_fingerprint) {
        return None;
    }
    let ip = match source {
        SocketAddr::V4(v4) => PeerIp::V4 { addr: *v4.ip() },
        SocketAddr::V6(v6) => {
            let scope = if v6.scope_id() != 0 {
                v6.scope_id()
            } else {
                socket_scope_id
            };
            PeerIp::V6 {
                addr: *v6.ip(),
                scope_id: scope,
            }
        }
    };
    Some(DiscoveredCandidate { dto, ip })
}

/// Binds one IPv4 multicast socket per active IPv4 interface and one `IPV6_V6ONLY` socket per
/// IPv6 interface index. Never panics if multicast is blocked (e.g., missing iOS entitlement).
pub fn bind_multicast_sockets(port: u16) -> MulticastBindOutcome {
    let mut sockets = Vec::new();
    let mut warnings = Vec::new();

    let interfaces = match get_if_addrs() {
        Ok(list) => list,
        Err(err) => {
            warnings.push(format!("Failed to enumerate network interfaces for multicast: {err}"));
            return MulticastBindOutcome { sockets, warnings };
        }
    };

    let mut seen_v4 = Vec::new();
    let mut seen_v6_indices = Vec::new();

    for iface in interfaces {
        if iface.is_loopback() {
            continue;
        }
        let iface_index = iface.index.unwrap_or(0);
        match iface.addr {
            IfAddr::V4(v4) => {
                let addr = v4.ip;
                if seen_v4.contains(&addr) {
                    continue;
                }
                seen_v4.push(addr);
                match bind_v4_socket(addr, port, iface_index) {
                    Ok(sock) => sockets.push(sock),
                    Err(err) => warnings.push(format!("IPv4 multicast bind skipped on {addr}: {err}")),
                }
            }
            IfAddr::V6(_) => {
                if iface_index == 0 || seen_v6_indices.contains(&iface_index) {
                    continue;
                }
                seen_v6_indices.push(iface_index);
                match bind_v6_socket(iface_index, port) {
                    Ok(sock) => sockets.push(sock),
                    Err(err) => warnings.push(format!("IPv6 multicast bind skipped on if_index {iface_index}: {err}")),
                }
            }
        }
    }

    if sockets.is_empty() && warnings.is_empty() {
        warnings.push("No eligible non-loopback network interfaces found for multicast".to_string());
    }

    MulticastBindOutcome { sockets, warnings }
}

fn bind_v4_socket(iface_ip: Ipv4Addr, port: u16, iface_index: u32) -> Result<InterfaceMulticastSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(all(unix, not(target_os = "solaris"), not(target_os = "illumos")))]
    socket.set_reuse_port(true)?;

    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)).into())?;
    socket.set_multicast_if_v4(&iface_ip)?;
    socket.set_multicast_loop_v4(true)?;
    socket
        .join_multicast_v4(&MULTICAST_V4, &iface_ip)
        .map_err(|e| LocalSoundError::MulticastUnavailable {
            reason: format!("join_multicast_v4 on {iface_ip}: {e}"),
        })?;

    let std_sock: StdUdpSocket = socket.into();
    let tokio_sock = UdpSocket::from_std(std_sock)?;
    Ok(InterfaceMulticastSocket {
        socket: tokio_sock,
        family: MulticastFamily::V4(iface_ip),
        interface_index: iface_index,
    })
}

fn bind_v6_socket(iface_index: u32, port: u16) -> Result<InterfaceMulticastSocket> {
    let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_only_v6(true)?;
    socket.set_reuse_address(true)?;
    #[cfg(all(unix, not(target_os = "solaris"), not(target_os = "illumos")))]
    socket.set_reuse_port(true)?;

    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, port, 0, 0)).into())?;
    socket.set_multicast_if_v6(iface_index)?;
    socket.set_multicast_loop_v6(true)?;
    socket
        .join_multicast_v6(&MULTICAST_V6, iface_index)
        .map_err(|e| LocalSoundError::MulticastUnavailable {
            reason: format!("join_multicast_v6 on index {iface_index}: {e}"),
        })?;

    let std_sock: StdUdpSocket = socket.into();
    let tokio_sock = UdpSocket::from_std(std_sock)?;
    Ok(InterfaceMulticastSocket {
        socket: tokio_sock,
        family: MulticastFamily::V6(iface_index),
        interface_index: iface_index,
    })
}

/// Sends a LocalSend v2.2 announce packet out over every bound interface socket.
pub async fn broadcast_announce(sockets: &[InterfaceMulticastSocket], dto: &RegisterDto, port: u16) -> Vec<String> {
    let mut errors = Vec::new();
    let Ok(payload) = serde_json::to_vec(dto) else {
        errors.push("Failed to serialize RegisterDto announce payload".to_string());
        return errors;
    };

    for entry in sockets {
        let dest = match entry.family {
            MulticastFamily::V4(_) => SocketAddr::V4(SocketAddrV4::new(MULTICAST_V4, port)),
            MulticastFamily::V6(scope_id) => SocketAddr::V6(SocketAddrV6::new(MULTICAST_V6, port, 0, scope_id)),
        };
        if let Err(err) = entry.socket.send_to(&payload, dest).await {
            errors.push(format!("Multicast announce send failed to {dest}: {err}"));
        }
    }
    errors
}

/// Helper for converting raw IP string + scope_id into `PeerIp` (useful for manual IP & Favorites).
pub fn parse_peer_ip(ip: IpAddr, scope_id: u32) -> PeerIp {
    PeerIp::from_ip(ip, scope_id)
}
