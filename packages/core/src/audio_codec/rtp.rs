use crate::error::{LocalSoundError, Result};

/// Fixed 12-byte RTP-compatible LocalSound UDP media header length.
pub const RTP_HEADER_LEN: usize = 12;
/// Wire version for LocalSound v1 RTP-compatible datagrams.
pub const RTP_VERSION: u8 = 1;
/// Canonical stream sample rate (`48 kHz`).
pub const SAMPLE_RATE_HZ: u32 = 48_000;
/// Canonical stereo channel count (`2`).
pub const CHANNELS: usize = 2;

/// Bitflags carried in `RtpHeader::flags`.
pub mod rtp_flags {
    /// Frame carries synthesized zeroed PCM silence (continuous QPC cadence, no DTX jump).
    pub const SILENCE: u8 = 0x01;
    /// Frame duration is `10 ms` (`+480` ticks); unset means `20 ms` (`+960` ticks).
    pub const FRAME_10MS: u8 = 0x02;
    /// Packet carries Opus in-band FEC / redundancy metadata.
    pub const FEC: u8 = 0x04;
}

/// Compact 12-byte big-endian RTP-compatible header carried on UDP media datagrams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtpHeader {
    pub version: u8,
    pub flags: u8,
    pub sequence_number: u16,
    pub timestamp: u32,
    pub session_token: u32,
}

impl RtpHeader {
    /// Serializes this 12-byte header followed by `payload` into `out` without allocating.
    pub fn encode_into(&self, payload: &[u8], out: &mut [u8]) -> Result<usize> {
        let total = RTP_HEADER_LEN + payload.len();
        if out.len() < total {
            return Err(LocalSoundError::BufferOverflow);
        }
        out[0] = self.version;
        out[1] = self.flags;
        out[2..4].copy_from_slice(&self.sequence_number.to_be_bytes());
        out[4..8].copy_from_slice(&self.timestamp.to_be_bytes());
        out[8..12].copy_from_slice(&self.session_token.to_be_bytes());
        out[RTP_HEADER_LEN..total].copy_from_slice(payload);
        Ok(total)
    }

    pub fn is_silence(&self) -> bool {
        (self.flags & rtp_flags::SILENCE) != 0
    }

    pub fn frame_duration_ms(&self) -> u16 {
        if (self.flags & rtp_flags::FRAME_10MS) != 0 {
            10
        } else {
            20
        }
    }
}

/// Zero-copy view over a parsed UDP media datagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtpPacketRef<'a> {
    pub header: RtpHeader,
    pub payload: &'a [u8],
}

impl<'a> RtpPacketRef<'a> {
    /// Parses a 12-byte header and payload slice from a raw UDP datagram.
    pub fn parse(datagram: &'a [u8]) -> Result<Self> {
        if datagram.len() < RTP_HEADER_LEN {
            return Err(LocalSoundError::MalformedRtpPacket(format!(
                "datagram too short: {} bytes (minimum {RTP_HEADER_LEN})",
                datagram.len()
            )));
        }
        let version = datagram[0];
        if version != RTP_VERSION {
            return Err(LocalSoundError::MalformedRtpPacket(format!(
                "unsupported RTP header version: {version}"
            )));
        }
        let flags = datagram[1];
        let sequence_number = u16::from_be_bytes([datagram[2], datagram[3]]);
        let timestamp = u32::from_be_bytes([datagram[4], datagram[5], datagram[6], datagram[7]]);
        let session_token = u32::from_be_bytes([datagram[8], datagram[9], datagram[10], datagram[11]]);

        Ok(Self {
            header: RtpHeader {
                version,
                flags,
                sequence_number,
                timestamp,
                session_token,
            },
            payload: &datagram[RTP_HEADER_LEN..],
        })
    }

    /// Validates that the datagram's `session_token` matches the active stream token.
    pub fn validate_session_token(&self, expected_token: u32) -> Result<()> {
        if expected_token == 0 || self.header.session_token != expected_token {
            return Err(LocalSoundError::InvalidSessionToken);
        }
        Ok(())
    }

    /// Validates the packet's `session_token` against `SessionCoordinator`'s lock-free `ActiveStreamGuard` token.
    #[cfg(feature = "http")]
    pub fn validate_against_coordinator(&self, coordinator: &crate::http::SessionCoordinator) -> Result<()> {
        let Some(active_token) = coordinator.active_session_token() else {
            return Err(LocalSoundError::InvalidSessionToken);
        };
        self.validate_session_token(active_token)
    }
}

/// Strictly monotonic RTP sequence & `48 kHz` timestamp generator enforcing locked decision #1
/// (no DTX pause markers or timestamp jumps across silence gaps).
#[derive(Debug, Clone)]
pub struct RtpCursor {
    next_seq: u16,
    next_timestamp: u32,
    session_token: u32,
    frame_duration_ms: u16,
    timestamp_step: u32,
    total_emitted_samples: u64,
}

impl RtpCursor {
    /// Creates a new monotonic RTP cursor for `10 ms` (`+480` ticks) or `20 ms` (`+960` ticks) framing.
    pub fn new(session_token: u32, frame_duration_ms: u16) -> Result<Self> {
        let timestamp_step = match frame_duration_ms {
            10 => 480,
            20 => 960,
            other => {
                return Err(LocalSoundError::InvalidState(format!(
                    "unsupported Opus frame duration: {other} ms (expected 10 or 20)"
                )));
            }
        };
        Ok(Self {
            next_seq: 0,
            next_timestamp: 0,
            session_token,
            frame_duration_ms,
            timestamp_step,
            total_emitted_samples: 0,
        })
    }

    pub const fn frame_duration_ms(&self) -> u16 {
        self.frame_duration_ms
    }

    pub const fn timestamp_step(&self) -> u32 {
        self.timestamp_step
    }

    pub const fn total_emitted_samples(&self) -> u64 {
        self.total_emitted_samples
    }

    /// Emits the next strictly monotonic header (`+1` seq, `+480`/`+960` timestamp).
    pub fn next_header(&mut self, is_silence: bool) -> RtpHeader {
        let mut flags = if self.frame_duration_ms == 10 {
            rtp_flags::FRAME_10MS
        } else {
            0
        };
        if is_silence {
            flags |= rtp_flags::SILENCE;
        }
        let header = RtpHeader {
            version: RTP_VERSION,
            flags,
            sequence_number: self.next_seq,
            timestamp: self.next_timestamp,
            session_token: self.session_token,
        };
        self.next_seq = self.next_seq.wrapping_add(1);
        self.next_timestamp = self.next_timestamp.wrapping_add(self.timestamp_step);
        self.total_emitted_samples = self.total_emitted_samples.saturating_add(u64::from(self.timestamp_step));
        header
    }

    /// Computes how many additional silence frames are required to reconcile a WASAPI
    /// `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` QPC sample delta against samples already emitted
    /// by the silence timer, preserving strict RTP monotonicity with zero timestamp jumps.
    pub fn missing_silence_frames_for_qpc_target(&self, target_qpc_samples: u64) -> usize {
        let deficit = target_qpc_samples.saturating_sub(self.total_emitted_samples);
        (deficit / u64::from(self.timestamp_step)) as usize
    }
}
