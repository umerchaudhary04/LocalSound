# LocalSound

**Offline-first, zero-configuration Wi-Fi LAN audio streaming from PC to Mobile.**

LocalSound turns any smartphone or tablet on your local Wi-Fi network into a low-latency wireless speaker or headphone receiver for your PC. Inspired by LocalSend's zero-setup peer discovery and unified Flutter + Rust architecture, all discovery, TLS identity pinning, and real-time Opus audio streaming happen strictly on your local subnet—with zero cloud relays, accounts, or internet dependency.

## Key Features

- **Zero-Config LAN Discovery:** Automatic LocalSend v2.2 UDP multicast discovery (`224.0.0.167:53317` IPv4 & `ff12::fd3a:e420:53317` IPv6 with link-local scope ID tracking), plus CIDR `/24` HTTPS subnet probing, manual IP entry, and saved Favorites.
- **Per-Device TLS Pinning:** Every peer registration verifies the uppercase-hex SHA-256 fingerprint of the client's X.509 certificate DER (`HTTP 403` on mismatch; plain HTTP dropped) and enforces a single active stream via RAII Rust guards.
- **System & Per-App PC Capture:** Captures 48 kHz stereo audio via Windows WASAPI shared loopback (with automatic default-device re-routing on headphone swaps), Windows 10 build 19041+ per-process loopback, macOS CoreAudio (`cidre`), and Linux native PipeWire.
- **Silence-Gap Continuity:** Monotonic QPC silence-frame synthesis with `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY` reconciliation keeps RTP timestamps strictly monotonic across playback pauses.
- **Adaptive Jitter & Clock-Drift Control:** Decouples fast Wi-Fi jitter absorption (RFC 3550 smoothed jitter, two-tier foreground/screen-off ceiling, Opus PLC) from slow crystal clock-drift correction (PI-loop adaptive resampler + **1.0x Bit-Perfect** bypass toggle).
- **Native Real-Time Mobile Playout:** Lock-free SPSC ring buffer feeding Android `oboe` (`PerformanceMode::LowLatency`) and iOS `CoreAudio` pull callbacks with zero mutexes, JNI/FFI calls, or Dart GC pauses on the audio thread.
- **Mobile OS Lifecycle Compliance:** Android 14–17 `mediaPlayback` Foreground Service with `MediaStyle` / `MediaSession` lock-screen JNI controls, discovery-only `MulticastLock`, and inactivity-guarded `PARTIAL_WAKE_LOCK`; iOS `AVAudioSession` background audio + multicast entitlement support.
- **Unified Adaptive Material 3 UI:** Single Flutter codebase adapting between a desktop `NavigationRail` and a mobile `NavigationBar` (**Receive**, **Cast**, **Settings**), complete with Discovery Radar, Active Stream HUD, Diagnostics, Slang i18n, and a 6-step LAN Troubleshooter.

## Architecture

LocalSound enforces a strict unidirectional dependency chain across a multi-language Cargo and Dart Pub monorepo:

```mermaid
flowchart LR
    UI["app/ (Flutter + Refena + Slang i18n)"] --> ISO["packages/audio_isolates/ (Pure Dart Worker Bridge)"]
    ISO --> TYPED["packages/typed_isolates/ (Pure Dart Typed Channels)"]
    ISO --> FFI["packages/audio_ffi/ (FRB v2 + cargokit Plugin)"]
    FFI --> CORE["packages/core/ (localsound_core — Pure Rust)"]
    ANDROID["Android MediaPlaybackService (Kotlin MediaSession)"] -. "Direct JNI / C-ABI Control Hooks" .-> CORE
```

### Real-Time Audio Pipeline

```mermaid
flowchart LR
    C1["PC Capture & QPC Silence Pad (WASAPI / CoreAudio / PipeWire)"] -- "48 kHz Stereo PCM (10/20 ms)" --> C2["Opus Encoder & 12B RTP Packetizer (libopus)"]
    C2 -- "UDP Datagrams (session_token)" --> C3["Mobile net_rx (Token Check, RFC 3550 Jitter, Reorder)"]
    C3 -- "Ordered Frames / PLC" --> C4["Mobile DSP (Opus Decode + PI-Loop Resampler / 1.0x Bit-Perfect)"]
    C4 -- "Lock-Free SPSC Ring Buffer" --> C5["OS Audio Callback (Android Oboe / iOS CoreAudio)"]
```

### Monorepo Layout

| Path | Stack | Responsibility |
| :--- | :--- | :--- |
| `packages/core/` | Pure Rust (`localsound_core`) | Multicast v2.2, TLS/HTTPS control plane, Opus codec, RTP framing, jitter buffer, PI drift resampler, native capture & playout |
| `packages/audio_ffi/` | Rust + Flutter (`cargokit`) | Frozen `flutter_rust_bridge` v2 API bindings and native library build orchestration |
| `packages/audio_isolates/` | Pure Dart | Single-worker Dart isolate hosting `RustLib.init()`, state mapping, and command dispatch |
| `packages/typed_isolates/` | Pure Dart | Typed send/receive isolate channels keeping serialization off the Flutter UI thread |
| `app/` | Flutter + Refena | Adaptive desktop/mobile Material 3 UI, Slang i18n, Android `MediaPlaybackService`, iOS `AudioSessionManager` |
| `scripts/` | PowerShell & Inno Setup | Version sync, Windows/Android release packaging, and hardware soak/wake-lock audit scripts |
| `docs/` | Markdown | Unified architecture spec, hardware validation protocol, and iOS release checklist |

## Supported Platforms

| Role | Platforms | Audio Engine | Notes |
| :--- | :--- | :--- | :--- |
| **PC Sender** | Windows 10/11 (x64 primary), macOS 13+, Linux | WASAPI loopback, CoreAudio (`cidre`), PipeWire | Win 10 19041+ supports per-app capture; Win 11 ARM64 mixer-bypass detection included |
| **Mobile Receiver** | Android 10–17 (API 29–37), iOS 14+ | Oboe (`AAudio`/`OpenSL ES`), CoreAudio + `AVAudioSession` | Android requires `mediaPlayback` FGS; iOS multicast requires Apple entitlement |

## Prerequisites

- **Rust:** `1.88+` (workspace MSRV, Rust 2024 edition) with `cargo-ndk` (`v4.1+`) and Android targets (`aarch64-linux-android`, `armv7-linux-androideabi`)
- **Flutter / Dart:** `3.41.6` pinned via [FVM](https://www.google.com/search?q=https%3A%2F%2Ffvm.app%2F) (`.fvmrc`)
- **Windows Builds:** Visual Studio Build Tools (C++), CMake, LLVM/Clang, and [Inno Setup 6](https://www.google.com/search?q=https%3A%2F%2Fjrsoftware.org%2Fisinfo.php) (for the Windows installer)
- **Android Builds:** **JDK 17 or JDK 21** (Gradle 8.14 does not support JDK 25+), Android SDK & NDK (`ANDROID_SDK_ROOT`, `ANDROID_NDK_HOME`)
- **iOS Builds (macOS host):** Xcode 15+, CocoaPods, and Apple Developer signing (`RunnerDev.entitlements` for local dev without multicast; `Runner.entitlements` for App Store)

## Quick Start (Development)

```bash
# 1. Clone the repository
git clone https://github.com/umerchaudhary04/LocalSound.git
cd LocalSound

# 2. Verify toolchain & workspace versions
fvm flutter doctor
pwsh -File scripts/sync_versions.ps1 -Check

# 3. Run Rust core checks & integration tests (29 tests)
cargo check -p localsound_core --no-default-features
cargo clippy --workspace --features full --all-targets -- -D warnings
cargo test -p localsound_core --features full

# 4. Run Dart formatting, static analysis, and Flutter widget tests
fvm dart format --line-length 150 --output=none --set-exit-if-changed app/lib app/test packages/typed_isolates packages/audio_isolates packages/audio_ffi/lib
fvm dart analyze packages/typed_isolates packages/audio_ffi packages/audio_isolates app
cd app && fvm flutter test
```

## Building Release Artifacts

### Windows Desktop & Installer (Inno Setup 6)

```powershell
# Builds localsound_app.exe (--release) and dist/windows/LocalSound-Setup-<version>-x64.exe
.\scripts\packaging\build_windows_release.ps1
```

The generated installer optionally registers Windows Firewall inbound TCP/UDP port `53317` rules for LocalSound discovery and control-plane traffic.

### Android Release (APK / App Bundle)

Ensure `JAVA_HOME` points to **JDK 17 or JDK 21** (the build script fails fast on JDK 25+):

```powershell
# Cross-compiles Rust for arm64-v8a & armeabi-v7a and builds the Android release bundle/APK
.\scripts\packaging\build_android_release.ps1
```

### iOS Release

Follow `docs/IOS_RELEASE_CHECKLIST.md` to verify `com.apple.developer.networking.multicast` entitlement approval per Bundle ID, switch from `RunnerDev.entitlements` to `Runner.entitlements`, and validate background audio playback detached from Xcode.

## Hardware Validation & Soak Testing

Before cutting a release, run the hardware validation suite documented in `docs/HARDWARE_VALIDATION.md`:

```powershell
# Windows host preflight (network profile, port 53317 firewall, WASAPI smoke tests)
.\scripts\verify\windows_soak_check.ps1

# Android physical-device soak & Play Vitals wake-lock audit (Doze, rare standby, low-latency Wi-Fi)
.\scripts\verify\android_soak_audit.ps1
```

## Roadmap (Post-v1.0)

Version 1.0 intentionally excludes cross-internet WAN streaming / TURN relays, DRM circumvention, multi-phone synchronized speaker arrays, and mobile-to-PC microphone uplink.

## License

This project is open source and licensed under the **MIT** License. See the `LICENSE` file for details.
