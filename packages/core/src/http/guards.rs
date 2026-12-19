use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use uuid::Uuid;

use crate::discovery::PeerStore;
use crate::error::{LocalSoundError, Result};
use crate::model::{KeepaliveRequest, KeepaliveTelemetry};

/// Default inactivity watchdog timeout (`30 s`) matching Android Play Vitals compliance policy.
pub const DEFAULT_INACTIVITY_TIMEOUT_MS: u64 = 30_000;

/// Callback interface implementing Android Option A / iOS foreground eligibility gating.
pub trait MobileForegroundGate: Send + Sync {
    /// Returns `true` if the mobile receiver is foreground-eligible to start FGS/AVAudioSession
    /// immediately without violating Android 14–17 background FGS restrictions.
    fn is_foreground_ready(&self) -> bool;

    /// Invoked when a PC initiates `/prepare-stream` while Mobile is backgrounded so the native
    /// host can post a high-priority "Accept / Decline" notification.
    fn notify_incoming_request(&self, sender_fingerprint: &str);
}

/// Default gate for desktop/test environments where foreground FGS restrictions do not apply.
#[derive(Debug, Default)]
pub struct AlwaysForegroundGate;

impl MobileForegroundGate for AlwaysForegroundGate {
    fn is_foreground_ready(&self) -> bool {
        true
    }

    fn notify_incoming_request(&self, _sender_fingerprint: &str) {}
}

/// Option A runtime gate tracking live foreground eligibility (`Android 14–17 FGS` /
/// `iOS AVAudioSession`) and recording incoming PC `/prepare-stream` requests received while
/// backgrounded so the native layer can surface an Accept/Decline notification.
#[derive(Debug, Clone)]
pub struct AtomicForegroundGate {
    foreground_ready: Arc<AtomicBool>,
    pending_incoming_sender: Arc<Mutex<Option<String>>>,
}

impl AtomicForegroundGate {
    pub fn new(initial_foreground_ready: bool) -> Self {
        Self {
            foreground_ready: Arc::new(AtomicBool::new(initial_foreground_ready)),
            pending_incoming_sender: Arc::new(Mutex::new(None)),
        }
    }

    pub fn foreground_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.foreground_ready)
    }

    pub fn set_foreground_ready(&self, ready: bool) {
        self.foreground_ready.store(ready, Ordering::Release);
    }

    pub fn peek_pending_incoming(&self) -> Option<String> {
        self.pending_incoming_sender.lock().ok().and_then(|g| g.clone())
    }

    pub fn clear_pending_incoming(&self) {
        if let Ok(mut slot) = self.pending_incoming_sender.lock() {
            *slot = None;
        }
    }
}

impl MobileForegroundGate for AtomicForegroundGate {
    fn is_foreground_ready(&self) -> bool {
        self.foreground_ready.load(Ordering::Acquire)
    }

    fn notify_incoming_request(&self, sender_fingerprint: &str) {
        if let Ok(mut slot) = self.pending_incoming_sender.lock() {
            *slot = Some(sender_fingerprint.to_string());
        }
    }
}

/// Snapshot of an active audio stream session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSessionInfo {
    pub session_id: String,
    pub session_token: u32,
    pub sender_fingerprint: String,
    pub receiver_udp_port: u16,
    pub paused: bool,
    pub last_keepalive_epoch_ms: u64,
    pub last_telemetry: KeepaliveTelemetry,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SessionState {
    #[default]
    Idle,
    Pending {
        session_id: String,
        session_token: u32,
        sender_fingerprint: String,
    },
    Active(ActiveSessionInfo),
}

/// Coordinates single-session concurrency, Option A foreground gating, and headless C-ABI controls.
#[derive(Clone)]
pub struct SessionCoordinator {
    state: Arc<Mutex<SessionState>>,
    gate: Arc<dyn MobileForegroundGate>,
    token_seq: Arc<AtomicU32>,
    active_guard_token: Arc<AtomicU32>,
}

impl std::fmt::Debug for SessionCoordinator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionCoordinator")
            .field("state", &self.snapshot())
            .finish()
    }
}

impl Default for SessionCoordinator {
    fn default() -> Self {
        Self::new(Arc::new(AlwaysForegroundGate))
    }
}

impl SessionCoordinator {
    pub fn new(gate: Arc<dyn MobileForegroundGate>) -> Self {
        Self {
            state: Arc::new(Mutex::new(SessionState::Idle)),
            gate,
            token_seq: Arc::new(AtomicU32::new(1)),
            active_guard_token: Arc::new(AtomicU32::new(0)),
        }
    }

    pub fn snapshot(&self) -> SessionState {
        self.state.lock().map(|g| g.clone()).unwrap_or(SessionState::Idle)
    }

    /// Lock-free read of the active `session_token` for UDP RTP data-plane packet validation.
    pub fn active_session_token(&self) -> Option<u32> {
        let token = self.active_guard_token.load(Ordering::Acquire);
        (token != 0).then_some(token)
    }

    /// Acquires `PendingAudioSessionGuard`. Returns `Err(SessionConflict)` (`HTTP 409`) if another
    /// session is already pending or active, or `Err(ForegroundAcceptanceRequired)` under Option A.
    pub fn begin_pending(&self, sender_fingerprint: String) -> Result<PendingAudioSessionGuard> {
        if !self.gate.is_foreground_ready() {
            self.gate.notify_incoming_request(&sender_fingerprint);
            return Err(LocalSoundError::ForegroundAcceptanceRequired);
        }

        let mut guard = self
            .state
            .lock()
            .map_err(|_| LocalSoundError::InvalidState("session mutex poisoned".to_string()))?;

        if !matches!(*guard, SessionState::Idle) {
            return Err(LocalSoundError::SessionConflict);
        }

        let session_id = Uuid::new_v4().to_string();
        let mut token = self.token_seq.fetch_add(1, Ordering::Relaxed);
        if token == 0 {
            token = self.token_seq.fetch_add(1, Ordering::Relaxed);
        }

        *guard = SessionState::Pending {
            session_id: session_id.clone(),
            session_token: token,
            sender_fingerprint,
        };

        Ok(PendingAudioSessionGuard {
            coordinator: self.clone(),
            session_id,
            session_token: token,
            armed: true,
        })
    }

    /// Records a keepalive heartbeat and updates telemetry; validates `session_id` + `session_token`.
    pub fn record_keepalive(&self, req: &KeepaliveRequest) -> Result<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| LocalSoundError::InvalidState("session mutex poisoned".to_string()))?;

        match &mut *guard {
            SessionState::Active(info) if info.session_id == req.session_id && info.session_token == req.session_token => {
                info.last_keepalive_epoch_ms = PeerStore::now_epoch_ms();
                info.last_telemetry = req.telemetry.clone();
                Ok(())
            }
            _ => Err(LocalSoundError::InvalidSessionToken),
        }
    }

    /// Deterministically stops an active or pending session matching `(session_id, session_token)`.
    pub fn stop_session(&self, session_id: &str, session_token: u32) -> Result<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| LocalSoundError::InvalidState("session mutex poisoned".to_string()))?;

        let matches = match &*guard {
            SessionState::Pending {
                session_id: sid,
                session_token: tok,
                ..
            } => sid == session_id && *tok == session_token,
            SessionState::Active(info) => info.session_id == session_id && info.session_token == session_token,
            SessionState::Idle => false,
        };

        if !matches {
            return Err(LocalSoundError::InvalidSessionToken);
        }

        *guard = SessionState::Idle;
        self.active_guard_token.store(0, Ordering::Release);
        Ok(())
    }

    /// Toggles pause on the active session (invoked by headless Kotlin `MediaSession` C-ABI hook).
    pub fn pause_active(&self, paused: bool) -> bool {
        if let Ok(mut guard) = self.state.lock()
            && let SessionState::Active(info) = &mut *guard
        {
            info.paused = paused;
            return true;
        }
        false
    }

    /// Unconditionally stops any active or pending session (invoked by headless `MediaSession` C-ABI hook).
    pub fn stop_active(&self) -> bool {
        if let Ok(mut guard) = self.state.lock() {
            let was_busy = !matches!(*guard, SessionState::Idle);
            *guard = SessionState::Idle;
            self.active_guard_token.store(0, Ordering::Release);
            return was_busy;
        }
        false
    }

    /// Enforces the 30 s dead-peer / inactivity watchdog; returns `true` if a stale session was cleared.
    pub fn enforce_inactivity_watchdog(&self, now_epoch_ms: u64, timeout_ms: u64) -> bool {
        if let Ok(mut guard) = self.state.lock()
            && let SessionState::Active(info) = &*guard
            && now_epoch_ms.saturating_sub(info.last_keepalive_epoch_ms) > timeout_ms
        {
            *guard = SessionState::Idle;
            self.active_guard_token.store(0, Ordering::Release);
            return true;
        }
        false
    }
}

/// RAII guard for a pending audio handshake. Automatically resets to `Idle` if dropped before promotion.
pub struct PendingAudioSessionGuard {
    coordinator: SessionCoordinator,
    pub session_id: String,
    pub session_token: u32,
    armed: bool,
}

impl PendingAudioSessionGuard {
    /// Promotes this pending handshake into an active stream session and returns `ActiveStreamGuard`.
    pub fn promote_to_active(mut self, receiver_udp_port: u16) -> Result<ActiveStreamGuard> {
        let mut guard = self
            .coordinator
            .state
            .lock()
            .map_err(|_| LocalSoundError::InvalidState("session mutex poisoned".to_string()))?;

        let sender_fingerprint = match &*guard {
            SessionState::Pending {
                session_id,
                session_token,
                sender_fingerprint,
            } if *session_id == self.session_id && *session_token == self.session_token => sender_fingerprint.clone(),
            _ => return Err(LocalSoundError::InvalidSessionToken),
        };

        *guard = SessionState::Active(ActiveSessionInfo {
            session_id: self.session_id.clone(),
            session_token: self.session_token,
            sender_fingerprint,
            receiver_udp_port,
            paused: false,
            last_keepalive_epoch_ms: PeerStore::now_epoch_ms(),
            last_telemetry: KeepaliveTelemetry::default(),
        });
        self.coordinator
            .active_guard_token
            .store(self.session_token, Ordering::Release);
        self.armed = false;

        Ok(ActiveStreamGuard {
            coordinator: self.coordinator.clone(),
            session_id: self.session_id.clone(),
            session_token: self.session_token,
        })
    }
}

impl Drop for PendingAudioSessionGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        if let Ok(mut guard) = self.coordinator.state.lock()
            && let SessionState::Pending {
                session_id,
                session_token,
                ..
            } = &*guard
            && *session_id == self.session_id
            && *session_token == self.session_token
        {
            *guard = SessionState::Idle;
        }
    }
}

/// RAII guard for an active audio stream. Automatically clears `SessionState::Active` on drop.
pub struct ActiveStreamGuard {
    coordinator: SessionCoordinator,
    pub session_id: String,
    pub session_token: u32,
}

impl Drop for ActiveStreamGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.coordinator.state.lock()
            && let SessionState::Active(info) = &*guard
            && info.session_id == self.session_id
            && info.session_token == self.session_token
        {
            *guard = SessionState::Idle;
            self.coordinator.active_guard_token.store(0, Ordering::Release);
        }
    }
}
