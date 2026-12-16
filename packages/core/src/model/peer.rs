use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};

/// IP address wrapper preserving IPv6 interface scope IDs so link-local (`fe80::`)
/// HTTPS requests resolve deterministically across multi-interface hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(tag = "kind", rename_all = "camelCase"))]
pub enum PeerIp {
    V4 { addr: Ipv4Addr },
    V6 { addr: Ipv6Addr, scope_id: u32 },
}

impl PeerIp {
    /// Constructs a `PeerIp` from a standard `IpAddr` and optional IPv6 scope ID.
    pub fn from_ip(ip: IpAddr, scope_id: u32) -> Self {
        match ip {
            IpAddr::V4(addr) => Self::V4 { addr },
            IpAddr::V6(addr) => Self::V6 { addr, scope_id },
        }
    }

    /// Converts into a `SocketAddr` retaining the IPv6 `scope_id`.
    pub fn to_socket_addr(self, port: u16) -> SocketAddr {
        match self {
            Self::V4 { addr } => SocketAddr::V4(SocketAddrV4::new(addr, port)),
            Self::V6 { addr, scope_id } => SocketAddr::V6(SocketAddrV6::new(addr, port, 0, scope_id)),
        }
    }

    /// Returns the underlying `IpAddr`.
    pub fn ip(self) -> IpAddr {
        match self {
            Self::V4 { addr } => IpAddr::V4(addr),
            Self::V6 { addr, .. } => IpAddr::V6(addr),
        }
    }
}

/// Device category advertised in LocalSend v2.2 discovery packets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub enum DeviceType {
    Mobile,
    #[default]
    Desktop,
    Web,
    Headless,
    Server,
}

/// LocalSend v2.2 UDP multicast announcement & `/register` payload.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub struct RegisterDto {
    pub alias: String,
    pub version: String,
    pub device_model: Option<String>,
    pub device_type: DeviceType,
    pub fingerprint: String,
    pub port: u16,
    pub protocol: String,
    #[cfg_attr(any(feature = "multicast", feature = "http"), serde(default))]
    pub download: bool,
    #[cfg_attr(any(feature = "multicast", feature = "http"), serde(default))]
    pub announce: Option<bool>,
}

impl RegisterDto {
    /// Returns `true` if this announcement matches the LocalSend v2.x protocol (`2.0`, `2.1`, `2.2`)
    /// and must NOT be ignored as a legacy v1 packet.
    pub fn is_supported_v2(&self) -> bool {
        self.version.starts_with("2.")
    }
}

/// Verified peer stored in `discovery/store.rs` only after TLS certificate DER SHA-256 verification.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub struct VerifiedPeer {
    pub alias: String,
    pub version: String,
    pub device_model: Option<String>,
    pub device_type: DeviceType,
    pub fingerprint: String,
    pub ip: PeerIp,
    pub port: u16,
    pub is_favorite: bool,
    pub last_seen_epoch_ms: u64,
}
