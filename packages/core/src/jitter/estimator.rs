use crate::model::AudioPreset;

/// Foreground/screen-on minimum and maximum preset jitter bounds (`60–150 ms`).
pub const MIN_PRESET_CEILING_MS: u16 = 60;
pub const MAX_PRESET_CEILING_MS: u16 = 150;
/// Automatic background/screen-off safety ceiling (`200 ms`, disabled in strict Low Latency mode).
pub const BACKGROUND_SAFETY_CEILING_MS: u16 = 200;

/// Two-tier jitter ceiling configuration enforcing locked decision #6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwoTierCeilingConfig {
    pub foreground_ceiling_ms: u16,
    pub background_safety_ceiling_ms: u16,
    pub strict_low_latency: bool,
}

impl TwoTierCeilingConfig {
    pub fn from_preset(preset: AudioPreset, foreground_ceiling_ms: u16) -> Self {
        Self {
            foreground_ceiling_ms: foreground_ceiling_ms.clamp(MIN_PRESET_CEILING_MS, MAX_PRESET_CEILING_MS),
            background_safety_ceiling_ms: BACKGROUND_SAFETY_CEILING_MS,
            strict_low_latency: matches!(preset, AudioPreset::LowLatency10ms),
        }
    }

    /// Returns the active jitter ceiling in milliseconds given the current mobile screen/lifecycle state.
    pub const fn active_ceiling_ms(&self, background_or_screen_off: bool) -> u16 {
        if !self.strict_low_latency && background_or_screen_off {
            if self.foreground_ceiling_ms > self.background_safety_ceiling_ms {
                self.foreground_ceiling_ms
            } else {
                self.background_safety_ceiling_ms
            }
        } else {
            self.foreground_ceiling_ms
        }
    }
}

/// Asymmetric adaptive jitter estimator driven by RFC 3550 smoothed jitter (`J = J + (|D| - J) / 16`).
#[derive(Debug, Clone)]
pub struct JitterEstimator {
    ceiling_cfg: TwoTierCeilingConfig,
    background_or_screen_off: bool,
    min_target_ms: f64,
    target_delay_ms: f64,
    rfc3550_jitter_ms: f64,
    growth_step_ms: f64,
    recovery_step_ms: f64,
    stable_window_packets: u32,
    stable_packets: u32,
    last_sender_ts: Option<u32>,
    unwrapped_sender_ticks: i64,
    last_transit_ms: Option<f64>,
}

impl JitterEstimator {
    pub fn new(preset: AudioPreset, foreground_ceiling_ms: u16) -> Self {
        let ceiling_cfg = TwoTierCeilingConfig::from_preset(preset, foreground_ceiling_ms);
        let (min_target_ms, initial_target_ms): (f64, f64) = match preset {
            AudioPreset::LowLatency10ms => (20.0, 20.0),
            AudioPreset::Balanced20ms => (50.0, 50.0),
            AudioPreset::HighStability => (60.0, 80.0),
        };
        let ceiling = f64::from(ceiling_cfg.active_ceiling_ms(false));
        Self {
            ceiling_cfg,
            background_or_screen_off: false,
            min_target_ms: min_target_ms.min(ceiling),
            target_delay_ms: initial_target_ms.min(ceiling),
            rfc3550_jitter_ms: 0.0,
            growth_step_ms: 10.0,
            recovery_step_ms: 0.5,
            stable_window_packets: 100,
            stable_packets: 0,
            last_sender_ts: None,
            unwrapped_sender_ticks: 0,
            last_transit_ms: None,
        }
    }

    /// Updates background/screen-off tier state and immediately enforces the new active ceiling.
    pub fn set_background_or_screen_off(&mut self, background_or_screen_off: bool) {
        self.background_or_screen_off = background_or_screen_off;
        let ceiling = f64::from(self.active_ceiling_ms());
        if self.target_delay_ms > ceiling {
            self.target_delay_ms = ceiling;
        }
    }

    pub const fn active_ceiling_ms(&self) -> u16 {
        self.ceiling_cfg.active_ceiling_ms(self.background_or_screen_off)
    }

    pub const fn target_delay_ms(&self) -> f64 {
        self.target_delay_ms
    }

    pub const fn smoothed_jitter_ms(&self) -> f64 {
        self.rfc3550_jitter_ms
    }

    /// Records a packet arrival (`sender_rtp_ts` at `48 kHz`, local `arrival_ms`) and updates
    /// RFC 3550 smoothed jitter + asymmetric target delay.
    pub fn observe_arrival(&mut self, sender_rtp_ts: u32, arrival_ms: f64) {
        if let Some(prev_ts) = self.last_sender_ts {
            let delta_ticks = sender_rtp_ts.wrapping_sub(prev_ts) as i32;
            self.unwrapped_sender_ticks = self.unwrapped_sender_ticks.saturating_add(i64::from(delta_ticks));
        } else {
            self.unwrapped_sender_ticks = i64::from(sender_rtp_ts);
        }
        self.last_sender_ts = Some(sender_rtp_ts);

        let sender_ms = (self.unwrapped_sender_ticks as f64) / 48.0;
        let transit_ms = arrival_ms - sender_ms;

        if let Some(prev_transit) = self.last_transit_ms {
            let d = (transit_ms - prev_transit).abs();
            // RFC 3550 smoothed jitter: J = J + (|D| - J) / 16
            self.rfc3550_jitter_ms += (d - self.rfc3550_jitter_ms) / 16.0;
        }
        self.last_transit_ms = Some(transit_ms);

        let ceiling = f64::from(self.active_ceiling_ms());
        let desired = (self.min_target_ms + 4.0 * self.rfc3550_jitter_ms).clamp(self.min_target_ms, ceiling);

        if desired > self.target_delay_ms {
            // Fast asymmetric growth on congestion spikes.
            self.target_delay_ms = desired.max(self.target_delay_ms + self.growth_step_ms).min(ceiling);
            self.stable_packets = 0;
        } else if self.target_delay_ms > desired {
            // Conservative recovery after sustained drop-free stability.
            self.stable_packets = self.stable_packets.saturating_add(1);
            if self.stable_packets >= self.stable_window_packets {
                self.target_delay_ms = (self.target_delay_ms - self.recovery_step_ms).max(desired);
                self.stable_packets = 0;
            }
        } else {
            self.stable_packets = 0;
        }
    }

    /// Expands target delay rapidly when a packet arrives too late to be played out.
    pub fn record_late_drop(&mut self) {
        let ceiling = f64::from(self.active_ceiling_ms());
        self.target_delay_ms = (self.target_delay_ms + self.growth_step_ms).min(ceiling);
        self.stable_packets = 0;
    }
}
