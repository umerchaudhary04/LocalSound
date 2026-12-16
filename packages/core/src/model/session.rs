/// Latency preset exposed in UI and negotiated in `prepare-stream`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub enum AudioPreset {
    /// 10 ms Opus framing (+480 ticks); disables 200 ms screen-off ceiling auto-expansion.
    LowLatency10ms,
    /// 20 ms Opus framing (+960 ticks, default).
    #[default]
    Balanced20ms,
    /// 20 ms Opus framing with elevated initial jitter target.
    HighStability,
}

impl AudioPreset {
    pub const fn frame_duration_ms(self) -> u16 {
        match self {
            Self::LowLatency10ms => 10,
            Self::Balanced20ms | Self::HighStability => 20,
        }
    }

    pub const fn rtp_timestamp_step(self) -> u32 {
        match self {
            Self::LowLatency10ms => 480,
            Self::Balanced20ms | Self::HighStability => 960,
        }
    }
}

/// Clock-drift compensation strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub enum DriftMode {
    #[default]
    PiResampling,
    BitPerfect1x,
}

/// Request payload for `POST /api/localsend/v2/audio/prepare-stream`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub struct PrepareStreamRequest {
    pub sender_fingerprint: String,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub frame_duration_ms: u16,
    pub bitrate_kbps: u32,
    pub preset: AudioPreset,
}

/// Response payload for `POST /api/localsend/v2/audio/prepare-stream`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub struct PrepareStreamResponse {
    pub session_id: String,
    pub session_token: u32,
    pub receiver_udp_port: u16,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub frame_duration_ms: u16,
}

/// Telemetry reported by the PC Sender during `POST /api/localsend/v2/audio/keepalive`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub struct KeepaliveTelemetry {
    pub pc_muted: bool,
    pub arm64_bypass_suspected: bool,
    pub target_pid_exited: bool,
    pub device_error: Option<String>,
}

/// Request payload for `POST /api/localsend/v2/audio/keepalive`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub struct KeepaliveRequest {
    pub session_id: String,
    pub session_token: u32,
    pub telemetry: KeepaliveTelemetry,
}

/// Request payload for `POST /api/localsend/v2/audio/stop`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(any(feature = "multicast", feature = "http"), derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(any(feature = "multicast", feature = "http"), serde(rename_all = "camelCase"))]
pub struct StopStreamRequest {
    pub session_id: String,
    pub session_token: u32,
}
