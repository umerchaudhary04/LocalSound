use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use cidre::at::{self, au};
use cidre::os;

use crate::error::{LocalSoundError, Result};
use crate::jitter::SpscAudioConsumer;
use crate::playout::AudioPlayoutBackend;

struct CoreAudioRenderContext {
    consumer: SpscAudioConsumer,
    paused: Arc<AtomicBool>,
    underruns: Arc<AtomicU64>,
}

struct CoreAudioUnitBox {
    unit: au::Output<cidre::at::audio::component::InitializedState>,
    _ctx: Box<CoreAudioRenderContext>,
}

// SAFETY: Once initialized and started, CoreAudio invokes `render_cb` on its real-time IO thread
// while `stop()`/`drop()` stops the unit sequentially from the supervisor thread before freeing `_ctx`.
unsafe impl Send for CoreAudioUnitBox {}

/// iOS CoreAudio RemoteIO output backend using `cidre::at::au::Output`.
///
/// Activated only after foreground user-initiated `AVAudioSession(playback)` activation (locked decision #7).
#[derive(Default)]
pub struct CoreAudioPlayoutBackend {
    active: Option<CoreAudioUnitBox>,
}

impl CoreAudioPlayoutBackend {
    pub fn new() -> Self {
        Self { active: None }
    }
}

extern "C-unwind" fn render_cb(
    in_ref_con: *mut c_void,
    _io_action_flags: &mut au::RenderActionFlags,
    _in_timestamp: &at::AudioTimeStamp,
    _in_bus_num: u32,
    in_number_frames: u32,
    io_data: *mut at::AudioBufList<1>,
) -> os::Status {
    // Real-time guarantee: zero mutexes, zero allocations, zero Swift timers, zero panics.
    if in_ref_con.is_null() || io_data.is_null() {
        return os::Status::NO_ERR;
    }

    // SAFETY: `in_ref_con` points to the heap-boxed `CoreAudioRenderContext` kept alive until
    // `AudioOutputUnitStop` + drop completes, and `io_data` contains 1 interleaved stereo f32 buffer.
    let ctx = unsafe { &mut *(in_ref_con as *mut CoreAudioRenderContext) };
    let buf_list = unsafe { &mut *io_data };
    let first_buf = &mut buf_list.buffers[0];
    if first_buf.data.is_null() {
        return os::Status::NO_ERR;
    }

    let sample_count = (in_number_frames as usize) * 2;
    let out_slice = unsafe { std::slice::from_raw_parts_mut(first_buf.data as *mut f32, sample_count) };
    first_buf.data_byte_size = (sample_count * std::mem::size_of::<f32>()) as u32;

    if ctx.paused.load(Ordering::Relaxed) {
        out_slice.fill(0.0);
        return os::Status::NO_ERR;
    }

    let read = ctx.consumer.pop_interleaved(out_slice);
    if read < out_slice.len() {
        ctx.underruns.fetch_add(1, Ordering::Relaxed);
    }

    os::Status::NO_ERR
}

impl AudioPlayoutBackend for CoreAudioPlayoutBackend {
    fn start(&mut self, consumer: SpscAudioConsumer, paused: Arc<AtomicBool>, underruns: Arc<AtomicU64>) -> Result<()> {
        self.stop();

        let mut output = au::Output::new_apple()
            .map_err(|e| LocalSoundError::Playout(format!("Failed to open iOS RemoteIO output unit: {e:?}")))?;

        let asbd = cidre::at::audio::StreamBasicDesc {
            sample_rate: 48_000.0,
            format: cidre::at::audio::Format::LINEAR_PCM,
            format_flags: cidre::at::audio::FormatFlags::IS_FLOAT | cidre::at::audio::FormatFlags::IS_PACKED,
            bytes_per_packet: 8,
            frames_per_packet: 1,
            bytes_per_frame: 8,
            channels_per_frame: 2,
            bits_per_channel: 32,
            reserved: 0,
        };
        output
            .set_output_stream_format(&asbd)
            .map_err(|e| LocalSoundError::Playout(format!("Failed to set iOS CoreAudio format: {e:?}")))?;

        let mut ctx = Box::new(CoreAudioRenderContext {
            consumer,
            paused,
            underruns,
        });
        let ctx_ptr: *const c_void = (&mut *ctx as *mut CoreAudioRenderContext).cast();

        output
            .set_render_cb(au::Scope::INPUT, 0, render_cb, ctx_ptr)
            .map_err(|e| LocalSoundError::Playout(format!("Failed to attach iOS CoreAudio render callback: {e:?}")))?;

        let mut initialized = output
            .allocate_resources()
            .map_err(|e| LocalSoundError::Playout(format!("Failed to initialize iOS RemoteIO unit: {e:?}")))?;

        initialized
            .start()
            .map_err(|e| LocalSoundError::Playout(format!("Failed to start iOS RemoteIO unit: {e:?}")))?;

        self.active = Some(CoreAudioUnitBox {
            unit: initialized,
            _ctx: ctx,
        });
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(mut active) = self.active.take() {
            let _ = active.unit.stop();
        }
    }
}

impl Drop for CoreAudioPlayoutBackend {
    fn drop(&mut self) {
        self.stop();
    }
}
