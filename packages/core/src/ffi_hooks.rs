use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(any(feature = "http", feature = "audio-playout"))]
use std::sync::{Arc, RwLock};
#[cfg(feature = "http")]
use std::sync::Mutex;

#[cfg(feature = "http")]
use crate::http::guards::{ActiveStreamGuard, SessionCoordinator};

static GLOBAL_BACKGROUND_STATE: AtomicBool = AtomicBool::new(false);
static GLOBAL_FOREGROUND_ELIGIBLE: AtomicBool = AtomicBool::new(true);

#[cfg(any(feature = "http", feature = "audio-playout"))]
static HEADLESS_BACKGROUND_STATE: RwLock<Option<Arc<AtomicBool>>> = RwLock::new(None);
#[cfg(any(feature = "http", feature = "audio-playout"))]
static HEADLESS_FOREGROUND_ELIGIBLE: RwLock<Option<Arc<AtomicBool>>> = RwLock::new(None);
#[cfg(any(feature = "http", feature = "audio-playout"))]
static HEADLESS_PAUSE_FLAG: RwLock<Option<Arc<AtomicBool>>> = RwLock::new(None);

#[cfg(any(feature = "http", feature = "audio-playout"))]
type StopHook = Arc<dyn Fn() + Send + Sync>;

#[cfg(any(feature = "http", feature = "audio-playout"))]
static HEADLESS_STOP_HOOK: RwLock<Option<StopHook>> = RwLock::new(None);

#[cfg(feature = "http")]
static HEADLESS_COORDINATOR: RwLock<Option<SessionCoordinator>> = RwLock::new(None);
#[cfg(feature = "http")]
static HEADLESS_ACTIVE_GUARD: RwLock<Option<Arc<Mutex<Option<ActiveStreamGuard>>>>> = RwLock::new(None);

/// Registers the active `SessionCoordinator` (and optional server guard slot) so headless native
/// controls (e.g., Kotlin `MediaPlaybackService` / `MediaSession.Callback`) can pause or stop
/// streams when the Flutter UI engine is detached.
#[cfg(feature = "http")]
pub fn register_headless_controls(
    coordinator: SessionCoordinator,
    active_guard: Option<Arc<Mutex<Option<ActiveStreamGuard>>>>,
) {
    if let Ok(mut slot) = HEADLESS_COORDINATOR.write() {
        *slot = Some(coordinator);
    }
    if let Ok(mut slot) = HEADLESS_ACTIVE_GUARD.write() {
        *slot = active_guard;
    }
}

/// Registers an active receiver's background/screen-off atomic flag for two-tier jitter ceiling updates.
#[cfg(any(feature = "http", feature = "audio-playout"))]
pub fn register_headless_background_state(flag: Option<Arc<AtomicBool>>) {
    if let Some(ref inner) = flag {
        inner.store(GLOBAL_BACKGROUND_STATE.load(Ordering::Acquire), Ordering::Release);
    }
    if let Ok(mut slot) = HEADLESS_BACKGROUND_STATE.write() {
        *slot = flag;
    }
}

/// Registers an active Option A `MobileForegroundGate` eligibility flag.
#[cfg(any(feature = "http", feature = "audio-playout"))]
pub fn register_headless_foreground_eligible(flag: Option<Arc<AtomicBool>>) {
    if let Some(ref inner) = flag {
        inner.store(GLOBAL_FOREGROUND_ELIGIBLE.load(Ordering::Acquire), Ordering::Release);
    }
    if let Ok(mut slot) = HEADLESS_FOREGROUND_ELIGIBLE.write() {
        *slot = flag;
    }
}

/// Registers an active playout pause flag so `localsound_pause_stream` also pauses/resumes audio output.
#[cfg(any(feature = "http", feature = "audio-playout"))]
pub fn register_headless_pause_flag(flag: Option<Arc<AtomicBool>>) {
    if let Ok(mut slot) = HEADLESS_PAUSE_FLAG.write() {
        *slot = flag;
    }
}

/// Registers an active playout stop callback so `localsound_stop_stream` tears down active UDP/OS playout.
#[cfg(any(feature = "http", feature = "audio-playout"))]
pub fn register_headless_stop_hook(hook: Option<StopHook>) {
    if let Ok(mut slot) = HEADLESS_STOP_HOOK.write() {
        *slot = hook;
    }
}

/// Returns the latest global background/screen-off state reported by native lifecycle hooks.
pub fn global_background_state() -> bool {
    GLOBAL_BACKGROUND_STATE.load(Ordering::Acquire)
}

/// Returns the latest global foreground-eligibility state reported by native lifecycle hooks.
pub fn global_foreground_eligible() -> bool {
    GLOBAL_FOREGROUND_ELIGIBLE.load(Ordering::Acquire)
}

/// Clears all registered headless hooks (primarily for isolated test cleanup and core shutdown).
#[cfg(feature = "http")]
pub fn clear_headless_controls() {
    if let Ok(mut slot) = HEADLESS_COORDINATOR.write() {
        *slot = None;
    }
    if let Ok(mut slot) = HEADLESS_ACTIVE_GUARD.write() {
        *slot = None;
    }
    register_headless_background_state(None);
    register_headless_foreground_eligible(None);
    register_headless_pause_flag(None);
    register_headless_stop_hook(None);
}

/// C-ABI / JNI control hook invoked by Kotlin `MediaSession.Callback` to pause/resume active audio.
/// Never panics across FFI boundaries.
#[unsafe(no_mangle)]
pub extern "C" fn localsound_pause_stream(paused: bool) -> bool {
    tracing::debug!(paused, "Headless C-ABI pause stream invoked");
    #[cfg(any(feature = "http", feature = "audio-playout"))]
    let mut updated = false;
    #[cfg(not(any(feature = "http", feature = "audio-playout")))]
    let updated = false;
    #[cfg(any(feature = "http", feature = "audio-playout"))]
    {
        if let Ok(guard) = HEADLESS_PAUSE_FLAG.read()
            && let Some(flag) = guard.as_ref()
        {
            flag.store(paused, Ordering::Release);
            updated = true;
        }
    }
    #[cfg(feature = "http")]
    {
        if let Ok(guard) = HEADLESS_COORDINATOR.read()
            && let Some(coord) = guard.as_ref()
            && coord.pause_active(paused)
        {
            updated = true;
        }
    }
    let _ = paused;
    updated
}

/// C-ABI / JNI control hook invoked by Kotlin `MediaSession.Callback` to stop the active stream.
/// Never panics across FFI boundaries.
#[unsafe(no_mangle)]
pub extern "C" fn localsound_stop_stream() -> bool {
    tracing::debug!("Headless C-ABI stop stream invoked");
    #[cfg(any(feature = "http", feature = "audio-playout"))]
    let mut stopped = false;
    #[cfg(not(any(feature = "http", feature = "audio-playout")))]
    let stopped = false;
    #[cfg(feature = "http")]
    {
        if let Ok(guard) = HEADLESS_COORDINATOR.read()
            && let Some(coord) = guard.as_ref()
            && coord.stop_active()
        {
            stopped = true;
        }
        if let Ok(guard_slot) = HEADLESS_ACTIVE_GUARD.read()
            && let Some(active_guard) = guard_slot.as_ref()
            && let Ok(mut slot) = active_guard.lock()
            && slot.take().is_some()
        {
            stopped = true;
        }
    }
    #[cfg(any(feature = "http", feature = "audio-playout"))]
    {
        if let Ok(guard) = HEADLESS_STOP_HOOK.read()
            && let Some(hook) = guard.as_ref()
        {
            hook();
            stopped = true;
        }
    }
    stopped
}

/// C-ABI / JNI hook invoked on mobile screen-on/screen-off or background transitions
/// (enforces locked decision #6 two-tier jitter ceiling). Never panics across FFI boundaries.
#[unsafe(no_mangle)]
pub extern "C" fn localsound_set_background_state(background: bool) {
    GLOBAL_BACKGROUND_STATE.store(background, Ordering::Release);
    #[cfg(any(feature = "http", feature = "audio-playout"))]
    {
        if let Ok(guard) = HEADLESS_BACKGROUND_STATE.read()
            && let Some(flag) = guard.as_ref()
        {
            flag.store(background, Ordering::Release);
        }
    }
}

/// C-ABI / JNI hook updating Option A foreground eligibility (Android 14–17 FGS & iOS AVAudioSession).
/// Never panics across FFI boundaries.
#[unsafe(no_mangle)]
pub extern "C" fn localsound_set_foreground_eligible(eligible: bool) {
    GLOBAL_FOREGROUND_ELIGIBLE.store(eligible, Ordering::Release);
    #[cfg(any(feature = "http", feature = "audio-playout"))]
    {
        if let Ok(guard) = HEADLESS_FOREGROUND_ELIGIBLE.read()
            && let Some(flag) = guard.as_ref()
        {
            flag.store(eligible, Ordering::Release);
        }
    }
}
