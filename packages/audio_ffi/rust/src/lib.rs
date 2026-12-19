mod frb_generated;

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use localsound_core::capture::health::CaptureTelemetrySnapshot;
use localsound_core::capture::{AudioCaptureBackend, CaptureTarget, UdpAudioSender};
use localsound_core::crypto::IdentityCert;
use localsound_core::discovery::PeerStore;
use localsound_core::ffi_hooks::{
    clear_headless_controls, localsound_pause_stream, localsound_set_background_state,
    localsound_set_foreground_eligible, localsound_stop_stream, register_headless_background_state,
    register_headless_controls, register_headless_foreground_eligible, register_headless_pause_flag,
    register_headless_stop_hook,
};
use localsound_core::http::client::{prepare_stream, register_with_peer, send_keepalive, send_stop};
use localsound_core::http::{
    AtomicForegroundGate, ControlPlaneServer, ControlPlaneState, SessionCoordinator, SessionState,
};
use localsound_core::model::{
    AudioPreset, DeviceType, DriftMode, KeepaliveRequest, PeerIp, PrepareStreamRequest, RegisterDto,
    StopStreamRequest,
};
use localsound_core::multicast::cidr_probe::{enumerate_ipv4_hosts, probe_targets_https};
use localsound_core::multicast::{DEFAULT_PORT, bind_multicast_sockets};
use localsound_core::playout::{
    AudioPlayoutBackend, BackgroundState, PlayoutSessionHandle, UdpAudioReceiver, UdpReceiverConfig,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfiDeviceType {
    Desktop,
    Mobile,
}

impl From<DeviceType> for FfiDeviceType {
    fn from(value: DeviceType) -> Self {
        match value {
            DeviceType::Mobile => FfiDeviceType::Mobile,
            DeviceType::Desktop | DeviceType::Web | DeviceType::Headless | DeviceType::Server => FfiDeviceType::Desktop,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfiAudioPreset {
    LowLatency10ms,
    Balanced20ms,
    HighStability,
}

impl From<FfiAudioPreset> for AudioPreset {
    fn from(value: FfiAudioPreset) -> Self {
        match value {
            FfiAudioPreset::LowLatency10ms => AudioPreset::LowLatency10ms,
            FfiAudioPreset::Balanced20ms => AudioPreset::Balanced20ms,
            FfiAudioPreset::HighStability => AudioPreset::HighStability,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfiDriftMode {
    PiResampling,
    BitPerfect1x,
}

impl From<FfiDriftMode> for DriftMode {
    fn from(value: FfiDriftMode) -> Self {
        match value {
            FfiDriftMode::PiResampling => DriftMode::PiResampling,
            FfiDriftMode::BitPerfect1x => DriftMode::BitPerfect1x,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfiCaptureTarget {
    /// `None` captures system-wide `DefaultOutput`; `Some(pid)` targets Win 10 19041+ per-process loopback.
    pub process_pid: Option<u32>,
    pub include_tree: bool,
}

impl From<FfiCaptureTarget> for CaptureTarget {
    fn from(value: FfiCaptureTarget) -> Self {
        match value.process_pid {
            None => CaptureTarget::DefaultOutput,
            Some(pid) => CaptureTarget::ProcessTree {
                pid,
                include_tree: value.include_tree,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfiAudioSettings {
    pub preset: FfiAudioPreset,
    pub drift_mode: FfiDriftMode,
    pub bitrate_kbps: u32,
    pub foreground_ceiling_ms: u16,
}

impl Default for FfiAudioSettings {
    fn default() -> Self {
        Self {
            preset: FfiAudioPreset::Balanced20ms,
            drift_mode: FfiDriftMode::PiResampling,
            bitrate_kbps: 160,
            foreground_ceiling_ms: 120,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfiStreamStatus {
    Idle,
    Connecting,
    Streaming,
    Paused,
    Stopped,
    Error,
}

/// Summary returned to Dart after initializing `localsound_core` inside the dedicated FRB worker.
#[derive(Debug, Clone)]
pub struct FfiInitResult {
    pub local_fingerprint: String,
    pub multicast_warning: Option<String>,
}

/// Immutable peer summary projected from `discovery/store.rs` across FRB.
#[derive(Debug, Clone)]
pub struct FfiPeerSummary {
    pub alias: String,
    pub fingerprint: String,
    pub ip: String,
    pub port: u16,
    pub is_favorite: bool,
    pub device_type: FfiDeviceType,
}

/// Unified sender/receiver telemetry projected across FRB for the HUD & UI.
#[derive(Debug, Clone)]
pub struct FfiTelemetrySnapshot {
    pub status: FfiStreamStatus,
    pub peer_alias: String,
    pub buffer_ms: f64,
    pub target_buffer_ms: f64,
    pub active_ceiling_ms: u16,
    pub jitter_ms: f64,
    pub loss_rate: f64,
    pub drift_ppm: f64,
    pub peak_left: f32,
    pub peak_right: f32,
    pub pc_muted: bool,
    pub arm64_bypass_suspected: bool,
    pub target_pid_exited: bool,
    pub device_error: Option<String>,
    pub active_device_name: String,
    pub pending_incoming_sender: Option<String>,
}

struct SenderSessionHandle {
    stop_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    drift_mode: Arc<RwLock<DriftMode>>,
    telemetry: Arc<RwLock<CaptureTelemetrySnapshot>>,
    join_handle: Option<std::thread::JoinHandle<()>>,
}

impl SenderSessionHandle {
    fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for SenderSessionHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

struct CoreRuntime {
    tokio_rt: tokio::runtime::Runtime,
    identity: IdentityCert,
    local_dto: RegisterDto,
    peer_store: PeerStore,
    coordinator: SessionCoordinator,
    foreground_gate: Arc<AtomicForegroundGate>,
    background_state: BackgroundState,
    settings: Arc<RwLock<FfiAudioSettings>>,
    capture_target: Arc<RwLock<CaptureTarget>>,
    active_receiver: Arc<Mutex<Option<PlayoutSessionHandle>>>,
    active_sender: Arc<Mutex<Option<SenderSessionHandle>>>,
    active_peer_alias: Arc<Mutex<String>>,
    last_error: Arc<Mutex<Option<String>>>,
    _server: ControlPlaneServer,
}

static CORE_RUNTIME: OnceLock<RwLock<Option<CoreRuntime>>> = OnceLock::new();

fn runtime_slot() -> &'static RwLock<Option<CoreRuntime>> {
    CORE_RUNTIME.get_or_init(|| RwLock::new(None))
}

fn create_playout_backend() -> Box<dyn AudioPlayoutBackend> {
    #[cfg(target_os = "android")]
    {
        Box::new(localsound_core::playout::android::OboePlayoutBackend::new())
    }
    #[cfg(target_os = "ios")]
    {
        Box::new(localsound_core::playout::ios::CoreAudioPlayoutBackend::new())
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        Box::new(localsound_core::playout::MockPlayoutBackend::new())
    }
}

fn create_capture_backend() -> Result<Box<dyn AudioCaptureBackend>, String> {
    #[cfg(target_os = "windows")]
    {
        Ok(Box::new(localsound_core::capture::windows::WasapiCaptureBackend::new()))
    }
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(localsound_core::capture::macos::MacOsCoreAudioBackend::new()))
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(localsound_core::capture::linux::LinuxPipeWireBackend::new()))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        Err("Desktop audio capture is only available on Windows, macOS, and Linux".to_string())
    }
}

/// Initializes `localsound_core` (identity cert, HTTPS control plane, graceful multicast bind,
/// and Option A playout hooks) inside the dedicated FRB worker isolate.
pub fn init_core_state(alias: String, port: u16, is_mobile_receiver: bool) -> Result<FfiInitResult, String> {
    let tokio_rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Failed to create Tokio runtime: {e}"))?;

    let identity = IdentityCert::generate_self_signed(&alias).map_err(|e| e.to_string())?;
    let local_fingerprint = identity.fingerprint.clone();
    let effective_port = if port == 0 { DEFAULT_PORT } else { port };

    let local_dto = RegisterDto {
        alias,
        version: "2.2".to_string(),
        device_model: None,
        device_type: if is_mobile_receiver {
            DeviceType::Mobile
        } else {
            DeviceType::Desktop
        },
        fingerprint: local_fingerprint.clone(),
        port: effective_port,
        protocol: "https".to_string(),
        download: false,
        announce: Some(true),
    };

    let peer_store = PeerStore::new();
    let foreground_gate = Arc::new(AtomicForegroundGate::new(true));
    let coordinator = SessionCoordinator::new(foreground_gate.clone());
    let background_state = BackgroundState::new(localsound_core::ffi_hooks::global_background_state());
    let settings = Arc::new(RwLock::new(FfiAudioSettings::default()));
    let capture_target = Arc::new(RwLock::new(CaptureTarget::DefaultOutput));
    let active_receiver: Arc<Mutex<Option<PlayoutSessionHandle>>> = Arc::new(Mutex::new(None));
    let active_sender: Arc<Mutex<Option<SenderSessionHandle>>> = Arc::new(Mutex::new(None));
    let active_peer_alias = Arc::new(Mutex::new(String::new()));
    let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    let mut state = ControlPlaneState::new(identity.clone(), local_dto.clone(), peer_store.clone(), coordinator.clone());
    let active_guard = Arc::clone(&state.active_guard);

    // Wire receiver binding when a verified PC invokes `/api/localsend/v2/audio/prepare-stream`.
    let rt_handle_for_prepare = tokio_rt.handle().clone();
    let coord_for_prepare = coordinator.clone();
    let bg_for_prepare = background_state.clone();
    let settings_for_prepare = Arc::clone(&settings);
    let rx_slot_for_prepare = Arc::clone(&active_receiver);
    let peer_store_for_prepare = peer_store.clone();
    let alias_for_prepare = Arc::clone(&active_peer_alias);
    let err_for_prepare = Arc::clone(&last_error);
    let gate_for_prepare = Arc::clone(&foreground_gate);

    state.on_stream_prepared = Some(Arc::new(move |_session_id, _session_token, req| {
        gate_for_prepare.clear_pending_incoming();
        if let Ok(mut e) = err_for_prepare.lock() {
            *e = None;
        }
        if let Ok(mut alias_slot) = alias_for_prepare.lock() {
            let resolved = peer_store_for_prepare
                .get(&req.sender_fingerprint)
                .map(|p| p.alias)
                .unwrap_or_else(|| "LocalSound PC".to_string());
            *alias_slot = resolved;
        }

        let current_cfg = settings_for_prepare.read().map(|g| g.clone()).unwrap_or_default();
        let rx_cfg = UdpReceiverConfig {
            preset: req.preset,
            drift_mode: current_cfg.drift_mode.into(),
            foreground_ceiling_ms: current_cfg.foreground_ceiling_ms,
            ..Default::default()
        };

        let (receiver, consumer) = UdpAudioReceiver::bind(
            SocketAddr::from(([0, 0, 0, 0], 0)),
            coord_for_prepare.clone(),
            bg_for_prepare.clone(),
            rx_cfg,
        )?;
        let port = receiver.local_port();
        register_headless_pause_flag(Some(receiver.paused_flag()));

        let rx_slot_for_stop = Arc::clone(&rx_slot_for_prepare);
        register_headless_stop_hook(Some(Arc::new(move || {
            if let Ok(mut slot) = rx_slot_for_stop.lock()
                && let Some(handle) = slot.take()
            {
                handle.stop();
            }
        })));

        let backend = create_playout_backend();
        let session = PlayoutSessionHandle::start(
            &rt_handle_for_prepare,
            receiver,
            consumer,
            backend,
            current_cfg.drift_mode.into(),
        )?;

        if let Ok(mut slot) = rx_slot_for_prepare.lock() {
            *slot = Some(session);
        }

        Ok(port)
    }));

    let rx_slot_for_stop = Arc::clone(&active_receiver);
    state.on_stream_stopped = Some(Arc::new(move || {
        if let Ok(mut slot) = rx_slot_for_stop.lock()
            && let Some(handle) = slot.take()
        {
            handle.stop();
        }
    }));

    register_headless_controls(coordinator.clone(), Some(Arc::clone(&active_guard)));
    register_headless_background_state(Some(background_state.flag()));
    register_headless_foreground_eligible(Some(foreground_gate.foreground_flag()));

    let bind_addr = SocketAddr::from(([0, 0, 0, 0], port));
    let server = tokio_rt
        .block_on(ControlPlaneServer::start(bind_addr, state))
        .map_err(|e| e.to_string())?;

    let multicast_outcome = tokio_rt.block_on(async { bind_multicast_sockets(effective_port) });
    let multicast_warning = if multicast_outcome.is_degraded() {
        Some(multicast_outcome.warnings.join("; "))
    } else {
        None
    };

    if let Ok(mut guard) = runtime_slot().write() {
        *guard = Some(CoreRuntime {
            tokio_rt,
            identity,
            local_dto,
            peer_store,
            coordinator,
            foreground_gate,
            background_state,
            settings,
            capture_target,
            active_receiver,
            active_sender,
            active_peer_alias,
            last_error,
            _server: server,
        });
    }

    Ok(FfiInitResult {
        local_fingerprint,
        multicast_warning,
    })
}

/// Returns verified peers from `localsound_core`'s canonical `discovery/store.rs`.
pub fn list_verified_peers() -> Vec<FfiPeerSummary> {
    let Ok(guard) = runtime_slot().read() else {
        return Vec::new();
    };
    let Some(rt) = guard.as_ref() else {
        return Vec::new();
    };
    rt.peer_store
        .list()
        .into_iter()
        .map(|peer| FfiPeerSummary {
            alias: peer.alias,
            fingerprint: peer.fingerprint,
            ip: peer.ip.ip().to_string(),
            port: peer.port,
            is_favorite: peer.is_favorite,
            device_type: peer.device_type.into(),
        })
        .collect()
}

/// Manually probes an IP/port via HTTPS `POST /api/localsend/v2/register` (no multicast required).
pub fn probe_manual_peer(ip: String, port: u16) -> Result<FfiPeerSummary, String> {
    let parsed_ip: IpAddr = ip.parse().map_err(|e| format!("Invalid IP address '{ip}': {e}"))?;
    let peer_ip = PeerIp::from_ip(parsed_ip, 0);
    let target_addr = peer_ip.to_socket_addr(port);

    let guard = runtime_slot()
        .read()
        .map_err(|_| "Core runtime lock poisoned".to_string())?;
    let rt = guard
        .as_ref()
        .ok_or_else(|| "Core runtime is not initialized".to_string())?;

    let verified = rt
        .tokio_rt
        .block_on(tokio::time::timeout(
            Duration::from_secs(3),
            register_with_peer(target_addr, peer_ip, &rt.identity, &rt.local_dto, None, &rt.peer_store),
        ))
        .map_err(|_| format!("Timed out probing {target_addr}"))?
        .map_err(|e| e.to_string())?;

    Ok(FfiPeerSummary {
        alias: verified.alias,
        fingerprint: verified.fingerprint,
        ip: verified.ip.ip().to_string(),
        port: verified.port,
        is_favorite: verified.is_favorite,
        device_type: verified.device_type.into(),
    })
}

/// Probes an IPv4 `/24` subnet via bounded concurrent HTTPS `/register` requests (iOS dev-signing fallback).
pub fn probe_cidr_subnet(cidr_or_ip: String, port: u16) -> Result<Vec<FfiPeerSummary>, String> {
    let (ip_str, prefix_len) = match cidr_or_ip.split_once('/') {
        Some((ip_part, prefix_part)) => {
            let p: u8 = prefix_part
                .parse()
                .map_err(|e| format!("Invalid CIDR prefix length '{prefix_part}': {e}"))?;
            (ip_part, p)
        }
        None => (cidr_or_ip.as_str(), 24),
    };
    let local_ip: Ipv4Addr = ip_str
        .parse()
        .map_err(|e| format!("Invalid IPv4 subnet base '{ip_str}': {e}"))?;

    let guard = runtime_slot()
        .read()
        .map_err(|_| "Core runtime lock poisoned".to_string())?;
    let rt = guard
        .as_ref()
        .ok_or_else(|| "Core runtime is not initialized".to_string())?;

    let targets: Vec<(PeerIp, u16, Option<String>)> = enumerate_ipv4_hosts(local_ip, prefix_len)
        .into_iter()
        .map(|addr| (PeerIp::V4 { addr }, port, None))
        .collect();

    let peers = rt.tokio_rt.block_on(probe_targets_https(
        targets,
        &rt.identity,
        &rt.local_dto,
        &rt.peer_store,
        Duration::from_millis(800),
        32,
    ));

    Ok(peers
        .into_iter()
        .map(|peer| FfiPeerSummary {
            alias: peer.alias,
            fingerprint: peer.fingerprint,
            ip: peer.ip.ip().to_string(),
            port: peer.port,
            is_favorite: peer.is_favorite,
            device_type: peer.device_type.into(),
        })
        .collect())
}

/// Marks or unmarks a peer as a saved favorite inside `localsound_core`'s `PeerStore`.
pub fn set_peer_favorite(fingerprint: String, favorite: bool) -> bool {
    let Ok(guard) = runtime_slot().read() else {
        return false;
    };
    let Some(rt) = guard.as_ref() else {
        return false;
    };
    rt.peer_store.set_favorite(&fingerprint, favorite)
}

/// Starts desktop PC audio capture + Opus RTP streaming to a verified mobile receiver.
pub fn start_sender_stream(
    peer_fingerprint: String,
    target: FfiCaptureTarget,
    settings: FfiAudioSettings,
) -> Result<(), String> {
    let guard = runtime_slot()
        .read()
        .map_err(|_| "Core runtime lock poisoned".to_string())?;
    let rt = guard
        .as_ref()
        .ok_or_else(|| "Core runtime is not initialized".to_string())?;

    let peer = rt
        .peer_store
        .get(&peer_fingerprint)
        .ok_or_else(|| format!("Peer '{peer_fingerprint}' is not verified in PeerStore"))?;

    // Stop any previously running sender first.
    if let Ok(mut slot) = rt.active_sender.lock()
        && let Some(mut old) = slot.take()
    {
        old.stop();
    }

    let preset: AudioPreset = settings.preset.into();
    let frame_duration_ms = preset.frame_duration_ms();
    let prep_req = PrepareStreamRequest {
        sender_fingerprint: rt.identity.fingerprint.clone(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_duration_ms,
        bitrate_kbps: settings.bitrate_kbps,
        preset,
    };

    let prep_resp = rt
        .tokio_rt
        .block_on(prepare_stream(&peer, &rt.identity, &prep_req))
        .map_err(|e| e.to_string())?;

    let capture_target: CaptureTarget = target.into();
    let mut backend = create_capture_backend()?;
    backend
        .start(frame_duration_ms, capture_target)
        .map_err(|e| e.to_string())?;

    let udp_socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    let dest_addr = peer.ip.to_socket_addr(prep_resp.receiver_udp_port);
    let mut sender = UdpAudioSender::new(
        udp_socket,
        dest_addr,
        prep_resp.session_token,
        frame_duration_ms,
        settings.bitrate_kbps * 1000,
        backend.as_ref(),
        capture_target,
    )
    .map_err(|e| e.to_string())?;

    if let Ok(mut s) = rt.settings.write() {
        *s = settings.clone();
    }
    if let Ok(mut t) = rt.capture_target.write() {
        *t = capture_target;
    }
    if let Ok(mut alias) = rt.active_peer_alias.lock() {
        *alias = peer.alias.clone();
    }
    if let Ok(mut err_slot) = rt.last_error.lock() {
        *err_slot = None;
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let paused_flag = Arc::new(AtomicBool::new(false));
    let drift_mode = Arc::new(RwLock::new(settings.drift_mode.into()));
    let telemetry = Arc::new(RwLock::new(CaptureTelemetrySnapshot::default()));

    let stop_for_hook = Arc::clone(&stop_flag);
    register_headless_pause_flag(Some(Arc::clone(&paused_flag)));
    register_headless_stop_hook(Some(Arc::new(move || {
        stop_for_hook.store(true, Ordering::Release);
    })));

    let stop_clone = Arc::clone(&stop_flag);
    let paused_clone = Arc::clone(&paused_flag);
    let telemetry_clone = Arc::clone(&telemetry);
    let target_for_thread = Arc::clone(&rt.capture_target);
    let mut active_target = capture_target;
    let last_error_clone = Arc::clone(&rt.last_error);
    let identity_clone = rt.identity.clone();
    let rt_handle = rt.tokio_rt.handle().clone();
    let session_id = prep_resp.session_id;
    let session_token = prep_resp.session_token;

    let join_handle = std::thread::Builder::new()
        .name("localsound_sender".to_string())
        .spawn(move || {
            let mut last_keepalive = Instant::now();
            while !stop_clone.load(Ordering::Acquire) {
                if let Ok(desired_target) = target_for_thread.read()
                    && *desired_target != active_target
                {
                    let next_target = *desired_target;
                    drop(desired_target);
                    backend.stop();
                    if let Err(err) = backend.start(frame_duration_ms, next_target) {
                        if let Ok(mut err_slot) = last_error_clone.lock() {
                            *err_slot = Some(err.to_string());
                        }
                        break;
                    }
                    active_target = next_target;
                }
                if !paused_clone.load(Ordering::Acquire) {
                    if let Err(err) = sender.step_backend(backend.as_mut()) {
                        if let Ok(mut err_slot) = last_error_clone.lock() {
                            *err_slot = Some(err.to_string());
                        }
                        break;
                    }
                    if let Ok(mut t) = telemetry_clone.write() {
                        *t = sender.telemetry_snapshot();
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(u64::from(frame_duration_ms)));
                }

                if last_keepalive.elapsed() >= Duration::from_secs(2) {
                    last_keepalive = Instant::now();
                    let keepalive_req = KeepaliveRequest {
                        session_id: session_id.clone(),
                        session_token,
                        telemetry: sender.keepalive_telemetry(),
                    };
                    if rt_handle
                        .block_on(send_keepalive(&peer, &identity_clone, &keepalive_req))
                        .is_err()
                    {
                        break;
                    }
                }
            }

            backend.stop();
            let stop_req = StopStreamRequest {
                session_id,
                session_token,
            };
            let _ = rt_handle.block_on(send_stop(&peer, &identity_clone, &stop_req));
        })
        .map_err(|e| format!("Failed to spawn sender thread: {e}"))?;

    if let Ok(mut slot) = rt.active_sender.lock() {
        *slot = Some(SenderSessionHandle {
            stop_flag,
            paused_flag,
            drift_mode,
            telemetry,
            join_handle: Some(join_handle),
        });
    }

    Ok(())
}

/// Option A mobile acceptance: marks this receiver foreground-eligible, clears any pending notification
/// marker, and stores the active playout settings for incoming PC streams.
pub fn accept_incoming_stream(settings: FfiAudioSettings) -> Result<(), String> {
    localsound_set_foreground_eligible(true);

    let guard = runtime_slot()
        .read()
        .map_err(|_| "Core runtime lock poisoned".to_string())?;
    let rt = guard
        .as_ref()
        .ok_or_else(|| "Core runtime is not initialized".to_string())?;

    rt.foreground_gate.set_foreground_ready(true);
    rt.foreground_gate.clear_pending_incoming();
    if let Ok(mut s) = rt.settings.write() {
        *s = settings;
    }
    Ok(())
}

pub fn pause_stream(paused: bool) -> bool {
    localsound_pause_stream(paused)
}

pub fn stop_stream() -> bool {
    let ok = localsound_stop_stream();
    if let Ok(guard) = runtime_slot().read()
        && let Some(rt) = guard.as_ref()
        && let Ok(mut sender_slot) = rt.active_sender.lock()
        && let Some(mut sender) = sender_slot.take()
    {
        sender.stop();
    }
    ok
}

pub fn set_capture_target(target: FfiCaptureTarget) -> Result<(), String> {
    let guard = runtime_slot()
        .read()
        .map_err(|_| "Core runtime lock poisoned".to_string())?;
    let rt = guard
        .as_ref()
        .ok_or_else(|| "Core runtime is not initialized".to_string())?;
    if let Ok(mut slot) = rt.capture_target.write() {
        *slot = target.into();
    }
    Ok(())
}

pub fn update_audio_settings(settings: FfiAudioSettings) -> Result<(), String> {
    let guard = runtime_slot()
        .read()
        .map_err(|_| "Core runtime lock poisoned".to_string())?;
    let rt = guard
        .as_ref()
        .ok_or_else(|| "Core runtime is not initialized".to_string())?;

    let drift: DriftMode = settings.drift_mode.into();
    if let Ok(mut slot) = rt.settings.write() {
        *slot = settings;
    }
    if let Ok(rx_slot) = rt.active_receiver.lock()
        && let Some(rx) = rx_slot.as_ref()
    {
        rx.set_drift_mode(drift);
    }
    if let Ok(sender_slot) = rt.active_sender.lock()
        && let Some(sender) = sender_slot.as_ref()
        && let Ok(mut dm) = sender.drift_mode.write()
    {
        *dm = drift;
    }
    Ok(())
}

pub fn set_receiver_background_state(background: bool) {
    localsound_set_background_state(background);
    if let Ok(guard) = runtime_slot().read()
        && let Some(rt) = guard.as_ref()
    {
        rt.background_state.set(background);
    }
}

pub fn set_receiver_foreground_eligible(eligible: bool) {
    localsound_set_foreground_eligible(eligible);
}

/// Collects unified sender/receiver status + telemetry snapshot for UI projection.
pub fn get_stream_telemetry() -> FfiTelemetrySnapshot {
    let Ok(guard) = runtime_slot().read() else {
        return empty_telemetry(FfiStreamStatus::Idle);
    };
    let Some(rt) = guard.as_ref() else {
        return empty_telemetry(FfiStreamStatus::Idle);
    };

    let peer_alias = rt.active_peer_alias.lock().map(|g| g.clone()).unwrap_or_default();
    let last_err = rt.last_error.lock().ok().and_then(|g| g.clone());
    let pending_incoming_sender = rt.foreground_gate.peek_pending_incoming();

    let mut snap = empty_telemetry(FfiStreamStatus::Idle);
    snap.peer_alias = peer_alias;
    snap.device_error = last_err;
    snap.pending_incoming_sender = pending_incoming_sender;

    match rt.coordinator.snapshot() {
        SessionState::Active(info) => {
            snap.status = if info.paused {
                FfiStreamStatus::Paused
            } else {
                FfiStreamStatus::Streaming
            };
            snap.pc_muted = info.last_telemetry.pc_muted;
            snap.arm64_bypass_suspected = info.last_telemetry.arm64_bypass_suspected;
            snap.target_pid_exited = info.last_telemetry.target_pid_exited;
            if let Some(err) = info.last_telemetry.device_error {
                snap.device_error = Some(err);
            }
        }
        SessionState::Pending { .. } => {
            snap.status = FfiStreamStatus::Connecting;
        }
        SessionState::Idle => {}
    }

    if let Ok(rx_slot) = rt.active_receiver.lock()
        && let Some(rx) = rx_slot.as_ref()
    {
        let stats = rx.stats_snapshot();
        snap.buffer_ms = stats.buffer_ms;
        snap.target_buffer_ms = stats.target_buffer_ms;
        snap.active_ceiling_ms = stats.active_ceiling_ms;
        snap.jitter_ms = stats.jitter_ms;
        snap.loss_rate = stats.loss_rate;
        snap.drift_ppm = stats.drift_ppm;
        snap.peak_left = stats.peak_left;
        snap.peak_right = stats.peak_right;
        if rx.paused_flag().load(Ordering::Acquire) {
            snap.status = FfiStreamStatus::Paused;
        }
    }

    if let Ok(tx_slot) = rt.active_sender.lock()
        && let Some(tx) = tx_slot.as_ref()
        && let Ok(t) = tx.telemetry.read()
    {
        snap.status = if tx.paused_flag.load(Ordering::Acquire) {
            FfiStreamStatus::Paused
        } else {
            FfiStreamStatus::Streaming
        };
        snap.peak_left = t.peak_left;
        snap.peak_right = t.peak_right;
        snap.pc_muted = t.pc_muted;
        snap.arm64_bypass_suspected = t.arm64_bypass_suspected;
        snap.target_pid_exited = t.target_pid_exited;
        if let Some(ref dev) = t.active_device_name {
            snap.active_device_name = dev.clone();
        }
        if let Some(ref err) = t.exclusive_mode_conflict {
            snap.device_error = Some(err.clone());
        }
    }

    if snap.device_error.is_some() && matches!(snap.status, FfiStreamStatus::Idle) {
        snap.status = FfiStreamStatus::Error;
    }

    snap
}

fn empty_telemetry(status: FfiStreamStatus) -> FfiTelemetrySnapshot {
    FfiTelemetrySnapshot {
        status,
        peer_alias: String::new(),
        buffer_ms: 0.0,
        target_buffer_ms: 0.0,
        active_ceiling_ms: 120,
        jitter_ms: 0.0,
        loss_rate: 0.0,
        drift_ppm: 0.0,
        peak_left: 0.0,
        peak_right: 0.0,
        pc_muted: false,
        arm64_bypass_suspected: false,
        target_pid_exited: false,
        device_error: None,
        active_device_name: String::new(),
        pending_incoming_sender: None,
    }
}

/// Deterministically shuts down the Rust control plane and clears headless hooks.
pub fn shutdown_core() {
    clear_headless_controls();
    if let Ok(mut guard) = runtime_slot().write()
        && let Some(rt) = guard.take()
    {
        if let Ok(mut rx_slot) = rt.active_receiver.lock()
            && let Some(rx) = rx_slot.take()
        {
            rx.stop();
        }
        if let Ok(mut tx_slot) = rt.active_sender.lock()
            && let Some(mut tx) = tx_slot.take()
        {
            tx.stop();
        }
        drop(rt);
    }
}

#[flutter_rust_bridge::frb(ignore)]
#[cfg(target_os = "android")]
mod android_jni_exports {
    use std::ffi::c_void;

    use super::{
        localsound_pause_stream, localsound_set_background_state, localsound_set_foreground_eligible,
        localsound_stop_stream,
    };

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_localsound_localsound_1app_NativeControlBridge_nativePauseStream(
        _env: *mut c_void,
        _class: *mut c_void,
        paused: u8,
    ) -> u8 {
        u8::from(localsound_pause_stream(paused != 0))
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_localsound_localsound_1app_NativeControlBridge_nativeStopStream(
        _env: *mut c_void,
        _class: *mut c_void,
    ) -> u8 {
        u8::from(localsound_stop_stream())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_localsound_localsound_1app_NativeControlBridge_nativeSetBackgroundState(
        _env: *mut c_void,
        _class: *mut c_void,
        background: u8,
    ) {
        localsound_set_background_state(background != 0);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_localsound_localsound_1app_NativeControlBridge_nativeSetForegroundEligible(
        _env: *mut c_void,
        _class: *mut c_void,
        eligible: u8,
    ) {
        localsound_set_foreground_eligible(eligible != 0);
    }
}
