use std::time::Instant;

use crate::capture::{AudioCaptureBackend, CaptureEvent, CaptureTarget, CapturedBatchStatus};
use crate::error::{LocalSoundError, Result};

/// XDG Desktop Portal session interface for requesting sandboxed PipeWire audio monitor nodes.
pub trait XdgAudioPortal: Send + Sync {
    fn open_pipewire_remote_fd(&self) -> Result<i32>;
}

/// Linux native PipeWire + XDG Desktop Portal capture backend.
pub struct LinuxPipeWireBackend {
    started_at: Instant,
    frame_duration_ms: u16,
    running: bool,
    portal: Option<Box<dyn XdgAudioPortal>>,
    events: Vec<CaptureEvent>,
}

impl Default for LinuxPipeWireBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl LinuxPipeWireBackend {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            frame_duration_ms: 20,
            running: false,
            portal: None,
            events: Vec::new(),
        }
    }

    pub fn with_portal(mut self, portal: Box<dyn XdgAudioPortal>) -> Self {
        self.portal = Some(portal);
        self
    }
}

impl AudioCaptureBackend for LinuxPipeWireBackend {
    fn start(&mut self, frame_duration_ms: u16, target: CaptureTarget) -> Result<()> {
        if matches!(target, CaptureTarget::ProcessTree { .. }) {
            return Err(LocalSoundError::Capture(
                "Per-process tree loopback is Windows-specific; use PipeWire monitor output on Linux".to_string(),
            ));
        }
        pipewire::init();
        if let Some(portal) = &self.portal {
            let _fd = portal.open_pipewire_remote_fd()?;
        }

        self.frame_duration_ms = frame_duration_ms;
        self.started_at = Instant::now();
        self.running = true;
        Ok(())
    }

    fn stop(&mut self) {
        self.running = false;
    }

    fn is_aarch64_host(&self) -> bool {
        cfg!(target_arch = "aarch64")
    }

    fn qpc_frequency_hz(&self) -> u64 {
        1_000_000_000
    }

    fn current_qpc(&self) -> u64 {
        self.started_at.elapsed().as_nanos() as u64
    }

    fn poll_batch(&mut self, _pcm_out: &mut Vec<f32>) -> Result<CapturedBatchStatus> {
        if !self.running {
            return Err(LocalSoundError::Capture("PipeWire capture backend not started".to_string()));
        }
        std::thread::sleep(std::time::Duration::from_millis(u64::from(self.frame_duration_ms)));
        Ok(CapturedBatchStatus::Empty {
            current_qpc: self.current_qpc(),
            elapsed_ms: u64::from(self.frame_duration_ms),
            meter_peak: None,
        })
    }

    fn is_hardware_muted(&mut self) -> Option<bool> {
        None
    }

    fn is_target_process_exited(&mut self) -> bool {
        false
    }

    fn take_events(&mut self) -> Vec<CaptureEvent> {
        std::mem::take(&mut self.events)
    }
}
