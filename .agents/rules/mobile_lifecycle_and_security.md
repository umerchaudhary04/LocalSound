# Mobile OS Lifecycle & LAN Security Rules

* **Android 14–17 Foreground Service (Option A — User-Accepted / Foreground-Eligible):**
  * Never call `startForegroundService()` from a background LAN HTTP request handler.
  * When foregrounded, start `MediaPlaybackService` (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`, `startForeground()` within `<= 10 s`) immediately before returning `200 OK` on `/api/localsend/v2/audio/prepare-stream`.
  * When backgrounded, post a high-priority "Accept / Decline" notification so tapping Accept launches the FGS in a foreground-eligible state.
* **Headless Lock-Screen & Bluetooth Controls:**
  * Kotlin `MediaPlaybackService` (`MediaSession.Callback`) invokes direct C-ABI/JNI hooks (`localsound_pause_stream`, `localsound_stop_stream`) on `packages/core/` when the Flutter UI engine is detached.
* **Play Vitals & Wake/Wi-Fi Lock Discipline:**
  * Use hardcoded PII-free tag `"localsound:audio_stream"` for `PARTIAL_WAKE_LOCK`, with strict `try-finally` and `onDestroy()` cleanup.
  * Enforce a **30 s inactivity / dead-peer watchdog** (not a 2-hour cap on active playback). Long `> 2 h` sessions rely on active `mediaPlayback` FGS + active Oboe stream.
  * Acquire `MulticastLock` only during active discovery; use `WIFI_MODE_FULL_LOW_LATENCY` foreground/screen-on and step down off-screen.
  * Use a two-tier jitter ceiling: user preset (`60–150 ms`) foreground/screen-on, stepping up to an automatic `200 ms` safety ceiling when backgrounded/screen-off (disabled in strict Low Latency mode).
* **iOS Background & Entitlement Resilience:**
  * Require foreground user-initiated Connect/Ready to activate `AVAudioSession(playback)` and CoreAudio pull callbacks.
  * Missing `com.apple.developer.networking.multicast` entitlement must degrade gracefully with a non-fatal warning and never panic; manual IP, Favorites, and CIDR HTTPS `/register` probing must always function.
* **TLS Pinning & Single-Session Integrity:**
  * Drop plain HTTP requests; verify `SHA256(peer_cert_DER).to_upper_hex() == payload.fingerprint` on `/api/localsend/v2/register` (`HTTP 403` on mismatch).
  * Enforce single active audio session via RAII `PendingAudioSessionGuard` and `ActiveStreamGuard` (`HTTP 409 Conflict` on busy).
