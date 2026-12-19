pub mod health;
pub mod sender;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "linux")]
pub mod linux;

use crate::error::Result;

pub use health::{
    ARM64_BYPASS_THRESHOLD_MS, CaptureEvent, CaptureHealthTracker, CaptureTarget, CaptureTelemetrySnapshot,
    SilenceCadenceReconciler,
};
pub use sender::UdpAudioSender;

/// Outcome of polling an `AudioCaptureBackend` for the next capture batch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CapturedBatchStatus {
    /// Non-empty `48 kHz` stereo interleaved `f32` audio appended into caller's scratch buffer.
    Audio {
        qpc_position: u64,
        data_discontinuity: bool,
    },
    /// No audio packet was available (`GetNextPacketSize() == 0` or wait timeout).
    Empty {
        current_qpc: u64,
        elapsed_ms: u64,
        meter_peak: Option<f32>,
    },
}

/// Platform-agnostic PC audio capture backend feeding `UdpAudioSender`.
pub trait AudioCaptureBackend: Send {
    fn start(&mut self, frame_duration_ms: u16, target: CaptureTarget) -> Result<()>;
    fn stop(&mut self);
    fn is_aarch64_host(&self) -> bool;
    fn qpc_frequency_hz(&self) -> u64;
    fn current_qpc(&self) -> u64;
    fn poll_batch(&mut self, pcm_out: &mut Vec<f32>) -> Result<CapturedBatchStatus>;
    fn is_hardware_muted(&mut self) -> Option<bool>;
    fn is_target_process_exited(&mut self) -> bool;
    fn take_events(&mut self) -> Vec<CaptureEvent>;
}
