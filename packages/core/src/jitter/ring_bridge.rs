use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

/// Lock-free Single-Producer Single-Consumer (SPSC) audio ring buffer boundary for Phase 4
/// Oboe (`AudioOutputCallback`) and CoreAudio pull callbacks.
pub struct SpscAudioRing;

impl SpscAudioRing {
    /// Creates a pre-allocated SPSC stereo `f32` ring buffer with capacity `capacity_frames * 2`.
    pub fn with_frame_capacity(capacity_frames: usize) -> (SpscAudioProducer, SpscAudioConsumer) {
        let cap_samples = capacity_frames.max(64) * 2;
        let rb = HeapRb::<f32>::new(cap_samples);
        let (prod, cons) = rb.split();
        (SpscAudioProducer { inner: prod }, SpscAudioConsumer { inner: cons })
    }
}

/// Producer half owned exclusively by the DSP/decode worker thread.
pub struct SpscAudioProducer {
    inner: HeapProd<f32>,
}

impl SpscAudioProducer {
    /// Pushes interleaved stereo samples without locking or allocating. Returns sample count pushed.
    pub fn push_interleaved(&mut self, samples: &[f32]) -> usize {
        self.inner.push_slice(samples)
    }

    /// Number of interleaved `f32` samples currently queued in the ring buffer.
    pub fn queued_samples(&self) -> usize {
        self.inner.occupied_len()
    }

    /// Current ring buffer fill duration in milliseconds (`48 kHz` stereo).
    pub fn queued_ms(&self) -> f64 {
        (self.inner.occupied_len() as f64) / 96.0
    }

    /// Remaining free interleaved sample capacity.
    pub fn vacant_samples(&self) -> usize {
        self.inner.vacant_len()
    }
}

/// Consumer half moved into the real-time OS audio playout callback (Oboe / CoreAudio).
///
/// Real-time guarantee: zero mutexes, zero heap allocations, zero panics, zero FFI/JNI calls.
pub struct SpscAudioConsumer {
    inner: HeapCons<f32>,
}

impl SpscAudioConsumer {
    /// Pops interleaved stereo samples into `out` without locking or allocating.
    /// Zero-fills any remaining tail in `out` if the ring underflows and returns samples popped.
    pub fn pop_interleaved(&mut self, out: &mut [f32]) -> usize {
        let read = self.inner.pop_slice(out);
        if read < out.len() {
            out[read..].fill(0.0);
        }
        read
    }

    /// Number of interleaved `f32` samples currently readable.
    pub fn available_samples(&self) -> usize {
        self.inner.occupied_len()
    }
}
