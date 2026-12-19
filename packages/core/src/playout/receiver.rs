use std::io::ErrorKind;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use tokio::runtime::Handle;
use tokio::sync::Notify;

use crate::audio_codec::{OpusDecoderWrapper, RtpPacketRef};
use crate::error::Result;
use crate::http::guards::SessionCoordinator;
use crate::jitter::{ReceiverDspPipeline, SpscAudioConsumer, SpscAudioRing};
use crate::model::{AudioPreset, DriftMode};
use crate::playout::{AudioPlayoutBackend, BackgroundState, PlayoutStats};

const DEFAULT_REORDER_SLOTS: usize = 64;
/// 500 ms stereo ring capacity at 48 kHz (`24_000` frames) giving headroom above the 200 ms ceiling.
const DEFAULT_RING_CAPACITY_FRAMES: usize = 24_000;

#[derive(Debug, Clone, Copy)]
pub struct UdpReceiverConfig {
    pub preset: AudioPreset,
    pub drift_mode: DriftMode,
    pub foreground_ceiling_ms: u16,
    pub reorder_slots: usize,
    pub ring_capacity_frames: usize,
}

impl Default for UdpReceiverConfig {
    fn default() -> Self {
        Self {
            preset: AudioPreset::Balanced20ms,
            drift_mode: DriftMode::PiResampling,
            foreground_ceiling_ms: 120,
            reorder_slots: DEFAULT_REORDER_SLOTS,
            ring_capacity_frames: DEFAULT_RING_CAPACITY_FRAMES,
        }
    }
}

/// UDP media receiver + adaptive jitter / PI-drift DSP worker pushing `48 kHz` stereo `f32` PCM
/// into the lock-free `SpscAudioRing` drained by Oboe / CoreAudio / Mock playout callbacks.
pub struct UdpAudioReceiver {
    socket: UdpSocket,
    local_port: u16,
    coordinator: SessionCoordinator,
    pipeline: ReceiverDspPipeline<OpusDecoderWrapper>,
    background_state: BackgroundState,
    paused: Arc<AtomicBool>,
    underruns: Arc<AtomicU64>,
    peak_left_bits: Arc<AtomicU32>,
    peak_right_bits: Arc<AtomicU32>,
    stats: PlayoutStats,
    frame_duration_ms: u16,
}

impl UdpAudioReceiver {
    /// Binds a non-blocking UDP socket onto `bind_addr` and allocates the lock-free SPSC audio ring.
    pub fn bind(
        bind_addr: SocketAddr,
        coordinator: SessionCoordinator,
        background_state: BackgroundState,
        cfg: UdpReceiverConfig,
    ) -> Result<(Self, SpscAudioConsumer)> {
        let socket = UdpSocket::bind(bind_addr)?;
        socket.set_nonblocking(true)?;
        let local_port = socket.local_addr()?.port();

        let decoder = OpusDecoderWrapper::new()?;
        let (producer, consumer) = SpscAudioRing::with_frame_capacity(cfg.ring_capacity_frames);
        let pipeline = ReceiverDspPipeline::new(
            decoder,
            producer,
            cfg.preset,
            cfg.drift_mode,
            cfg.foreground_ceiling_ms,
            cfg.reorder_slots,
        );

        let mut receiver = Self {
            socket,
            local_port,
            coordinator,
            pipeline,
            background_state,
            paused: Arc::new(AtomicBool::new(false)),
            underruns: Arc::new(AtomicU64::new(0)),
            peak_left_bits: Arc::new(AtomicU32::new(0)),
            peak_right_bits: Arc::new(AtomicU32::new(0)),
            stats: PlayoutStats::default(),
            frame_duration_ms: cfg.preset.frame_duration_ms(),
        };
        receiver.pipeline.set_background_or_screen_off(receiver.background_state.is_background());
        receiver.refresh_stats();

        Ok((receiver, consumer))
    }

    pub const fn local_port(&self) -> u16 {
        self.local_port
    }

    pub const fn frame_duration_ms(&self) -> u16 {
        self.frame_duration_ms
    }

    pub fn paused_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.paused)
    }

    pub fn underrun_counter(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.underruns)
    }

    pub fn peak_monitors(&self) -> (Arc<AtomicU32>, Arc<AtomicU32>) {
        (Arc::clone(&self.peak_left_bits), Arc::clone(&self.peak_right_bits))
    }

    pub fn background_state(&self) -> &BackgroundState {
        &self.background_state
    }

    pub fn set_background_or_screen_off(&mut self, background_or_screen_off: bool) {
        self.background_state.set(background_or_screen_off);
        self.pipeline.set_background_or_screen_off(background_or_screen_off);
        self.refresh_stats();
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    pub fn set_drift_mode(&mut self, drift_mode: DriftMode) {
        self.pipeline.set_drift_mode(drift_mode);
    }

    pub const fn active_ceiling_ms(&self) -> u16 {
        self.pipeline.estimator().active_ceiling_ms()
    }

    /// Parses and validates a single UDP datagram against `SessionCoordinator::active_session_token()`.
    pub fn ingest_datagram(&mut self, datagram: &[u8], arrival_ms: f64) -> bool {
        let Ok(pkt) = RtpPacketRef::parse(datagram) else {
            self.stats.packets_malformed += 1;
            return false;
        };

        if pkt.validate_against_coordinator(&self.coordinator).is_err() {
            self.stats.packets_rejected_token += 1;
            return false;
        }

        self.pipeline
            .ingest_packet(pkt.header.sequence_number, pkt.header.timestamp, pkt.payload, arrival_ms);
        self.stats.packets_received += 1;
        true
    }

    /// Non-blocking drain of all UDP packets currently queued in the OS socket buffer.
    pub fn drain_socket(&mut self, arrival_ms: f64) -> usize {
        let mut accepted = 0usize;
        let mut scratch = [0u8; 2048];
        loop {
            match self.socket.recv_from(&mut scratch) {
                Ok((len, _)) => {
                    if self.ingest_datagram(&scratch[..len], arrival_ms) {
                        accepted += 1;
                    }
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        accepted
    }

    /// Advances the receiver DSP pipeline by one frame tick and refreshes telemetry.
    pub fn step_tick(&mut self) -> Result<usize> {
        let bg = self.background_state.is_background();
        self.pipeline.set_background_or_screen_off(bg);

        let pushed = if self.paused.load(Ordering::Acquire) {
            0
        } else {
            self.pipeline.step_playout_tick()?
        };
        self.refresh_stats();
        Ok(pushed)
    }

    pub fn stats(&self) -> PlayoutStats {
        self.stats.clone()
    }

    fn refresh_stats(&mut self) {
        let plc = self.pipeline.reorder().plc_count;
        let late = self.pipeline.reorder().late_drops;
        let total = self.stats.packets_received + plc + late;
        let loss_rate = if total == 0 {
            0.0
        } else {
            ((plc + late) as f64) / (total as f64)
        };

        self.stats.buffer_ms = self.pipeline.total_buffered_ms();
        self.stats.target_buffer_ms = self.pipeline.estimator().target_delay_ms();
        self.stats.active_ceiling_ms = self.pipeline.estimator().active_ceiling_ms();
        self.stats.jitter_ms = self.pipeline.estimator().smoothed_jitter_ms();
        self.stats.loss_rate = loss_rate;
        self.stats.drift_ppm = (self.pipeline.resampler().current_ratio() - 1.0) * 1_000_000.0;
        self.stats.callback_underruns = self.underruns.load(Ordering::Relaxed);
        self.stats.peak_left = f32::from_bits(self.peak_left_bits.load(Ordering::Relaxed));
        self.stats.peak_right = f32::from_bits(self.peak_right_bits.load(Ordering::Relaxed));
    }
}

/// Active Tokio-supervised receiver session managing `UdpAudioReceiver` + an `AudioPlayoutBackend`.
pub struct PlayoutSessionHandle {
    local_port: u16,
    paused: Arc<AtomicBool>,
    bit_perfect_mode: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    stop_notify: Arc<Notify>,
    stats: Arc<RwLock<PlayoutStats>>,
}

impl PlayoutSessionHandle {
    /// Spawns the UDP/DSP receiver loop on `rt_handle` and starts `backend` draining `SpscAudioConsumer`.
    pub fn start(
        rt_handle: &Handle,
        mut receiver: UdpAudioReceiver,
        consumer: SpscAudioConsumer,
        mut backend: Box<dyn AudioPlayoutBackend>,
        initial_drift_mode: DriftMode,
    ) -> Result<Self> {
        let local_port = receiver.local_port();
        let frame_duration_ms = receiver.frame_duration_ms();
        let paused = receiver.paused_flag();
        let underruns = receiver.underrun_counter();
        let initial_stats = receiver.stats();
        let stats = Arc::new(RwLock::new(initial_stats));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_notify = Arc::new(Notify::new());
        let bit_perfect_mode = Arc::new(AtomicBool::new(matches!(initial_drift_mode, DriftMode::BitPerfect1x)));

        backend.start(consumer, Arc::clone(&paused), underruns)?;

        let stats_clone = Arc::clone(&stats);
        let stop_flag_clone = Arc::clone(&stop_flag);
        let stop_notify_clone = Arc::clone(&stop_notify);
        let bit_perfect_clone = Arc::clone(&bit_perfect_mode);

        rt_handle.spawn(async move {
            let started_at = Instant::now();
            let mut tick = tokio::time::interval(Duration::from_millis(u64::from(frame_duration_ms)));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut last_drift_bit_perfect = bit_perfect_clone.load(Ordering::Acquire);

            while !stop_flag_clone.load(Ordering::Acquire) {
                tokio::select! {
                    _ = stop_notify_clone.notified() => break,
                    _ = tick.tick() => {
                        let wants_bit_perfect = bit_perfect_clone.load(Ordering::Acquire);
                        if wants_bit_perfect != last_drift_bit_perfect {
                            last_drift_bit_perfect = wants_bit_perfect;
                            receiver.set_drift_mode(if wants_bit_perfect {
                                DriftMode::BitPerfect1x
                            } else {
                                DriftMode::PiResampling
                            });
                        }

                        let arrival_ms = started_at.elapsed().as_secs_f64() * 1000.0;
                        let _ = receiver.drain_socket(arrival_ms);
                        let _ = receiver.step_tick();
                        if let Ok(mut guard) = stats_clone.write() {
                            *guard = receiver.stats();
                        }
                    }
                }
            }

            backend.stop();
        });

        Ok(Self {
            local_port,
            paused,
            bit_perfect_mode,
            stop_flag,
            stop_notify,
            stats,
        })
    }

    pub const fn local_port(&self) -> u16 {
        self.local_port
    }

    pub fn paused_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.paused)
    }

    pub fn set_drift_mode(&self, drift_mode: DriftMode) {
        self.bit_perfect_mode
            .store(matches!(drift_mode, DriftMode::BitPerfect1x), Ordering::Release);
    }

    pub fn stats_snapshot(&self) -> PlayoutStats {
        self.stats.read().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Release);
        self.stop_notify.notify_waiters();
    }
}

impl Drop for PlayoutSessionHandle {
    fn drop(&mut self) {
        self.stop();
    }
}
