//! `localsound_core` — Pure Rust discovery, mTLS control plane, and real-time audio core.

pub mod discovery;
pub mod error;
pub mod ffi_hooks;
pub mod model;

#[cfg(feature = "crypto")]
pub mod crypto;

#[cfg(feature = "multicast")]
pub mod multicast;

#[cfg(feature = "http")]
pub mod http;

#[cfg(feature = "audio-codec")]
pub mod audio_codec;

#[cfg(feature = "jitter")]
pub mod jitter;

/// Phase 3: Windows WASAPI, macOS cidre/CoreAudio, and Linux PipeWire capture engines.
#[cfg(feature = "audio-capture")]
pub mod capture;

/// Phase 4: Mobile playout receiver, lock-free Oboe/CoreAudio callbacks, and mock backend.
#[cfg(feature = "audio-playout")]
pub mod playout;

pub use error::{LocalSoundError, Result};
