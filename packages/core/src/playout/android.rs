use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use oboe::{
    AudioOutputCallback, AudioOutputStreamSafe, AudioStream, AudioStreamAsync, AudioStreamBuilder, ContentType,
    DataCallbackResult, Error as OboeError, Output, PerformanceMode, SharingMode, Stereo, Usage,
};

use crate::error::{LocalSoundError, Result};
use crate::jitter::SpscAudioConsumer;
use crate::playout::AudioPlayoutBackend;

const CALLBACK_CHUNK_FRAMES: usize = 1024;

struct LocalSoundOboeCallback {
    consumer: SpscAudioConsumer,
    paused: Arc<AtomicBool>,
    underruns: Arc<AtomicU64>,
    scratch: [f32; CALLBACK_CHUNK_FRAMES * 2],
}

impl AudioOutputCallback for LocalSoundOboeCallback {
    type FrameType = (f32, Stereo);

    fn on_audio_ready(
        &mut self,
        _audio_stream: &mut dyn AudioOutputStreamSafe,
        audio_data: &mut [(f32, f32)],
    ) -> DataCallbackResult {
        // Real-time guarantee (locked decision #2): lock-free SPSC drain only, zero heap
        // allocations, zero mutexes, zero JNI/FFI calls, zero panics.
        if self.paused.load(Ordering::Relaxed) {
            for frame in audio_data.iter_mut() {
                *frame = (0.0, 0.0);
            }
            return DataCallbackResult::Continue;
        }

        let mut offset = 0usize;
        while offset < audio_data.len() {
            let chunk_frames = (audio_data.len() - offset).min(CALLBACK_CHUNK_FRAMES);
            let sample_count = chunk_frames * 2;
            let buf = &mut self.scratch[..sample_count];
            let read = self.consumer.pop_interleaved(buf);
            if read < sample_count {
                self.underruns.fetch_add(1, Ordering::Relaxed);
            }
            for i in 0..chunk_frames {
                audio_data[offset + i] = (buf[i * 2], buf[i * 2 + 1]);
            }
            offset += chunk_frames;
        }

        DataCallbackResult::Continue
    }

    fn on_error_before_close(&mut self, _audio_stream: &mut dyn AudioOutputStreamSafe, error: OboeError) {
        tracing::warn!(?error, "Oboe audio output error before close");
    }

    fn on_error_after_close(&mut self, _audio_stream: &mut dyn AudioOutputStreamSafe, error: OboeError) {
        tracing::warn!(?error, "Oboe audio output closed due to error/route change");
    }
}

struct SendOboeStream(AudioStreamAsync<Output, LocalSoundOboeCallback>);

// SAFETY: `OboePlayoutBackend` controls start/stop strictly sequentially on the supervisor lifecycle,
// and Oboe invokes `AudioOutputCallback` exclusively on its internal audio thread while the
// control thread only invokes `AudioStream::start` / `stop` / `close`.
unsafe impl Send for SendOboeStream {}

/// Android Oboe low-latency output backend (`PerformanceMode::LowLatency`, `SharingMode::Shared`).
#[derive(Default)]
pub struct OboePlayoutBackend {
    stream: Option<SendOboeStream>,
}

impl OboePlayoutBackend {
    pub fn new() -> Self {
        Self { stream: None }
    }
}

impl AudioPlayoutBackend for OboePlayoutBackend {
    fn start(&mut self, consumer: SpscAudioConsumer, paused: Arc<AtomicBool>, underruns: Arc<AtomicU64>) -> Result<()> {
        self.stop();

        let callback = LocalSoundOboeCallback {
            consumer,
            paused,
            underruns,
            scratch: [0.0; CALLBACK_CHUNK_FRAMES * 2],
        };

        let mut stream = AudioStreamBuilder::default()
            .set_performance_mode(PerformanceMode::LowLatency)
            .set_sharing_mode(SharingMode::Shared)
            .set_usage(Usage::Media)
            .set_content_type(ContentType::Music)
            .set_format::<f32>()
            .set_stereo()
            .set_sample_rate(48_000)
            .set_callback(callback)
            .open_stream()
            .map_err(|e| LocalSoundError::Playout(format!("Failed to open Oboe output stream: {e:?}")))?;

        stream
            .start()
            .map_err(|e| LocalSoundError::Playout(format!("Failed to start Oboe output stream: {e:?}")))?;

        self.stream = Some(SendOboeStream(stream));
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(mut stream) = self.stream.take() {
            let _ = stream.0.stop();
            let _ = stream.0.close();
        }
    }
}

impl Drop for OboePlayoutBackend {
    fn drop(&mut self) {
        self.stop();
    }
}
