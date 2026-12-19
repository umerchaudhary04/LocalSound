use crate::model::DriftMode;

const CHANNELS: usize = 2;

/// Heavily smoothed buffer-level estimator + PI-loop adaptive stereo resampler.
///
/// Replaces WSOLA time-stretching to prevent transient doubling ("flamming"), while supporting
/// a `1.0x Bit-Perfect` bypass toggle (`DriftMode::BitPerfect1x`).
#[derive(Debug, Clone)]
pub struct PiDriftResampler {
    mode: DriftMode,
    sample_rate_hz: f64,
    ema_tau_sec: f64,
    kp: f64,
    ki: f64,
    smoothed_fill_ms: Option<f64>,
    integral: f64,
    ratio: f64,
    phase: f64,
    /// Trailing 4 stereo frames `[t-4, t-3, t-2, t-1]` for phase-continuous cubic interpolation.
    history: [[f32; CHANNELS]; 4],
    history_primed: bool,
}

impl PiDriftResampler {
    pub fn new(mode: DriftMode, sample_rate_hz: u32) -> Self {
        Self {
            mode,
            sample_rate_hz: f64::from(sample_rate_hz),
            ema_tau_sec: 0.5,
            kp: 0.15,
            ki: 0.005,
            smoothed_fill_ms: None,
            integral: 0.0,
            ratio: 1.0,
            phase: 0.0,
            history: [[0.0; CHANNELS]; 4],
            history_primed: false,
        }
    }

    pub const fn mode(&self) -> DriftMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: DriftMode) {
        if self.mode != mode {
            self.mode = mode;
            self.ratio = 1.0;
            self.integral = 0.0;
            self.phase = 0.0;
            self.smoothed_fill_ms = None;
            self.history_primed = false;
        }
    }

    pub const fn current_ratio(&self) -> f64 {
        self.ratio
    }

    pub const fn smoothed_fill_ms(&self) -> f64 {
        match self.smoothed_fill_ms {
            Some(v) => v,
            None => 0.0,
        }
    }

    /// Updates the EMA buffer-fill estimator and PI-loop fractional resampling ratio (`0.995..=1.005`).
    pub fn update_control(&mut self, instant_fill_ms: f64, target_fill_ms: f64, dt_sec: f64) -> f64 {
        if matches!(self.mode, DriftMode::BitPerfect1x) {
            self.ratio = 1.0;
            return 1.0;
        }

        let alpha = 1.0 - (-dt_sec / self.ema_tau_sec).exp();
        let smoothed = match self.smoothed_fill_ms {
            Some(prev) => prev + alpha * (instant_fill_ms - prev),
            None => instant_fill_ms,
        };
        self.smoothed_fill_ms = Some(smoothed);

        let error_sec = (smoothed - target_fill_ms) / 1000.0;
        self.integral = (self.integral + error_sec * dt_sec).clamp(-1.0, 1.0);
        let delta = self.kp * error_sec + self.ki * self.integral;
        self.ratio = (1.0 + delta).clamp(0.995, 1.005);
        self.ratio
    }

    /// Processes an interleaved stereo PCM frame (`input_interleaved.len() == in_frames * 2`),
    /// writing resampled stereo samples into `out_interleaved` and returning total **interleaved f32s** written.
    ///
    /// In `DriftMode::BitPerfect1x`, copies `input_interleaved` directly at `1.0x` with zero modification.
    pub fn process_interleaved(&mut self, input_interleaved: &[f32], out_interleaved: &mut [f32]) -> usize {
        let in_frames = input_interleaved.len() / CHANNELS;
        if in_frames == 0 {
            return 0;
        }

        if matches!(self.mode, DriftMode::BitPerfect1x) {
            let count = input_interleaved.len().min(out_interleaved.len());
            out_interleaved[..count].copy_from_slice(&input_interleaved[..count]);
            return count;
        }

        if !self.history_primed {
            let first = [input_interleaved[0], input_interleaved[1]];
            self.history = [first; 4];
            self.history_primed = true;
        }

        // Virtual stream coordinates:
        // indices 0..4 correspond to `self.history[0..4]`,
        // indices 4..4 + in_frames correspond to `input_interleaved`.
        // We interpolate at `pos = 1.0 + self.phase`, advancing by `self.ratio` while `pos + 2.0 < 4 + in_frames`
        // (or using clamped tail sample within the final 2 samples of the current chunk).
        let total_virtual = 4 + in_frames;
        let max_out_frames = out_interleaved.len() / CHANNELS;
        let mut out_idx = 0usize;

        let sample_at = |vidx: usize, ch: usize| -> f32 {
            if vidx < 4 {
                self.history[vidx][ch]
            } else {
                let rel = (vidx - 4).min(in_frames - 1);
                input_interleaved[rel * CHANNELS + ch]
            }
        };

        // Keep `phase` anchored so [base - 1, base, base + 1, base + 2] stays within `0..total_virtual`.
        while out_idx < max_out_frames {
            let virtual_pos = 2.0 + self.phase;
            if virtual_pos < 1.0 {
                self.phase += self.ratio;
                continue;
            }
            let base = virtual_pos.floor() as usize;
            if base + 2 >= total_virtual {
                break;
            }
            let t = (virtual_pos - (base as f64)) as f32;

            for ch in 0..CHANNELS {
                let ym1 = sample_at(base - 1, ch);
                let y0 = sample_at(base, ch);
                let y1 = sample_at(base + 1, ch);
                let y2 = sample_at(base + 2, ch);
                out_interleaved[out_idx * CHANNELS + ch] = catmull_rom(ym1, y0, y1, y2, t);
            }

            out_idx += 1;
            self.phase += self.ratio;
        }

        // Shift phase by `in_frames` so it stays anchored to the next frame's boundary.
        self.phase -= in_frames as f64;

        // Update trailing 4-frame history from the end of `history + input_interleaved`.
        let mut new_hist = [[0.0f32; CHANNELS]; 4];
        for (h_i, slot) in new_hist.iter_mut().enumerate() {
            let src_vidx = total_virtual - 4 + h_i;
            slot[0] = sample_at(src_vidx, 0);
            slot[1] = sample_at(src_vidx, 1);
        }
        self.history = new_hist;

        out_idx * CHANNELS
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }
}

#[inline]
fn catmull_rom(ym1: f32, y0: f32, y1: f32, y2: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * y0)
        + (-ym1 + y1) * t
        + (2.0 * ym1 - 5.0 * y0 + 4.0 * y1 - y2) * t2
        + (-ym1 + 3.0 * y0 - 3.0 * y1 + y2) * t3)
}
