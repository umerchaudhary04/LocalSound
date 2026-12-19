#![cfg(all(feature = "jitter", feature = "audio-codec"))]

use std::thread;

use localsound_core::audio_codec::{CHANNELS, OpusDecoderWrapper, OpusEncoderWrapper};
use localsound_core::error::Result;
use localsound_core::jitter::{
    BACKGROUND_SAFETY_CEILING_MS, FrameDecoder, InsertOutcome, JitterEstimator, MAX_PRESET_CEILING_MS,
    MIN_PRESET_CEILING_MS, ReceiverDspPipeline, SpscAudioRing,
};
use localsound_core::model::{AudioPreset, DriftMode};

/// Deterministic constant-tone decoder for rapid 30-simulated-minute (`90,000`-frame) drift runs.
struct DeterministicPcmDecoder {
    phase: u64,
}

impl DeterministicPcmDecoder {
    fn new() -> Self {
        Self { phase: 0 }
    }
}

impl FrameDecoder for DeterministicPcmDecoder {
    fn decode_frame(&mut self, _packet: &[u8], pcm_out: &mut [f32]) -> Result<usize> {
        let frames = 960;
        for i in 0..frames {
            let sample = (((self.phase + i as u64) as f32) * 0.02).sin() * 0.25;
            pcm_out[i * 2] = sample;
            pcm_out[i * 2 + 1] = sample;
        }
        self.phase += frames as u64;
        Ok(frames)
    }

    fn decode_plc(&mut self, frame_samples_per_ch: usize, pcm_out: &mut [f32]) -> Result<usize> {
        pcm_out[..frame_samples_per_ch * 2].fill(0.0);
        Ok(frame_samples_per_ch)
    }
}

fn run_30_min_skew_trace(skew_ppm: f64) {
    let frame_ms = 20.0;
    let total_ticks: usize = 90_000; // 30 simulated minutes at 20 ms/frame
    let sender_period_ms = frame_ms / (1.0 + skew_ppm * 1e-6);

    let (producer, mut consumer) = SpscAudioRing::with_frame_capacity(16_384);
    let mut pipeline = ReceiverDspPipeline::new(
        DeterministicPcmDecoder::new(),
        producer,
        AudioPreset::Balanced20ms,
        DriftMode::PiResampling,
        120,
        64,
    );

    let mut next_send_seq: u16 = 0;
    let mut next_send_ts: u32 = 0;
    let mut next_arrival_ms: f64 = 0.0;
    let dummy_payload = [0xAAu8; 32];
    let mut playout_buf = vec![0.0f32; 960 * CHANNELS];

    let mut underruns: usize = 0;
    let mut overflows: usize = 0;
    let mut consumer_started = false;
    let mut last_pre_pull_fill_ms = 0.0;

    for tick in 0..total_ticks {
        let rx_now_ms = (tick as f64) * frame_ms;

        while next_arrival_ms <= rx_now_ms {
            let outcome = pipeline.ingest_packet(next_send_seq, next_send_ts, &dummy_payload, next_arrival_ms);
            if matches!(outcome, InsertOutcome::AheadOverflowDiscard) {
                overflows += 1;
            }
            next_send_seq = next_send_seq.wrapping_add(1);
            next_send_ts = next_send_ts.wrapping_add(960);
            next_arrival_ms += sender_period_ms;
        }

        let _pushed = pipeline.step_playout_tick().unwrap();
        last_pre_pull_fill_ms = pipeline.total_buffered_ms();
        if !consumer_started && consumer.available_samples() >= playout_buf.len() * 2 {
            consumer_started = true;
        }
        if consumer_started {
            let popped = consumer.pop_interleaved(&mut playout_buf);
            if popped < playout_buf.len() {
                underruns += 1;
            }
        }
    }

    assert!(consumer_started, "Consumer never primed at {skew_ppm} ppm");
    assert_eq!(overflows, 0, "Unexpected buffer overflow at {skew_ppm} ppm");
    assert_eq!(underruns, 0, "Unexpected underrun at {skew_ppm} ppm");
    assert_eq!(pipeline.reorder().plc_count, 0, "Unexpected PLC at {skew_ppm} ppm");

    let fill_err = (last_pre_pull_fill_ms - pipeline.estimator().target_delay_ms()).abs();
    assert!(
        fill_err < 5.0,
        "Buffer did not converge at {skew_ppm} ppm: pre_pull_fill_ms={last_pre_pull_fill_ms}, target_ms={}",
        pipeline.estimator().target_delay_ms()
    );
}

#[test]
fn pi_loop_converges_over_30_min_positive_80_ppm_skew() {
    run_30_min_skew_trace(80.0);
}

#[test]
fn pi_loop_converges_over_30_min_negative_100_ppm_skew() {
    run_30_min_skew_trace(-100.0);
}

#[test]
fn burst_delay_reordering_drops_plc_and_asymmetric_recovery_with_opus() {
    let mut encoder = OpusEncoderWrapper::new(20, 192_000).unwrap();
    let decoder = OpusDecoderWrapper::new().unwrap();
    let (producer, mut consumer) = SpscAudioRing::with_frame_capacity(16_384);

    let mut pipeline = ReceiverDspPipeline::new(
        decoder,
        producer,
        AudioPreset::Balanced20ms,
        DriftMode::PiResampling,
        150,
        64,
    );

    let pcm_in = vec![0.15f32; 960 * CHANNELS];
    let mut pkt = [0u8; 1500];
    let pkt_len = encoder.encode_frame(&pcm_in, &mut pkt).unwrap();
    let encoded = &pkt[..pkt_len];

    // Prime 3 stable packets (0, 1, 2).
    for seq in 0u16..3 {
        let ts = u32::from(seq) * 960;
        let outcome = pipeline.ingest_packet(seq, ts, encoded, f64::from(seq) * 20.0);
        assert_eq!(outcome, InsertOutcome::Inserted);
    }
    let baseline_target = pipeline.estimator().target_delay_ms();

    // Simulate Wi-Fi jitter burst + out-of-order (seq 4 arrives before seq 3; seq 5 is dropped; seq 6 delayed by +65 ms).
    assert_eq!(pipeline.ingest_packet(4, 4 * 960, encoded, 85.0), InsertOutcome::Inserted);
    assert_eq!(pipeline.ingest_packet(3, 3 * 960, encoded, 95.0), InsertOutcome::Inserted);
    assert_eq!(pipeline.ingest_packet(6, 6 * 960, encoded, 185.0), InsertOutcome::Inserted);

    assert!(
        pipeline.estimator().target_delay_ms() > baseline_target,
        "Asymmetric jitter estimator must grow rapidly on Wi-Fi spike"
    );

    // Step playout across seq 0..=6 (6 ticks: tick 0 primes 2 frames into SPSC, so 6 ticks = 7 pops; seq 5 triggers PLC once).
    let mut out = vec![0.0f32; 960 * CHANNELS];
    for _ in 0..6 {
        let _ = pipeline.step_playout_tick().unwrap();
        let _ = consumer.pop_interleaved(&mut out);
    }
    assert_eq!(pipeline.reorder().plc_count, 1);

    // Late packet for already-played seq 5 arrives too late -> discarded & triggers late-drop growth.
    assert_eq!(pipeline.ingest_packet(5, 5 * 960, encoded, 200.0), InsertOutcome::LateDiscard);
    assert_eq!(pipeline.reorder().late_drops, 1);

    // Feed 400 stable packets on continuous 20 ms cadence -> conservative recovery lowers target_delay_ms.
    let peak_target = pipeline.estimator().target_delay_ms();
    for i in 7u16..407 {
        let ts = u32::from(i) * 960;
        let _ = pipeline.ingest_packet(i, ts, encoded, 205.0 + f64::from(i - 7) * 20.0);
        let _ = pipeline.step_playout_tick().unwrap();
        let _ = consumer.pop_interleaved(&mut out);
    }
    assert!(
        pipeline.estimator().target_delay_ms() < peak_target,
        "Conservative recovery must slowly reduce target_delay_ms during stable intervals (peak={peak_target}, end={})",
        pipeline.estimator().target_delay_ms()
    );
}

#[test]
fn two_tier_ceiling_enforces_locked_decision_6() {
    let mut balanced = JitterEstimator::new(AudioPreset::Balanced20ms, 120);
    assert_eq!(balanced.active_ceiling_ms(), 120);

    // Screen-off / background expands ceiling up to 200 ms in Balanced mode.
    balanced.set_background_or_screen_off(true);
    assert_eq!(balanced.active_ceiling_ms(), BACKGROUND_SAFETY_CEILING_MS);

    // Returning to foreground clamps back to preset ceiling (<= 150 ms).
    balanced.set_background_or_screen_off(false);
    assert_eq!(balanced.active_ceiling_ms(), 120);

    // Strict Low Latency mode disables 200 ms background expansion.
    let mut low_latency = JitterEstimator::new(AudioPreset::LowLatency10ms, 80);
    low_latency.set_background_or_screen_off(true);
    assert_eq!(low_latency.active_ceiling_ms(), 80);

    // Bounds clamp preset between 60 and 150 ms.
    let clamped_low = JitterEstimator::new(AudioPreset::Balanced20ms, 10);
    let clamped_high = JitterEstimator::new(AudioPreset::Balanced20ms, 999);
    assert_eq!(clamped_low.active_ceiling_ms(), MIN_PRESET_CEILING_MS);
    assert_eq!(clamped_high.active_ceiling_ms(), MAX_PRESET_CEILING_MS);
}

#[test]
fn bit_perfect_1x_bypass_preserves_exact_pcm_and_spsc_transfers_across_threads() {
    struct ExactEchoDecoder(Vec<f32>);
    impl FrameDecoder for ExactEchoDecoder {
        fn decode_frame(&mut self, _packet: &[u8], pcm_out: &mut [f32]) -> Result<usize> {
            let len = self.0.len();
            pcm_out[..len].copy_from_slice(&self.0);
            Ok(len / 2)
        }
        fn decode_plc(&mut self, frame_samples_per_ch: usize, pcm_out: &mut [f32]) -> Result<usize> {
            pcm_out[..frame_samples_per_ch * 2].fill(0.0);
            Ok(frame_samples_per_ch)
        }
    }

    let expected: Vec<f32> = (0..(960 * 2)).map(|i| ((i % 97) as f32) * 0.003125 - 0.15).collect();
    let (producer, mut consumer) = SpscAudioRing::with_frame_capacity(4096);
    let mut pipeline = ReceiverDspPipeline::new(
        ExactEchoDecoder(expected.clone()),
        producer,
        AudioPreset::Balanced20ms,
        DriftMode::BitPerfect1x,
        100,
        32,
    );

    // Prime 3 packets (60 ms >= Balanced 50 ms target).
    pipeline.ingest_packet(0, 0, &[1], 0.0);
    pipeline.ingest_packet(1, 960, &[1], 20.0);
    pipeline.ingest_packet(2, 1920, &[1], 40.0);
    let pushed = pipeline.step_playout_tick().unwrap();
    assert!(pushed >= expected.len());

    // Verify SPSC lock-free cross-thread consumption preserves bit-exact PCM.
    let expected_len = expected.len();
    let handle = thread::spawn(move || {
        let mut received = vec![0.0f32; expected_len];
        let count = consumer.pop_interleaved(&mut received);
        (count, received)
    });

    let (count, received) = handle.join().unwrap();
    assert_eq!(count, expected.len());
    assert_eq!(received, expected);
}
