# LocalSound — Unified Technical Specification (`SPEC_UNIFIED`)

## 1. Overview & Roles

**LocalSound** is an open-source, offline-first Wi-Fi LAN audio streaming application built on a single **Flutter + Rust monorepo**:
* **PC Sender (Windows 10/11 x64 primary, macOS 13+, Linux):** Captures default output or Windows 10 19041+ per-process audio, encodes 48 kHz stereo Opus frames, runs the TLS/HTTPS control plane, and streams RTP-framed UDP packets.
* **Mobile Receiver (Android 10–17 / API 29–37, iOS 14+):** Discovers PCs via LocalSend v2.2 multicast or HTTPS probing, pins TLS certificates, decodes Opus with adaptive jitter & PI-loop clock-drift resampling (or 1.0x Bit-Perfect bypass), and plays audio via Oboe (Android) or CoreAudio (iOS).

## 2. Monorepo Architecture

```text
app/ (Flutter + Refena + Slang i18n)
  └──► packages/audio_isolates/ (Pure Dart worker + task helpers)
         ├──► packages/typed_isolates/ (Pure Dart typed isolate wrapper)
         └──► packages/audio_ffi/ (FRB v2 bindings + cargokit rust_builder/)
                └──► packages/core/ (Pure Rust crate: localsound_core)
```

* **Root `/Cargo.toml`:** `resolver = "2"`, `members = ["packages/core", "packages/audio_ffi/rust"]`, `rust-version = "1.88"`.
* **Root `/pubspec.yaml`:** Dart Pub workspace uniting `app`, `packages/typed_isolates`, `packages/audio_isolates`, `packages/audio_ffi`, and `packages/audio_ffi/rust_builder`.
* **Rust Core Feature Gates (`localsound_core`):** `crypto`, `multicast`, `http`, `audio-capture`, `audio-playout`, and `full` (enabling all features).

## 3. Discovery & Authenticated Control Plane (Phase 1)

* **Multi-Interface UDP Multicast (`224.0.0.167:53317` IPv4, `ff12::fd3a:e420:53317` IPv6):**
  * Binds one IPv4 socket per active interface (`IP_MULTICAST_IF`, `SO_REUSEADDR`/`SO_REUSEPORT`) and one `IPV6_V6ONLY` socket per IPv6 interface index.
  * Preserves IPv6 `scope_id` inside `PeerIp::V6` so link-local (`fe80::`) HTTPS requests resolve deterministically.
  * Loopback remains enabled; self-announcements are filtered by local `fingerprint`; LocalSend v1 packets are ignored.
  * **Graceful Multicast Fallback:** If multicast bind/join fails (e.g., iOS without `com.apple.developer.networking.multicast`), `localsound_core` emits a non-fatal warning and relies on manual IP, saved Favorites, and CIDR `/24` HTTPS `/register` probing.
* **TLS Pinning & Single-Session Guards:**
  * Plain HTTP requests are dropped at the TLS layer.
  * `POST /api/localsend/v2/register`: Verifies `SHA256(peer_cert_DER).to_upper_hex() == payload.fingerprint`. Mismatches return `HTTP 403`; verified peers are promoted/deduplicated in `discovery/store.rs`.
  * `POST /api/localsend/v2/audio/prepare-stream`: Negotiates `session_id`, 48 kHz stereo parameters, `10 ms` / `20 ms` frame duration, bitrate (`128`/`192 kb/s`), receiver ephemeral UDP port, and `session_token`. Guarded by RAII `PendingAudioSessionGuard` and `ActiveStreamGuard` (`HTTP 409 Conflict` if active).
  * `POST /api/localsend/v2/audio/keepalive`: `3 s` HTTPS heartbeat validating `session_token`, resetting the `30 s` dead-peer watchdog, and carrying PC telemetry (`pc_muted`, `arm64_bypass_suspected`, `target_pid_exited`, `device_error`).
  * `POST /api/localsend/v2/audio/stop`: Validates `session_token` and releases `ActiveStreamGuard`.
* **Headless C-ABI Control Hooks:** `localsound_pause_stream()` and `localsound_stop_stream()` allow Kotlin `MediaPlaybackService` (`MediaSession.Callback`) to pause/stop streams when the Flutter engine is detached.

## 4. Real-Time Audio Pipeline & Platform Contracts (Phases 2–4)

* **Media Framing:** 12-byte RTP-compatible header (`version`, `flags`, `sequence_number`, 48 kHz `timestamp`, `session_token`) + `libopus` 48 kHz stereo frames (`+480` ticks/10 ms; `+960` ticks/20 ms).
* **Windows WASAPI Loopback & Per-Process Capture:**
  * Continuous `10 ms` / `20 ms` zeroed PCM silence synthesis on a monotonic QPC cadence when `GetNextPacketSize() == 0` (encoded as lightweight Opus silence frames; no DTX markers or timestamp jumps).
  * Reconciles `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` QPC deltas against the synthesized RTP cursor.
  * Detects `aarch64` hosts and monitors `IAudioMeterInformation::GetPeakValue()`: `GetNextPacketSize() == 0` for `> 3 s` at start or while peak `> 0` triggers a non-blocking amber HUD warning.
  * Per-process capture (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`, Win 10 19041+): target PID exit/silence keeps streaming silence with a warning; never auto-falls back to system-wide audio.
* **Adaptive Jitter & Drift Control:**
  * RFC 3550 smoothed jitter (`J = J + (|D| - J) / 16`) with fast growth and conservative recovery; missed deadlines trigger Opus PLC.
  * Two-tier Android jitter ceiling: user preset (`60–150 ms`) while foreground/screen-on; automatic `200 ms` off-screen safety ceiling (disabled in strict Low Latency mode).
  * PI-loop adaptive resampler for oscillator drift, with a `1.0x` Bit-Perfect bypass toggle.
* **Mobile OS Lifecycle Compliance:**
  * **Android 14–17 (Option A):** Never call `startForegroundService()` from a background LAN HTTP handler. Foreground starts `MediaPlaybackService` (`FOREGROUND_SERVICE_MEDIA_PLAYBACK`) within `<= 10 s` before returning `200 OK` on `/prepare-stream`; backgrounded receivers post a high-priority "Accept / Decline" notification.
  * **Wake & Wi-Fi Locks:** `PARTIAL_WAKE_LOCK` uses PII-free tag `"localsound:audio_stream"`, strict `try-finally`/`onDestroy()` cleanup, and a `30 s` inactivity/dead-peer watchdog (no 2 h cap on active playback). `MulticastLock` runs only during active discovery; `WIFI_MODE_FULL_LOW_LATENCY` steps down off-screen.
  * **iOS 14+:** User-initiated foreground Connect/Ready activates `AVAudioSession(playback)` and starts CoreAudio pull callbacks draining a lock-free SPSC ring buffer.

## 5. Flutter Isolate Contract & UI (Phases 4–5)

* `RustLib.init()` executes once inside the single `packages/audio_isolates/` worker isolate before `IsolateSyncServerStateAction`.
* `packages/core/` owns canonical peer/session state; Refena (`app/`) projects state and persists UI preferences.
* Adaptive Material 3 shell: desktop navigation rail + system tray; mobile bottom nav (**Receive**, **Cast**, **Settings**); Radar Home, Active Stream HUD, Audio & Drift Settings, and 6-step LAN Troubleshooter.
