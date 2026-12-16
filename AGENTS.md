# LocalSound — Agent Governance & Architecture Rules

LocalSound is an offline-first, zero-config Wi-Fi LAN audio streaming application built on a unified **Flutter + Rust monorepo**.

## 1. Monorepo Topology & Unidirectional Dependency Chain

Strictly enforce this dependency graph with **zero reverse or cross-layer shortcuts**:

```text
app/ (Flutter + Refena)
  └──► packages/audio_isolates/ (Pure Dart worker + task helpers)
         ├──► packages/typed_isolates/ (Pure Dart typed isolate wrapper)
         └──► packages/audio_ffi/ (FRB bindings + cargokit rust_builder/)
                └──► packages/core/ (Pure Rust crate: localsound_core)
```

* `packages/core/` (`localsound_core`) MUST have **zero Flutter/Dart dependencies**.
* `packages/typed_isolates/` and `packages/audio_isolates/` MUST have **zero `package:flutter` imports**.
* `packages/audio_ffi/rust/` contains **only `Cargo.toml` and `lib.rs`** wrapping `localsound_core` for `flutter_rust_bridge`.
* `packages/audio_isolates/lib/src/task/` MUST contain only pure helpers — **no `Isolate.spawn` calls inside `lib/src/task/`**.
* All `flutter_rust_bridge` v2 calls route through the single dedicated Dart worker isolate in `packages/audio_isolates/`, which calls `RustLib.init()` once before `IsolateSyncServerStateAction`. The Flutter UI isolate communicates solely via `packages/typed_isolates/`.

## 2. Canonical State & Headless Control

* `packages/core/` (`localsound_core`) is the **single source of truth** for verified peers (`discovery/store.rs`), TLS identity/certificates, and active stream sessions (`PendingAudioSessionGuard`, `ActiveStreamGuard`).
* `app/` (Refena) holds a reactive projection and UI preferences.
* Wire protocol paths remain `/api/localsend/v2/...` for LocalSend v2.2 discovery/control compatibility.
* Kotlin `MediaPlaybackService` (`MediaSession.Callback`) invokes direct C-ABI/JNI control hooks (`localsound_pause_stream`, `localsound_stop_stream`) on `packages/core/` so lock-screen/Bluetooth controls function when the Flutter UI engine is detached.

## 3. Locked Technical Invariants

1. **Rust MSRV:** `rust-version = "1.88"` workspace-wide in `/Cargo.toml` (supports `wasapi` per-process loopback `record_application`).
2. **Real-Time Determinism:** Zero-panic FFI; decoding, resampling, and playout run in native Rust/C++ threads over a lock-free SPSC ring buffer with **no mutexes, JNI/FFI calls, Dart GC pauses, or Dart/Swift timers on the audio path**.
3. **Windows WASAPI Loopback:** Synthesize continuous `10 ms` / `20 ms` zeroed PCM frames on a monotonic QPC cadence (lightweight Opus silence frames; **no DTX pause markers or RTP timestamp jumps**). Reconcile `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` QPC deltas against the synthesized RTP cursor. Monitor `aarch64` + `IAudioMeterInformation::GetPeakValue()` for mixer bypass (`> 3 s` at `GetNextPacketSize() == 0` or while peak `> 0` -> amber HUD warning). On target PID exit/silence, keep streaming silence + warn; **never** auto-fallback to default output.
4. **Android 14–17 FGS & Wake Locks:** Mobile-foreground / user-accepted model (**Option A**). Never call `startForegroundService()` from a background LAN HTTP handler. `PARTIAL_WAKE_LOCK` uses PII-free tag `"localsound:audio_stream"`, strict `try-finally`/`onDestroy()` release, and a **30 s inactivity/dead-peer watchdog** (no 2 h hard cap). Jitter ceiling uses two tiers: `60–150 ms` foreground/screen-on, stepping up to `200 ms` off-screen (disabled in strict Low Latency mode).
5. **iOS Lifecycle & Entitlement:** Foreground user-initiated Connect/Ready activates `AVAudioSession(playback)` + CoreAudio pull. Missing `com.apple.developer.networking.multicast` entitlement degrades gracefully with a warning; CIDR HTTPS `/register` probing, manual IP, and Favorites must work without multicast.

## 4. Formatting, Tooling & Verification Gates

* **Dart/Flutter:** Pin SDK via `/.fvmrc` (`3.41.6`). Format at **150-column** line length (`dart format --line-length 150`). Platform checks: `Theme.of(context).platform` in widgets, `defaultTargetPlatform` in lower layers, `dart:io.Platform` only for OS API calls.
* **Rust:** Always validate both minimal (`--no-default-features`) and full (`--features full`) builds:
  * `cargo check --workspace --features full`
  * `cargo clippy --workspace --features full --all-targets -- -D warnings`
  * `cargo test -p localsound_core --features full`
* **Documentation Budgets:** Keep `/docs/SPEC_UNIFIED.md` under 20,000 tokens. Keep `.agents/rules/*.md` flat (no nested subdirectories) and `.agents/skills/*/SKILL.md` triggers in `snake_case`.
