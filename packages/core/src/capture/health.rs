use crate::audio_codec::RtpCursor;
use crate::model::KeepaliveTelemetry;

/// Audio capture target on the PC Sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptureTarget {
    /// System-wide default render endpoint loopback.
    #[default]
    DefaultOutput,
    /// Windows 10 19041+ per-process tree loopback (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`).
    ProcessTree { pid: u32, include_tree: bool },
}

/// Non-blocking capture health and lifecycle events surfaced to the PC HUD and telemetry.
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureEvent {
    HardwareMuted(bool),
    ExclusiveModeConflict { hresult: i32, message: String },
    Arm64MixerBypassSuspected { consecutive_empty_ms: u64, peak_meter: f32 },
    TargetProcessExited { pid: u32 },
    DefaultDeviceRerouted { device_name: String },
}

/// Live capture telemetry projected to the PC Active Stream HUD and `/audio/keepalive`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CaptureTelemetrySnapshot {
    pub peak_left: f32,
    pub peak_right: f32,
    pub rms_left: f32,
    pub rms_right: f32,
    pub pc_muted: bool,
    pub arm64_bypass_suspected: bool,
    pub target_pid_exited: bool,
    pub exclusive_mode_conflict: Option<String>,
    pub active_device_name: Option<String>,
}

impl CaptureTelemetrySnapshot {
    /// Converts capture health flags into the control-plane `KeepaliveTelemetry` payload.
    pub fn to_keepalive_telemetry(&self) -> KeepaliveTelemetry {
        KeepaliveTelemetry {
            pc_muted: self.pc_muted,
            arm64_bypass_suspected: self.arm64_bypass_suspected,
            target_pid_exited: self.target_pid_exited,
            device_error: self.exclusive_mode_conflict.clone(),
        }
    }

    /// Updates stereo peak and RMS meters from interleaved `48 kHz` stereo `f32` PCM.
    pub fn update_levels_from_interleaved(&mut self, pcm: &[f32]) {
        let frames = pcm.len() / 2;
        if frames == 0 {
            self.peak_left = 0.0;
            self.peak_right = 0.0;
            self.rms_left = 0.0;
            self.rms_right = 0.0;
            return;
        }

        let mut peak_l = 0.0f32;
        let mut peak_r = 0.0f32;
        let mut sum_sq_l = 0.0f64;
        let mut sum_sq_r = 0.0f64;

        for pair in pcm.as_chunks::<2>().0 {
            let l = pair[0].abs();
            let r = pair[1].abs();
            if l > peak_l {
                peak_l = l;
            }
            if r > peak_r {
                peak_r = r;
            }
            sum_sq_l += f64::from(pair[0]) * f64::from(pair[0]);
            sum_sq_r += f64::from(pair[1]) * f64::from(pair[1]);
        }

        self.peak_left = peak_l;
        self.peak_right = peak_r;
        self.rms_left = (sum_sq_l / frames as f64).sqrt() as f32;
        self.rms_right = (sum_sq_r / frames as f64).sqrt() as f32;
    }
}

/// Monotonic QPC/wall-clock silence-frame cadence controller enforcing locked decision #1
/// (continuous `10 ms` / `20 ms` zeroed Opus frames with zero RTP timestamp jumps).
#[derive(Debug, Clone)]
pub struct SilenceCadenceReconciler {
    qpc_freq_hz: u64,
    stream_start_qpc: u64,
}

impl SilenceCadenceReconciler {
    pub fn new(qpc_freq_hz: u64, stream_start_qpc: u64) -> Self {
        Self {
            qpc_freq_hz: qpc_freq_hz.max(1),
            stream_start_qpc,
        }
    }

    /// Converts a monotonic QPC counter reading into elapsed `48 kHz` audio samples since stream start.
    pub fn elapsed_qpc_samples(&self, current_qpc: u64) -> u64 {
        let delta_ticks = current_qpc.saturating_sub(self.stream_start_qpc);
        ((u128::from(delta_ticks) * 48_000u128) / u128::from(self.qpc_freq_hz)) as u64
    }

    /// Returns how many synthesized silence frames are due on an empty capture poll (`GetNextPacketSize() == 0`).
    pub fn silence_frames_due_on_poll(&self, current_qpc: u64, cursor: &RtpCursor) -> usize {
        let target_samples = self.elapsed_qpc_samples(current_qpc);
        cursor.missing_silence_frames_for_qpc_target(target_samples)
    }

    /// Reconciles `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` on a resumed packet against `RtpCursor`
    /// so sequence numbers and `48 kHz` timestamps remain strictly monotonic with zero jumps.
    pub fn silence_frames_for_discontinuity(
        &self,
        resumed_qpc: u64,
        resumed_packet_frames_per_ch: usize,
        cursor: &RtpCursor,
    ) -> usize {
        let elapsed = self.elapsed_qpc_samples(resumed_qpc);
        let target_before_packet = elapsed.saturating_sub(resumed_packet_frames_per_ch as u64);
        cursor.missing_silence_frames_for_qpc_target(target_before_packet)
    }
}

/// Threshold (`3,000 ms`) for triggering `Arm64MixerBypassSuspected` under locked decision #2.
pub const ARM64_BYPASS_THRESHOLD_MS: u64 = 3_000;

/// Pure-Rust capture health & warning state machine implementing locked decisions #2 and #3.
#[derive(Debug, Clone)]
pub struct CaptureHealthTracker {
    is_aarch64_host: bool,
    target: CaptureTarget,
    has_received_audio_packet: bool,
    consecutive_empty_ms: u64,
    pub snapshot: CaptureTelemetrySnapshot,
    events: Vec<CaptureEvent>,
}

impl CaptureHealthTracker {
    pub fn new(is_aarch64_host: bool, target: CaptureTarget) -> Self {
        Self {
            is_aarch64_host,
            target,
            has_received_audio_packet: false,
            consecutive_empty_ms: 0,
            snapshot: CaptureTelemetrySnapshot::default(),
            events: Vec::new(),
        }
    }

    pub const fn target(&self) -> CaptureTarget {
        self.target
    }

    pub const fn consecutive_empty_ms(&self) -> u64 {
        self.consecutive_empty_ms
    }

    /// Drains pending capture events emitted since the last poll.
    pub fn drain_events(&mut self) -> Vec<CaptureEvent> {
        std::mem::take(&mut self.events)
    }

    /// Records an empty capture poll (`GetNextPacketSize() == 0`) with optional `IAudioMeterInformation`
    /// peak reading (`0.0..=1.0`), evaluating the `> 3 s` ARM64 mixer-bypass heuristic.
    pub fn observe_empty_poll(&mut self, elapsed_ms: u64, meter_peak: Option<f32>) {
        self.consecutive_empty_ms = self.consecutive_empty_ms.saturating_add(elapsed_ms);
        self.snapshot.update_levels_from_interleaved(&[]);

        let peak = meter_peak.unwrap_or(0.0);
        let bypass_at_start = self.is_aarch64_host && !self.has_received_audio_packet && self.consecutive_empty_ms > ARM64_BYPASS_THRESHOLD_MS;
        let bypass_with_active_meter = self.consecutive_empty_ms > ARM64_BYPASS_THRESHOLD_MS && peak > 0.001;

        if !self.snapshot.arm64_bypass_suspected && (bypass_at_start || bypass_with_active_meter) {
            self.snapshot.arm64_bypass_suspected = true;
            self.events.push(CaptureEvent::Arm64MixerBypassSuspected {
                consecutive_empty_ms: self.consecutive_empty_ms,
                peak_meter: peak,
            });
        }
    }

    /// Records a real non-empty audio buffer arriving from the capture backend.
    pub fn observe_audio_packet(&mut self, pcm_interleaved: &[f32]) {
        self.has_received_audio_packet = true;
        self.consecutive_empty_ms = 0;
        self.snapshot.arm64_bypass_suspected = false;
        self.snapshot.exclusive_mode_conflict = None;
        self.snapshot.update_levels_from_interleaved(pcm_interleaved);
    }

    /// Updates `IAudioEndpointVolume.Mute` state and emits `HardwareMuted` on change.
    pub fn observe_hardware_mute(&mut self, muted: bool) {
        if self.snapshot.pc_muted != muted {
            self.snapshot.pc_muted = muted;
            self.events.push(CaptureEvent::HardwareMuted(muted));
        }
    }

    /// Records an exclusive-mode lockout (`AUDCLNT_E_DEVICE_IN_USE` / `AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED`).
    pub fn observe_exclusive_conflict(&mut self, hresult: i32, message: impl Into<String>) {
        let msg = message.into();
        self.snapshot.exclusive_mode_conflict = Some(msg.clone());
        self.events.push(CaptureEvent::ExclusiveModeConflict {
            hresult,
            message: msg,
        });
    }

    /// Records target PID exit in per-process mode. Preserves `CaptureTarget::ProcessTree` and
    /// NEVER falls back to system-wide `DefaultOutput` (privacy safeguard, locked decision #3).
    pub fn observe_target_pid_exited(&mut self) {
        if let CaptureTarget::ProcessTree { pid, .. } = self.target
            && !self.snapshot.target_pid_exited
        {
            self.snapshot.target_pid_exited = true;
            self.events.push(CaptureEvent::TargetProcessExited { pid });
        }
    }

    /// Records seamless default-device re-routing (e.g. headphone plug/unplug).
    pub fn observe_device_rerouted(&mut self, device_name: impl Into<String>) {
        let name = device_name.into();
        self.snapshot.exclusive_mode_conflict = None;
        self.snapshot.active_device_name = Some(name.clone());
        self.events.push(CaptureEvent::DefaultDeviceRerouted { device_name: name });
    }
}
