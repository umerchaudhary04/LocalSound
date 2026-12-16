#[cfg(feature = "http")]
use std::sync::{Arc, Mutex, RwLock};

#[cfg(feature = "http")]
use crate::http::guards::{ActiveStreamGuard, SessionCoordinator};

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

/// Clears the registered headless coordinator (primarily for isolated test cleanup).
#[cfg(feature = "http")]
pub fn clear_headless_controls() {
    if let Ok(mut slot) = HEADLESS_COORDINATOR.write() {
        *slot = None;
    }
    if let Ok(mut slot) = HEADLESS_ACTIVE_GUARD.write() {
        *slot = None;
    }
}

/// C-ABI / JNI control hook invoked by Kotlin `MediaSession.Callback` to pause/resume active audio.
/// Never panics across FFI boundaries.
#[unsafe(no_mangle)]
pub extern "C" fn localsound_pause_stream(paused: bool) -> bool {
    #[cfg(feature = "http")]
    {
        if let Ok(guard) = HEADLESS_COORDINATOR.read()
            && let Some(coord) = guard.as_ref()
        {
            return coord.pause_active(paused);
        }
    }
    let _ = paused;
    false
}

/// C-ABI / JNI control hook invoked by Kotlin `MediaSession.Callback` to stop the active stream.
/// Never panics across FFI boundaries.
#[unsafe(no_mangle)]
pub extern "C" fn localsound_stop_stream() -> bool {
    #[cfg(feature = "http")]
    {
        let mut stopped = false;
        if let Ok(guard) = HEADLESS_COORDINATOR.read()
            && let Some(coord) = guard.as_ref()
        {
            stopped = coord.stop_active();
        }
        if let Ok(guard_slot) = HEADLESS_ACTIVE_GUARD.read()
            && let Some(active_guard) = guard_slot.as_ref()
            && let Ok(mut slot) = active_guard.lock()
            && slot.take().is_some()
        {
            stopped = true;
        }
        return stopped;
    }
    #[cfg(not(feature = "http"))]
    {
        false
    }
}
