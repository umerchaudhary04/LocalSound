use crate::error::Result;
use crate::jitter::estimator::JitterEstimator;
use crate::jitter::reorder_buffer::{InsertOutcome, PopOutcome, ReorderBuffer};
use crate::jitter::resampler::PiDriftResampler;
use crate::jitter::ring_bridge::SpscAudioProducer;
use crate::model::{AudioPreset, DriftMode};

/// Codec abstraction allowing `ReceiverDspPipeline` to run with real `OpusDecoderWrapper`
/// or deterministic PCM/mock decoders in trace tests.
pub trait FrameDecoder {
    /// Decodes `packet` into interleaved `48 kHz` stereo `f32` samples and returns samples **per channel**.
    fn decode_frame(&mut self, packet: &[u8], pcm_out: &mut [f32]) -> Result<usize>;

    /// Synthesizes `frame_samples_per_ch` concealed stereo samples per channel via Packet Loss Concealment.
    fn decode_plc(&mut self, frame_samples_per_ch: usize, pcm_out: &mut [f32]) -> Result<usize>;
}

#[cfg(feature = "audio-codec")]
impl FrameDecoder for crate::audio_codec::OpusDecoderWrapper {
    fn decode_frame(&mut self, packet: &[u8], pcm_out: &mut [f32]) -> Result<usize> {
        self.decode_frame(packet, pcm_out)
    }

    fn decode_plc(&mut self, frame_samples_per_ch: usize, pcm_out: &mut [f32]) -> Result<usize> {
        self.decode_plc(frame_samples_per_ch, pcm_out)
    }
}

/// Complete receiver-side DSP worker coordinating sequence reordering, RFC 3550 jitter estimation,
/// Opus decode/PLC, PI-loop clock-drift resampling (or `1.0x Bit-Perfect` bypass), and lock-free
/// SPSC ring output.
pub struct ReceiverDspPipeline<D: FrameDecoder> {
    decoder: D,
    reorder: ReorderBuffer,
    estimator: JitterEstimator,
    resampler: PiDriftResampler,
    producer: SpscAudioProducer,
    frame_duration_ms: u16,
    frame_samples_per_ch: usize,
    primed: bool,
    decode_scratch: Vec<f32>,
    resample_scratch: Vec<f32>,
}

impl<D: FrameDecoder> ReceiverDspPipeline<D> {
    pub fn new(
        decoder: D,
        producer: SpscAudioProducer,
        preset: AudioPreset,
        drift_mode: DriftMode,
        foreground_ceiling_ms: u16,
        reorder_slots: usize,
    ) -> Self {
        let frame_duration_ms = preset.frame_duration_ms();
        let frame_samples_per_ch = usize::from(frame_duration_ms) * 48;
        let max_interleaved = (frame_samples_per_ch + 64) * 2;
        Self {
            decoder,
            reorder: ReorderBuffer::new(reorder_slots),
            estimator: JitterEstimator::new(preset, foreground_ceiling_ms),
            resampler: PiDriftResampler::new(drift_mode, 48_000),
            producer,
            frame_duration_ms,
            frame_samples_per_ch,
            primed: false,
            decode_scratch: vec![0.0; frame_samples_per_ch * 2],
            resample_scratch: vec![0.0; max_interleaved],
        }
    }

    pub fn set_background_or_screen_off(&mut self, background_or_screen_off: bool) {
        self.estimator.set_background_or_screen_off(background_or_screen_off);
    }

    pub fn set_drift_mode(&mut self, mode: DriftMode) {
        self.resampler.set_mode(mode);
    }

    pub const fn estimator(&self) -> &JitterEstimator {
        &self.estimator
    }

    pub const fn reorder(&self) -> &ReorderBuffer {
        &self.reorder
    }

    pub const fn resampler(&self) -> &PiDriftResampler {
        &self.resampler
    }

    pub const fn producer(&self) -> &SpscAudioProducer {
        &self.producer
    }

    pub fn is_primed(&self) -> bool {
        self.primed
    }

    /// Returns total buffered audio duration across the reorder queue and SPSC ring buffer.
    pub fn total_buffered_ms(&self) -> f64 {
        let queued_frames_ms = (self.reorder.buffered_count() as f64) * f64::from(self.frame_duration_ms);
        queued_frames_ms + self.producer.queued_ms()
    }

    /// Ingests an incoming validated RTP payload into the sequence-ordered jitter buffer.
    pub fn ingest_packet(&mut self, seq: u16, timestamp: u32, payload: &[u8], arrival_ms: f64) -> InsertOutcome {
        let outcome = self.reorder.insert(seq, timestamp, payload);
        match outcome {
            InsertOutcome::Inserted => {
                self.estimator.observe_arrival(timestamp, arrival_ms);
                if !self.primed && self.total_buffered_ms() >= self.estimator.target_delay_ms() {
                    self.primed = true;
                }
            }
            InsertOutcome::LateDiscard => {
                self.estimator.record_late_drop();
            }
            InsertOutcome::Duplicate | InsertOutcome::AheadOverflowDiscard | InsertOutcome::PayloadTooLarge => {}
        }
        outcome
    }

    /// Advances playout by one frame tick (`10 ms` or `20 ms`): updates PI drift ratio, decodes or
    /// invokes PLC, resamples (or passes through at `1.0x`), and pushes into the lock-free SPSC ring.
    ///
    /// Returns the number of interleaved `f32` samples pushed into the SPSC ring (`0` while priming).
    pub fn step_playout_tick(&mut self) -> Result<usize> {
        if !self.primed {
            if self.total_buffered_ms() < self.estimator.target_delay_ms() {
                return Ok(0);
            }
            self.primed = true;
        }

        let fill_ms = self.total_buffered_ms();
        let target_ms = self.estimator.target_delay_ms();
        let dt_sec = f64::from(self.frame_duration_ms) / 1000.0;
        self.resampler.update_control(fill_ms, target_ms, dt_sec);

        // Maintain a 1–2 frame cushion inside the lock-free SPSC ring so OS playout callbacks
        // never underflow on sub-sample resampling boundaries, without draining the reorder
        // buffer into unnecessary PLC when negative-ppm expansion already covers the next pull.
        let high_water_ms = f64::from(self.frame_duration_ms) * 2.25;
        let low_water_ms = f64::from(self.frame_duration_ms);
        let max_pops = if self.producer.queued_ms() < low_water_ms { 2 } else { 1 };

        let mut total_pushed = 0usize;
        for _ in 0..max_pops {
            if self.producer.queued_ms() >= high_water_ms {
                break;
            }
            if self.reorder.buffered_count() == 0 && self.producer.queued_ms() >= low_water_ms {
                break;
            }
            let decoded_per_ch = match self.reorder.pop_next() {
                PopOutcome::Packet { payload, .. } => self.decoder.decode_frame(payload, &mut self.decode_scratch)?,
                PopOutcome::MissingPlc { .. } => self.decoder.decode_plc(self.frame_samples_per_ch, &mut self.decode_scratch)?,
            };

            let decoded_interleaved = decoded_per_ch * 2;
            let out_interleaved = self
                .resampler
                .process_interleaved(&self.decode_scratch[..decoded_interleaved], &mut self.resample_scratch);

            total_pushed += self.producer.push_interleaved(&self.resample_scratch[..out_interleaved]);
        }

        Ok(total_pushed)
    }
}
