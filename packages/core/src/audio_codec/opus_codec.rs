use opus::{Application, Bitrate, Channels, Decoder, Encoder};

use crate::audio_codec::rtp::{CHANNELS, SAMPLE_RATE_HZ};
use crate::error::{LocalSoundError, Result};

/// Supported stereo Opus bitrates (`128–192 kb/s`).
pub const MIN_BITRATE_BPS: u32 = 128_000;
pub const MAX_BITRATE_BPS: u32 = 192_000;

/// Safe wrapper over `libopus` (`opus::Encoder`) locked to `48 kHz` stereo with DTX disabled.
pub struct OpusEncoderWrapper {
    encoder: Encoder,
    frame_duration_ms: u16,
    samples_per_channel: usize,
    silence_pcm: Vec<f32>,
}

impl std::fmt::Debug for OpusEncoderWrapper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpusEncoderWrapper")
            .field("frame_duration_ms", &self.frame_duration_ms)
            .field("samples_per_channel", &self.samples_per_channel)
            .finish()
    }
}

impl OpusEncoderWrapper {
    /// Creates a `48 kHz` stereo encoder for `10 ms` (`480` samples/ch) or `20 ms` (`960` samples/ch)
    /// framing at `128_000..=192_000 bps`, explicitly disabling DTX per locked decision #1.
    pub fn new(frame_duration_ms: u16, bitrate_bps: u32) -> Result<Self> {
        let (samples_per_channel, app) = match frame_duration_ms {
            10 => (480, Application::LowDelay),
            20 => (960, Application::Audio),
            other => {
                return Err(LocalSoundError::InvalidState(format!(
                    "unsupported Opus frame duration: {other} ms"
                )));
            }
        };

        let mut encoder = Encoder::new(SAMPLE_RATE_HZ, Channels::Stereo, app)
            .map_err(|e| LocalSoundError::Codec(e.to_string()))?;

        let clamped_bps = bitrate_bps.clamp(MIN_BITRATE_BPS, MAX_BITRATE_BPS);
        encoder
            .set_bitrate(Bitrate::Bits(clamped_bps as i32))
            .map_err(|e| LocalSoundError::Codec(e.to_string()))?;

        // Enforce continuous silence framing instead of Opus DTX pause suppression.
        encoder
            .set_dtx(false)
            .map_err(|e| LocalSoundError::Codec(e.to_string()))?;

        Ok(Self {
            encoder,
            frame_duration_ms,
            samples_per_channel,
            silence_pcm: vec![0.0; samples_per_channel * CHANNELS],
        })
    }

    pub const fn frame_duration_ms(&self) -> u16 {
        self.frame_duration_ms
    }

    pub const fn samples_per_channel(&self) -> usize {
        self.samples_per_channel
    }

    pub fn set_bitrate(&mut self, bitrate_bps: u32) -> Result<()> {
        let clamped_bps = bitrate_bps.clamp(MIN_BITRATE_BPS, MAX_BITRATE_BPS);
        self.encoder
            .set_bitrate(Bitrate::Bits(clamped_bps as i32))
            .map_err(|e| LocalSoundError::Codec(e.to_string()))
    }

    /// Encodes one interleaved stereo `48 kHz` PCM frame (`samples_per_channel * 2` f32s) into `out`.
    pub fn encode_frame(&mut self, pcm_interleaved: &[f32], out: &mut [u8]) -> Result<usize> {
        let expected_len = self.samples_per_channel * CHANNELS;
        if pcm_interleaved.len() != expected_len {
            return Err(LocalSoundError::Codec(format!(
                "expected {expected_len} interleaved PCM samples, got {}",
                pcm_interleaved.len()
            )));
        }
        self.encoder
            .encode_float(pcm_interleaved, out)
            .map_err(|e| LocalSoundError::Codec(e.to_string()))
    }

    /// Encodes a pre-allocated zeroed PCM frame as a lightweight Opus silence packet (no DTX).
    pub fn encode_silence_frame(&mut self, out: &mut [u8]) -> Result<usize> {
        self.encoder
            .encode_float(&self.silence_pcm, out)
            .map_err(|e| LocalSoundError::Codec(e.to_string()))
    }
}

/// Safe wrapper over `libopus` (`opus::Decoder`) with built-in Packet Loss Concealment (PLC).
pub struct OpusDecoderWrapper {
    decoder: Decoder,
}

impl std::fmt::Debug for OpusDecoderWrapper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpusDecoderWrapper").finish()
    }
}

impl OpusDecoderWrapper {
    pub fn new() -> Result<Self> {
        let decoder = Decoder::new(SAMPLE_RATE_HZ, Channels::Stereo)
            .map_err(|e| LocalSoundError::Codec(e.to_string()))?;
        Ok(Self { decoder })
    }

    /// Decodes an Opus packet into interleaved `48 kHz` stereo `f32` samples.
    /// Returns the number of decoded samples **per channel**.
    pub fn decode_frame(&mut self, packet: &[u8], pcm_out: &mut [f32]) -> Result<usize> {
        if packet.is_empty() {
            return Err(LocalSoundError::Codec("empty Opus packet; use decode_plc instead".to_string()));
        }
        self.decoder
            .decode_float(packet, pcm_out, false)
            .map_err(|e| LocalSoundError::Codec(e.to_string()))
    }

    /// Invokes `libopus` built-in Packet Loss Concealment (`opus_decode_float` with null packet)
    /// for `frame_samples_per_ch` (`480` for `10 ms`, `960` for `20 ms`).
    pub fn decode_plc(&mut self, frame_samples_per_ch: usize, pcm_out: &mut [f32]) -> Result<usize> {
        let required = frame_samples_per_ch * CHANNELS;
        if pcm_out.len() < required {
            return Err(LocalSoundError::BufferOverflow);
        }
        self.decoder
            .decode_float(&[], &mut pcm_out[..required], false)
            .map_err(|e| LocalSoundError::Codec(e.to_string()))
    }
}
