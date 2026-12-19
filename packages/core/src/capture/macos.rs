use std::time::Instant;

use cidre::core_audio;

use crate::capture::{AudioCaptureBackend, CaptureEvent, CaptureTarget, CapturedBatchStatus};
use crate::error::{LocalSoundError, Result};

/// macOS CoreAudio capture backend using `cidre` (avoiding `cpal` ScreenCaptureKit issues).
pub struct MacOsCoreAudioBackend {
    started_at: Instant,
    frame_duration_ms: u16,
    running: bool,
    events: Vec<CaptureEvent>,
}

impl Default for MacOsCoreAudioBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MacOsCoreAudioBackend {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            frame_duration_ms: 20,
            running: false,
            events: Vec::new(),
        }
    }
}

impl AudioCaptureBackend for MacOsCoreAudioBackend {
    fn start(&mut self, frame_duration_ms: u16, target: CaptureTarget) -> Result<()> {
        if matches!(target, CaptureTarget::ProcessTree { .. }) {
            return Err(LocalSoundError::Capture(
                "Per-process tree loopback requires Windows 10 19041+ or macOS AudioHardware ProcessTap".to_string(),
            ));
        }
        let _default_out = core_audio::System::default_output_device()
            .map_err(|e| LocalSoundError::Capture(format!("CoreAudio default output query failed: {e:?}")))?;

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
            return Err(LocalSoundError::Capture("CoreAudio capture backend not started".to_string()));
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
