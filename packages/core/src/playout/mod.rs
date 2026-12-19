pub mod receiver;

#[cfg(target_os = "android")]
pub mod android;

#[cfg(target_os = "ios")]
pub mod ios;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::error::Result;
use crate::jitter::SpscAudioConsumer;

pub use receiver::{PlayoutSessionHandle, UdpAudioReceiver, UdpReceiverConfig};

/// Shared screen-off / background lifecycle flag driving locked decision #6
/// (two-tier jitter ceiling: `60–150 ms` foreground vs. up to `200 ms` screen-off safety ceiling).
#[derive(Debug, Clone)]
pub struct BackgroundState {
    flag: Arc<AtomicBool>,
}

impl Default for BackgroundState {
    fn default() -> Self {
        Self::new(false)
    }
}

impl BackgroundState {
    pub fn new(initial: bool) -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(initial)),
        }
    }

    pub fn set(&self, background_or_screen_off: bool) {
        self.flag.store(background_or_screen_off, Ordering::Release);
    }

    pub fn is_background(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }

    pub fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.flag)
    }
}

/// Live telemetry snapshot exposed by the active mobile playout receiver.
#[derive(Debug, Clone, Default)]
pub struct PlayoutStats {
    pub packets_received: u64,
    pub packets_rejected_token: u64,
    pub packets_malformed: u64,
    pub buffer_ms: f64,
    pub target_buffer_ms: f64,
    pub active_ceiling_ms: u16,
    pub jitter_ms: f64,
    pub loss_rate: f64,
    pub drift_ppm: f64,
    pub callback_underruns: u64,
    pub peak_left: f32,
    pub peak_right: f32,
}

/// Real-time audio output backend draining `SpscAudioConsumer` lock-free.
///
/// Implementors MUST uphold locked decision #2: zero mutexes, zero heap allocations, zero panics,
/// and zero JNI/FFI or Dart/Swift timers on the OS render callback thread.
pub trait AudioPlayoutBackend: Send {
    fn start(&mut self, consumer: SpscAudioConsumer, paused: Arc<AtomicBool>, underruns: Arc<AtomicU64>) -> Result<()>;
    fn stop(&mut self);
}

/// Deterministic mock playout backend draining `SpscAudioConsumer` in tests or non-audio targets.
#[derive(Default)]
pub struct MockPlayoutBackend {
    consumer: Option<SpscAudioConsumer>,
    paused: Option<Arc<AtomicBool>>,
    underruns: Option<Arc<AtomicU64>>,
    running: bool,
}

impl MockPlayoutBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Simulates one OS audio pull callback draining `out.len()` interleaved stereo samples.
    pub fn drain_interleaved(&mut self, out: &mut [f32]) -> usize {
        if !self.running {
            out.fill(0.0);
            return 0;
        }
        if let Some(ref paused) = self.paused
            && paused.load(Ordering::Acquire)
        {
            out.fill(0.0);
            return 0;
        }
        let Some(ref mut consumer) = self.consumer else {
            out.fill(0.0);
            return 0;
        };
        let read = consumer.pop_interleaved(out);
        if read < out.len()
            && let Some(ref underruns) = self.underruns
        {
            underruns.fetch_add(1, Ordering::Relaxed);
        }
        read
    }
}

impl AudioPlayoutBackend for MockPlayoutBackend {
    fn start(&mut self, consumer: SpscAudioConsumer, paused: Arc<AtomicBool>, underruns: Arc<AtomicU64>) -> Result<()> {
        self.consumer = Some(consumer);
        self.paused = Some(paused);
        self.underruns = Some(underruns);
        self.running = true;
        Ok(())
    }

    fn stop(&mut self) {
        self.running = false;
        self.consumer = None;
    }
}
