use thiserror::Error;

/// Core error type for `localsound_core`.
#[derive(Debug, Error)]
pub enum LocalSoundError {
    /// TLS certificate SHA-256 fingerprint did not match the peer payload.
    #[error("TLS certificate fingerprint mismatch: expected {expected}, actual {actual}")]
    TlsFingerprintMismatch { expected: String, actual: String },

    /// Client connected without presenting a required TLS client certificate.
    #[error("missing peer TLS client certificate")]
    MissingClientCertificate,

    /// Peer attempted plain HTTP on an HTTPS-only control endpoint.
    #[error("plain HTTP rejected on TLS-only control plane")]
    PlainHttpRejected,

    /// An audio session is already pending or active (`HTTP 409 Conflict`).
    #[error("audio session already active or pending")]
    SessionConflict,

    /// Mobile receiver is backgrounded and cannot accept immediately under Android Option A FGS rules.
    #[error("mobile receiver requires foreground user acceptance")]
    ForegroundAcceptanceRequired,

    /// Provided `session_token` does not match the active or pending session.
    #[error("invalid or expired session token")]
    InvalidSessionToken,

    /// Multicast socket bind/join failed (e.g. missing iOS entitlement); caller should degrade gracefully.
    #[error("multicast unavailable ({reason}); falling back to unicast/CIDR probing")]
    MulticastUnavailable { reason: String },

    /// Invalid state or protocol payload.
    #[error("invalid state or payload: {0}")]
    InvalidState(String),

    /// Opus codec error.
    #[error("Opus codec error: {0}")]
    Codec(String),

    /// Malformed or unsupported 12-byte RTP header.
    #[error("malformed RTP packet: {0}")]
    MalformedRtpPacket(String),

    /// Lock-free ring buffer capacity exceeded.
    #[error("audio ring buffer overflow")]
    BufferOverflow,

    /// PC audio capture engine error.
    #[error("audio capture error: {0}")]
    Capture(String),

    /// Mobile audio playout engine error.
    #[error("audio playout error: {0}")]
    Playout(String),

    /// Audio endpoint is locked in exclusive mode (`AUDCLNT_E_DEVICE_IN_USE` / `AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED`).
    #[error("audio endpoint exclusive-mode conflict: {0}")]
    ExclusiveModeConflict(String),

    /// Cryptographic or TLS configuration error.
    #[error("TLS/crypto error: {0}")]
    Crypto(String),

    /// Underlying I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, LocalSoundError>;
