use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use wasapi::{
    AudioCaptureClient, AudioClient, AudioMeterInformation, Device, DeviceEnumerator, DeviceEventCallbacks,
    DeviceEventRegistration, Direction, Handle as WasapiHandle, Role, SampleType, ShareMode, StreamMode, WasapiError,
    WaveFormat,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, RPC_E_CHANGED_MODE, STILL_ACTIVE};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_E_DEVICE_IN_USE, AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::SystemInformation::{GetNativeSystemInfo, PROCESSOR_ARCHITECTURE_ARM64, SYSTEM_INFO};
use windows::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

use crate::audio_codec::{CHANNELS, SAMPLE_RATE_HZ};
use crate::capture::{AudioCaptureBackend, CaptureEvent, CaptureTarget, CapturedBatchStatus};
use crate::error::{LocalSoundError, Result};

const HNS_PER_SECOND: u128 = 10_000_000;

/// Windows WASAPI shared loopback & Win 10 19041+ per-process capture backend.
pub struct WasapiCaptureBackend {
    frame_duration_ms: u16,
    target: CaptureTarget,
    qpc_freq_hz: u64,
    is_aarch64: bool,
    enumerator: Option<DeviceEnumerator>,
    _device_reg: Option<DeviceEventRegistration>,
    reroute_requested: Arc<AtomicBool>,
    audio_client: Option<AudioClient>,
    capture_client: Option<AudioCaptureClient>,
    event_handle: Option<WasapiHandle>,
    meter: Option<AudioMeterInformation>,
    endpoint_volume: Option<IAudioEndpointVolume>,
    process_handle: Option<HANDLE>,
    byte_deque: VecDeque<u8>,
    last_poll_qpc_100ns: u64,
    events: Vec<CaptureEvent>,
}

// `HANDLE` and COM interfaces initialized under MTA are owned solely by the capture thread.
unsafe impl Send for WasapiCaptureBackend {}

impl Default for WasapiCaptureBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl WasapiCaptureBackend {
    pub fn new() -> Self {
        let qpc_freq_hz = query_qpc_frequency();
        Self {
            frame_duration_ms: 20,
            target: CaptureTarget::DefaultOutput,
            qpc_freq_hz,
            is_aarch64: detect_aarch64_host(),
            enumerator: None,
            _device_reg: None,
            reroute_requested: Arc::new(AtomicBool::new(false)),
            audio_client: None,
            capture_client: None,
            event_handle: None,
            meter: None,
            endpoint_volume: None,
            process_handle: None,
            byte_deque: VecDeque::with_capacity(65_536),
            last_poll_qpc_100ns: query_qpc_100ns(qpc_freq_hz),
            events: Vec::new(),
        }
    }

    fn init_com() -> Result<()> {
        let hr = wasapi::initialize_mta();
        if hr.is_ok() || hr == RPC_E_CHANGED_MODE {
            Ok(())
        } else {
            Err(LocalSoundError::Capture(format!("COM initialization failed: {hr:?}")))
        }
    }

    fn close_process_handle(&mut self) {
        if let Some(handle) = self.process_handle.take() {
            unsafe {
                let _ = CloseHandle(handle);
            }
        }
    }

    fn open_active_stream(&mut self) -> Result<()> {
        self.audio_client = None;
        self.capture_client = None;
        self.event_handle = None;
        self.meter = None;
        self.endpoint_volume = None;
        self.byte_deque.clear();

        let enumerator = match &self.enumerator {
            Some(e) => e,
            None => {
                let created = DeviceEnumerator::new().map_err(map_wasapi_err)?;
                self.enumerator = Some(created);
                self.enumerator.as_ref().expect("enumerator set")
            }
        };

        let mut device_name = String::from("Default Render Endpoint");
        let mut audio_client = match self.target {
            CaptureTarget::DefaultOutput => {
                let device: Device = enumerator.get_default_device(Direction::Render).map_err(map_wasapi_err)?;
                if let Ok(name) = device.get_friendlyname() {
                    device_name = name;
                }
                self.meter = device.get_audiometerinformation().ok();
                self.endpoint_volume = unsafe {
                    device
                        .as_immdevice()
                        .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                        .ok()
                };
                device.get_iaudioclient().map_err(map_wasapi_err)?
            }
            CaptureTarget::ProcessTree { pid, include_tree } => {
                device_name = format!("ProcessTree(pid={pid})");
                if let Ok(default_dev) = enumerator.get_default_device(Direction::Render) {
                    self.meter = default_dev.get_audiometerinformation().ok();
                }
                self.close_process_handle();
                self.process_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok() };
                AudioClient::new_application_loopback_client(pid, include_tree).map_err(map_wasapi_err)?
            }
        };

        let wavefmt = WaveFormat::new(32, 32, SampleType::Float, SAMPLE_RATE_HZ as usize, CHANNELS, None);
        let buffer_duration_hns = i64::from(self.frame_duration_ms) * 10_000;
        let stream_mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns,
        };

        audio_client
            .initialize_client(&wavefmt, Direction::Capture, stream_mode, None)
            .map_err(map_wasapi_err)?;

        let event_handle = audio_client.set_get_eventhandle().map_err(map_wasapi_err)?;
        let capture_client = audio_client.get_audiocaptureclient().map_err(map_wasapi_err)?;
        audio_client.start_stream().map_err(map_wasapi_err)?;

        self.audio_client = Some(audio_client);
        self.capture_client = Some(capture_client);
        self.event_handle = Some(event_handle);
        self.last_poll_qpc_100ns = self.current_qpc();

        if matches!(self.target, CaptureTarget::DefaultOutput) {
            self.events.push(CaptureEvent::DefaultDeviceRerouted { device_name });
        }

        Ok(())
    }

    fn drain_available_packets(&mut self, pcm_out: &mut Vec<f32>) -> Result<Option<(u64, bool)>> {
        let Some(capture_client) = self.capture_client.as_ref() else {
            return Err(LocalSoundError::Capture("WASAPI capture client not initialized".to_string()));
        };

        let mut first_qpc: Option<u64> = None;
        let mut any_discontinuity = false;

        loop {
            let next_frames = match capture_client.get_next_packet_size() {
                Ok(Some(n)) => n,
                Ok(None) => 0,
                Err(err) => return Err(map_wasapi_err(err)),
            };
            if next_frames == 0 {
                break;
            }

            self.byte_deque.clear();
            let info = capture_client
                .read_from_device_to_deque(&mut self.byte_deque)
                .map_err(map_wasapi_err)?;

            if first_qpc.is_none() {
                first_qpc = Some(info.timestamp);
            }
            if info.flags.data_discontinuity {
                any_discontinuity = true;
            }

            if info.flags.silent {
                let sample_count = self.byte_deque.len() / 4;
                pcm_out.resize(pcm_out.len() + sample_count, 0.0);
            } else {
                let slice = self.byte_deque.make_contiguous();
                for chunk in slice.as_chunks::<4>().0 {
                    pcm_out.push(f32::from_le_bytes(*chunk));
                }
            }
        }

        Ok(first_qpc.map(|qpc| (qpc, any_discontinuity)))
    }
}

impl AudioCaptureBackend for WasapiCaptureBackend {
    fn start(&mut self, frame_duration_ms: u16, target: CaptureTarget) -> Result<()> {
        Self::init_com()?;
        self.frame_duration_ms = frame_duration_ms;
        self.target = target;
        self.reroute_requested.store(false, Ordering::Release);

        let enumerator = DeviceEnumerator::new().map_err(map_wasapi_err)?;
        let reroute_flag = Arc::clone(&self.reroute_requested);
        let mut callbacks = DeviceEventCallbacks::new();
        callbacks.set_default_device_callback(move |direction, role, _id| {
            if direction == Direction::Render && role == Role::Console {
                reroute_flag.store(true, Ordering::Release);
            }
        });
        let reg = enumerator.register_notification_callback(callbacks).ok();
        self.enumerator = Some(enumerator);
        self._device_reg = reg;

        self.open_active_stream()
    }

    fn stop(&mut self) {
        if let Some(client) = &self.audio_client {
            let _ = client.stop_stream();
        }
        self.audio_client = None;
        self.capture_client = None;
        self.event_handle = None;
        self.meter = None;
        self.endpoint_volume = None;
        self._device_reg = None;
        self.close_process_handle();
    }

    fn is_aarch64_host(&self) -> bool {
        self.is_aarch64
    }

    fn qpc_frequency_hz(&self) -> u64 {
        // Normalize all timestamps (both QueryPerformanceCounter and WASAPI BufferInfo::timestamp)
        // to the 10 MHz (100-nanosecond) clock domain.
        HNS_PER_SECOND as u64
    }

    fn current_qpc(&self) -> u64 {
        query_qpc_100ns(self.qpc_freq_hz)
    }

    fn poll_batch(&mut self, pcm_out: &mut Vec<f32>) -> Result<CapturedBatchStatus> {
        if matches!(self.target, CaptureTarget::DefaultOutput)
            && self.reroute_requested.swap(false, Ordering::AcqRel)
            && let Err(err) = self.open_active_stream()
        {
            self.events.push(CaptureEvent::ExclusiveModeConflict {
                hresult: -1,
                message: format!("Default device re-route retry pending: {err}"),
            });
        }

        let read_attempt = self.drain_available_packets(pcm_out);
        match read_attempt {
            Ok(Some((qpc_position, data_discontinuity))) => {
                self.last_poll_qpc_100ns = self.current_qpc();
                return Ok(CapturedBatchStatus::Audio {
                    qpc_position,
                    data_discontinuity,
                });
            }
            Ok(None) => {}
            Err(LocalSoundError::Capture(msg)) if msg.contains("INVALIDATED") => {
                if matches!(self.target, CaptureTarget::DefaultOutput) {
                    let _ = self.open_active_stream();
                }
            }
            Err(err) => return Err(err),
        }

        if let Some(ev) = &self.event_handle {
            let _ = ev.wait_for_event(u32::from(self.frame_duration_ms));
        }

        if let Ok(Some((qpc_position, data_discontinuity))) = self.drain_available_packets(pcm_out) {
            self.last_poll_qpc_100ns = self.current_qpc();
            return Ok(CapturedBatchStatus::Audio {
                qpc_position,
                data_discontinuity,
            });
        }

        let now_qpc = self.current_qpc();
        let elapsed_ms = now_qpc.saturating_sub(self.last_poll_qpc_100ns) / 10_000;
        self.last_poll_qpc_100ns = now_qpc;

        let meter_peak = self.meter.as_ref().and_then(|m| m.get_peak_value().ok());
        Ok(CapturedBatchStatus::Empty {
            current_qpc: now_qpc,
            elapsed_ms,
            meter_peak,
        })
    }

    fn is_hardware_muted(&mut self) -> Option<bool> {
        let vol = self.endpoint_volume.as_ref()?;
        unsafe { vol.GetMute().ok().map(|b| b.as_bool()) }
    }

    fn is_target_process_exited(&mut self) -> bool {
        let Some(handle) = self.process_handle else {
            return false;
        };
        let mut exit_code: u32 = 0;
        let ok = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
        ok.is_ok() && exit_code != STILL_ACTIVE.0 as u32
    }

    fn take_events(&mut self) -> Vec<CaptureEvent> {
        std::mem::take(&mut self.events)
    }
}

impl Drop for WasapiCaptureBackend {
    fn drop(&mut self) {
        self.stop();
    }
}

fn query_qpc_frequency() -> u64 {
    let mut freq = 0i64;
    unsafe {
        let _ = QueryPerformanceFrequency(&mut freq);
    }
    u64::try_from(freq).unwrap_or(10_000_000).max(1)
}

fn query_qpc_100ns(freq_hz: u64) -> u64 {
    let mut counter = 0i64;
    unsafe {
        let _ = QueryPerformanceCounter(&mut counter);
    }
    let ticks = u64::try_from(counter).unwrap_or(0);
    ((u128::from(ticks) * HNS_PER_SECOND) / u128::from(freq_hz.max(1))) as u64
}

fn detect_aarch64_host() -> bool {
    if cfg!(target_arch = "aarch64") {
        return true;
    }
    let mut sys_info = SYSTEM_INFO::default();
    unsafe { GetNativeSystemInfo(&mut sys_info) };
    unsafe { sys_info.Anonymous.Anonymous.wProcessorArchitecture == PROCESSOR_ARCHITECTURE_ARM64 }
}

fn map_wasapi_err(err: WasapiError) -> LocalSoundError {
    if let WasapiError::Windows(win_err) = &err {
        let code = win_err.code();
        if code == AUDCLNT_E_DEVICE_IN_USE || code == AUDCLNT_E_EXCLUSIVE_MODE_NOT_ALLOWED {
            return LocalSoundError::ExclusiveModeConflict(format!("{win_err}"));
        }
        if code == AUDCLNT_E_DEVICE_INVALIDATED {
            return LocalSoundError::Capture(format!("AUDCLNT_E_DEVICE_INVALIDATED: {win_err}"));
        }
    }
    LocalSoundError::Capture(err.to_string())
}

/// Helper verifying `ShareMode::Shared` is available without unused-import lints.
#[allow(dead_code)]
const fn _assert_shared_mode() -> ShareMode {
    ShareMode::Shared
}
