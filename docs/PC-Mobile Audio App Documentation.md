## **Recommended Application Name**

**Top Pick: LocalSound**

* Directly echoes LocalSend's open-source heritage and zero-config LAN philosophy while immediately communicating its purpose—streaming live audio locally without cloud servers or accounts. It is short, self-explanatory across desktop and mobile app stores, and pairs cleanly with the Rust core crate (localsend\_audio).

## **System Analysis: Functional & Non-Functional Requirements**

The specification defines an **open-source, offline-first Wi-Fi LAN audio streaming app** built on a unified **Flutter \+ Rust monorepo** (app/ \+ packages/core/ bridged via packages/audio\_isolates/ and flutter\_rust\_bridge). A single codebase adapts to two roles: **PC Sender** (captures system or per-app audio and streams Opus over UDP) and **Mobile Receiver** (discovers PCs, verifies TLS fingerprints, decodes Opus with adaptive jitter/drift control, and plays audio via native OS callbacks).

### **Functional Requirements**

| ID | Capability | Unified System Behavior | Grounded Technical Basis |
| :---- | :---- | :---- | :---- |
| **FR-1** | Zero-Config Discovery & Fallback | Broadcasts LocalSend v2.2 announce-only UDP multicast (224.0.0.167:53317 IPv4, ff12::fd3a:e420:53317 IPv6) and verifies peers via unicast HTTPS POST /api/localsend/v2/register. Falls back to CIDR subnet HTTPS probing, manual IP entry, and saved Favorites. | 224.0.0.0/24 chosen for Android multicast compatibility; v1 packets ignored. |
| **FR-2** | System & Per-App Capture (PC) | Captures default output via Windows WASAPI loopback, macOS CoreAudio (cidre) or ScreenCaptureKit, or Linux native PipeWire. Windows 10 build 19041+ adds optional per-process tree capture. | Per-process loopback (AUDIOCLIENT\_ACTIVATION\_TYPE\_PROCESS\_LOOPBACK) taps upstream of master endpoint mute (OS/driver-dependent). |
| **FR-3** | Silence-Gap Continuity | Detects WASAPI loopback stalls (AUDCLNT\_BUFFERFLAGS\_DATA\_DISCONTINUITY) when playback pauses and synthesizes timed zeroed silence frames so the receiver buffer stays synchronized. | Mitigates Windows WASAPI GetBuffer stalls during silence. |
| **FR-4** | Background Mobile Playout | Sustains uninterrupted playout with the screen locked or app backgrounded, exposing lock-screen, notification-shade, and Bluetooth play/pause/disconnect controls. | Android mediaPlayback Foreground Service \+ MediaStyle \+ MediaSession; iOS AVAudioSession \+ UIBackgroundModes (audio). |
| **FR-5** | Latency & Bit-Perfect Modes | Lets users choose **Low Latency** (10 ms Opus), **Balanced** (20 ms Opus, default), or **High Stability** presets, plus toggle between smooth **Clock-Drift Compensation** (PI-loop resampling) and **1.0x Bit-Perfect** playout. | Balances Opus framing latency (26.5 ms vendor-reported at 20 ms framing) against DSP transparency. |
| **FR-6** | Mute Alerts & LAN Troubleshooter | Detects PC hardware mute (AudioEndpointVolume.Mute) or WASAPI exclusive-mode lockouts (AUDCLNT\_E\_\*) with non-blocking guidance; provides a guided 6-step LAN diagnostic checklist on both roles. | Covers guest Wi-Fi/AP isolation, Windows Public vs. Private profile, inbound TCP/UDP 53317 firewall, macOS/iOS Local Network toggle, VPN LAN bypass, and manual IP fallback. |

### **Non-Functional Requirements**

* **Audio Continuity Over Minimal Buffering**: Asymmetric adaptive jitter buffer (RFC 3550 smoothed jitter \$J \= J \+ (\\vert{}D\\vert{} \- J) / 16\$) grows quickly during Wi-Fi congestion spikes (growth\_step up to a 60–150 ms ceiling) and recovers conservatively (recovery\_step) once stable; missed deadlines trigger Opus Packet Loss Concealment (PLC).  
* **Clock-Drift Stability**: Independent sender/receiver oscillators (e.g., 100 ppm \= 6 ms/min drift) are corrected by a heavily smoothed PI-loop adaptive resampler that avoids WSOLA transient doubling ("flamming") while supporting a 1.0x Bit-Perfect bypass.  
* **Security & Session Integrity**: Every peer registration verifies that the uppercase-hex SHA-256 of the peer's TLS certificate DER matches its claimed payload fingerprint. Plain HTTP registrations are dropped; mismatches return HTTP 403. Single-session concurrency is enforced via Rust drop guards (PendingAudioSessionGuard, ActiveStreamGuard) and per-packet session\_token validation.  
* **Real-Time Determinism**: Zero-panic FFI; all decoding, resampling, and hardware playout execute in native Rust/C++ threads over a lock-free SPSC ring buffer with no mutexes, JNI/FFI calls, Dart GC pauses, or Dart/Swift timers on the audio path.  
* **Mobile OS & Battery Compliance**: Android 14–17 enforces FOREGROUND\_SERVICE, FOREGROUND\_SERVICE\_MEDIA\_PLAYBACK, POST\_NOTIFICATIONS (13+), startForeground() within 10 s, and non-shortService FGS \+ while-in-use capability on API 37\. PARTIAL\_WAKE\_LOCK uses a hardcoded PII-free tag, try-finally release, and timeout safeguard to stay below Google Play Vitals' excessive wake-lock threshold (\$\\ge\$ 2 h in 24 h across \>5% of sessions over 28 days). MulticastLock runs only during active discovery; WIFI\_MODE\_FULL\_LOW\_LATENCY applies foreground/screen-on and steps down to WIFI\_MODE\_FULL\_HIGH\_PERF off-screen. iOS 14+ requires Apple's com.apple.developer.networking.multicast entitlement.  
* **Engineering & Governance**: Unidirectional dependency chain (app/ \$\\rightarrow\$ packages/audio\_isolates/ \$\\rightarrow\$ packages/typed\_isolates/ \+ Rust FFI \$\\rightarrow\$ packages/core/ with zero Flutter dependencies), FVM-pinned Flutter/Dart, 150-column Dart formatting, \--features full Cargo gates, and Antigravity workspace discipline (/AGENTS.md, flat .agents/rules/\*.md, .agents/skills/\*/SKILL.md, and /docs/SPEC\_UNIFIED.md within the two 20,000-token budgets).

## **Product Requirements Document (PRD)**

### **Vision & Value Proposition**

LocalSound lets users turn any smartphone or tablet on the same Wi-Fi network into a low-latency wireless speaker or headphone receiver for their PC—with LocalSend's instant, account-free peer discovery and zero internet dependency.

### **Target Platforms & Device Roles**

| Role | Target Platforms | Primary Responsibility | Native Audio Path | Documented Caveats |
| :---- | :---- | :---- | :---- | :---- |
| **PC Sender** | Windows 10/11 (x64 primary), macOS 13+, Linux | Capture system or app audio, encode Opus frames, run HTTPS control plane & UDP media stream | Windows WASAPI loopback; macOS CoreAudio (cidre) / ScreenCaptureKit; Linux PipeWire | Win 11 ARM64 drivers may bypass software mixer (GetNextPacketSize() \== 0); ScreenCaptureKit requires Screen Recording permission. |
| **Mobile Receiver** | Android 10–17 (API 29–37), iOS 14+ | Discover PCs, verify TLS certificate fingerprints, buffer/decode Opus, play out via speakers/headset | Android Oboe (AAudio/OpenSL ES); iOS CoreAudio \+ AVAudioSession | Android 14–17 strict mediaPlayback FGS rules; iOS 14+ requires Apple-approved multicast entitlement. |

### **Validation & Release Criteria**

* **Hardware Latency Profiling**: Because no independent end-to-end Rust-vs-Flutter Wi-Fi audio benchmark exists in the source documentation, v1.0 profiles each verifiable pipeline stage on real hardware (capture framing, 10 ms vs. 20 ms Opus framing, adaptive jitter depth, and OS audio callbacks).  
* **Soak & Lifecycle Reliability**: Zero wake-lock leaks in Android Studio Background Task Inspector / Perfetto; continuous playback through Android forced Doze, restricted standby (rare bucket), iOS backgrounding (detached from Xcode), PC output-device hot-swaps, and prolonged silence pauses.

### **Explicit Non-Goals (Version 1.0)**

* Cross-internet WAN streaming, cloud WebRTC signaling, or TURN relays.  
* DRM-protected audio circumvention.  
* Multi-phone synchronized speaker arrays.  
* Mobile-to-PC microphone uplink.

## **Technical Requirements Document (TRD)**

### **Monorepo & Workspace Architecture**

| Monorepo Path | Stack | Responsibility | Enforced Constraints |
| :---- | :---- | :---- | :---- |
| /Cargo.toml | Rust Workspace | Unifies packages/core and packages/audio\_isolates/rust under one Cargo.lock | Always test & lint with \--features full |
| /pubspec.yaml | Dart Pub Workspace | Unifies app, packages/audio\_isolates, packages/typed\_isolates | Pin SDK via .fvmrc; run fvm flutter / fvm dart |
| /packages/core/ | Pure Rust (localsend\_audio) | Multicast v2.2, TLS/HTTPS control plane, Opus codec, RTP framing, jitter buffer, PI drift loop, native capture/playout | Feature-gated (crypto, http, multicast, audio-capture, audio-playout, full); zero Flutter dependencies |
| /packages/audio\_isolates/ | Dart \+ flutter\_rust\_bridge | FRB crate (rust/), rust\_builder/ (cargokit), parent/child isolate channels, pure lib/src/task/ helpers | No isolate spawning inside lib/src/task/; sync state via IsolateSyncServerStateAction before startup; rust/ contains only lib.rs |
| /packages/typed\_isolates/ | Pure Dart | Typed send/receive wrapper over Dart Isolate | Keeps networking/serialization off UI thread |
| /app/ | Flutter \+ Refena | Adaptive UI, NotifierProvider & ReduxProvider, dart\_mappable/freezed models, Slang i18n, native Android/iOS hooks | 150-column Dart format; Theme.of(context).platform in widgets, defaultTargetPlatform in lower layers, dart:io.Platform for OS APIs |

### **Discovery & Authenticated Control Plane**

* **Multi-Interface UDP Multicast**: Binds one socket per active IPv4 interface (SO\_REUSEPORT/SO\_REUSEADDR \+ IP\_MULTICAST\_IF) and one IPV6\_V6ONLY socket per IPv6 interface index, storing IPv6 scope ID inside PeerIp so link-local HTTPS calls resolve. Loopback stays enabled; self-announcements are filtered by fingerprint.  
* **TLS Pinning & Session Endpoints**:  
  * POST /api/localsend/v2/register — deduplicates peers in discovery/store.rs only after verifying SHA256(client\_cert\_DER).to\_upper\_hex() \== payload.fingerprint (HTTP 403 on mismatch; plain HTTP dropped).  
  * POST /api/localsend/v2/audio/prepare-stream — negotiates session\_id, 48 kHz stereo parameters, 10/20 ms frame duration, bitrate, and receiver ephemeral UDP port; guarded by PendingAudioSessionGuard and ActiveStreamGuard (HTTP 409 if already streaming).  
  * POST /api/localsend/v2/audio/keepalive & POST /api/localsend/v2/audio/stop — 3 s HTTPS heartbeat carrying PC mute/device-error telemetry, plus deterministic teardown.

### **Real-Time Audio Data Plane & Native Engines**

* **Media Framing & Codec**: UDP datagrams with a 12-byte RTP-compatible header (version, flags, sequence\_number, 48 kHz timestamp, session\_token), carrying libopus (1.5.2 / 1.6 via Rust FFI) 48 kHz stereo frames (+480 ticks per 10 ms; \+960 ticks per 20 ms) at 128–192 kb/s.  
* **PC Capture**: Windows wasapi crate (MSRV Rust 1.85; Rust 1.88 for per-process record\_application) with automatic default-device re-routing and mute/exclusive-mode detection; macOS cidre (CoreAudio record, avoiding cpal ScreenCaptureKit leak/crash issues); Linux native PipeWire \+ XDG Desktop Portal.  
* **Mobile Playout & NDK Build**: Android oboe (PerformanceMode::LowLatency, SharingMode::Shared, AudioOutputCallback) and iOS Rust/CoreAudio pull callbacks draining a lock-free SPSC ring buffer. Cross-compiled for Android (arm64-v8a, armeabi-v7a, x86, x86\_64) via cargo-ndk with ANDROID\_SDK\_HOME/ANDROID\_SDK\_ROOT, ANDROID\_NDK\_HOME, CMake (\-DCMAKE\_TOOLCHAIN\_FILE), and LLVM/Clang (llvm-config/libclang).

## **UI/UX Brief**

### **Design Philosophy & Adaptive Shell**

Clean, high-contrast Material 3 design modeled on LocalSend with zero onboarding: launches straight into nearby verified peers with randomized two-word aliases (e.g., *"Nice Orange"*), device-type badges, and TLS fingerprint chips. One Flutter UI adapts via Theme.of(context).platform: compact navigation rail \+ optional system-tray minimize on desktop; thumb-friendly bottom navigation bar (**Receive**, **Cast**, **Settings**) on mobile.

### **Unified Screen Inventory**

| Screen | PC Sender View | Mobile Receiver View | Key Controls & Dynamic States |
| :---- | :---- | :---- | :---- |
| **1\. Discovery Radar (Home)** | Lists verified Mobile Receivers; header shows active PC playback device & capture health | *"Ready to Receive"* alias badge \+ TLS fingerprint; lists discovered PCs | Tap peer card to connect; \+ manual IP & Favorites; pull-to-refresh multicast burst |
| **2\. Active Stream HUD** | Stereo level meter, target phone badge, source picker (Default Output vs. Specific App on Win 10 19041+), Stop button | Large Play/Pause/Disconnect card, live telemetry pill (Buffer: 45 ms · Loss: 0%), local volume slider, host-mute indicator | Instant preset switch (Low Latency / Balanced / High Stability); collapses to persistent mini-bar |
| **3\. Audio & Drift Settings** | Captured sample rate readout, Opus bitrate (128 / 192 kb/s), frame size (10 / 20 ms), silence-padding status | Max jitter ceiling (60–150 ms), Clock-Drift switch (Smooth PI Resampling vs. Bit-Perfect 1.0x), Keep Screen On toggle | Defaults to zero-tweaking Balanced mode; advanced RTP jitter/ppm telemetry inside Diagnostics accordion |
| **4\. LAN Troubleshooter** | Checks Windows Private vs. Public profile and inbound TCP/UDP 53317 firewall status | Live permission badges (Local Network, Multicast, Notifications, Battery Optimization) | Guided 6-step checklist (Guest Wi-Fi, AP isolation, Firewall, Local Network, VPN LAN bypass, Manual IP) |

### **System-Level Feedback**

* **Android**: Non-dismissible MediaStyle notification showing source PC alias, play/pause state, and one-tap **Disconnect**, synced with lock-screen and Bluetooth headset controls via MediaSession.  
* **Windows**: Hardware mute triggers a clear amber HUD banner advising Per-App Capture (where supported) or unmuting speakers and lowering PC app output; Exclusive Mode conflicts open an inline dialog explaining how to disable exclusive control.

## **App Flow Diagrams**

### **End-to-End Discovery, Handshake, Streaming & Recovery Flow**

```
flowchart TD
    A["App Startup: preInit -> RustLib.init() -> IsolateSyncServerStateAction"] --> B["UDP Multicast Announce v2.2 (224.0.0.167:53317 / ff12::fd3a:e420:53317)"]
    B --> C{"Peers Discovered?"}
    C -- "No" --> D["Fallback: CIDR HTTPS Probe / Manual IP / Favorites"]
    C -- "Yes" --> E["Unicast HTTPS POST /api/localsend/v2/register (PeerIp + Scope ID)"]
    D --> E
    E --> F{"SHA-256(Client Cert DER) == Payload Fingerprint?"}
    F -- "No / Plain HTTP" --> G["Drop Request or Return HTTP 403"]
    F -- "Yes" --> H["Register Verified Peer in discovery/store.rs -> Update Radar UI"]
    H --> I["User Initiates Stream"]
    I --> J["Mobile Prep: Audio Focus + Android mediaPlayback FGS (<=10s) / iOS AVAudioSession + WiFi/Wake Locks"]
    J --> K["PC Sends HTTPS POST /api/localsend/v2/audio/prepare-stream"]
    K --> L{"ActiveStreamGuard Free?"}
    L -- "No" --> M["Return HTTP 409 Conflict"]
    L -- "Yes" --> N["Mobile Binds Ephemeral UDP Port + Starts Oboe/CoreAudio Callback -> Returns Port & session_token"]
    N --> O["PC Starts Capture (WASAPI / CoreAudio / PipeWire) & Streams Opus RTP over UDP"]
    O --> P["Parallel HTTPS Keepalive (3s) + Telemetry"]
    P --> Q{"Fault or Stop?"}
    Q -- "PC Device Swap" --> R["WASAPI Auto Re-Bind Default Endpoint (No Drop)"] --> O
    Q -- "PC Muted / Silence" --> S["Synthesize Timed Silence + Amber HUD Banner"] --> O
    Q -- "Wi-Fi Jitter Spike" --> T["Expand Adaptive Jitter Buffer + Opus PLC"] --> O
    Q -- "Screen Off / Background" --> U["FGS + PARTIAL_WAKE_LOCK + HIGH_PERF WiFi / AVAudioSession"] --> O
    Q -- "User Stop or Keepalive/UDP Timeout" --> V["POST /audio/stop -> Drain Audio -> Release Locks & FGS -> Return to Radar"]
```

### **Real-Time Audio Data Plane Pipeline**

```
flowchart LR
    S1["1. PC Capture & Silence Pad (wasapi / cidre / pipewire)"] -- "48 kHz Stereo PCM (10/20 ms)" --> S2["2. PC Opus Encoder & RTP Packetizer (libopus + 12B Header)"]
    S2 -- "UDP Datagrams (seq, ts, session_token)" --> S3["3. Mobile net_rx Thread (Verify Token, RFC 3550 Jitter, Reorder)"]
    S3 -- "Ordered Packets / Missed Deadlines" --> S4["4. Mobile DSP Worker (Opus Decode / PLC + PI-Loop Resampler or 1.0x Bit-Perfect)"]
    S4 -- "Lock-Free SPSC Ring Buffer" --> S5["5. Mobile OS Playout Callback (Oboe / CoreAudio -> Speakers/Headset)"]
```

## **Implementation Plan (Mapped for Monday.com)**

Use the 7 groups below (**Phase 0** through **Phase 6**) with columns **Status**, **Priority**, **Component / Path**, **Target Scope**, and **Verification Gate** on [LocalSound — Implementation Plan](https://alphasync-systems.monday.com/boards/5032987660).

| Phase (Group) | Task Item | Component / Path | Target Scope | Verification Gate |
| :---- | :---- | :---- | :---- | :---- |
| **Phase 0: Antigravity Config & Monorepo Scaffold** | Create /AGENTS.md, /docs/SPEC\_UNIFIED.md, 3 .agents/rules/\*.md files, and 2 .agents/skills/\*/SKILL.md skills | /AGENTS.md, .agents/ | Antigravity / Repo | Verify flat .agents/rules/, snake\_case triggers, and token/line ceilings |
| **Phase 0: Antigravity Config & Monorepo Scaffold** | Initialize /Cargo.toml, /pubspec.yaml, .fvmrc, analysis\_options.yaml (150-col), and scaffold packages/core, typed\_isolates, audio\_isolates, app | /Cargo.toml, /pubspec.yaml | Antigravity / Repo | flutter\_rust\_bridge\_codegen compiles cleanly |
| **Phase 0: Antigravity Config & Monorepo Scaffold** | Run baseline toolchain health check | Root workspace | Antigravity / Repo | fvm flutter doctor, fvm dart analyze, cargo check \--workspace \--features full |
| **Phase 1: Rust Core Discovery & TLS Control Plane** | Implement v2.2 multi-interface IPv4/IPv6 UDP announce sockets, PeerIp scope tracking, discovery/store.rs, and TLS SHA-256 verification | packages/core/src/multicast/ | Rust Core | Verified peer promotion; plain HTTP dropped |
| **Phase 1: Rust Core Discovery & TLS Control Plane** | Implement /api/localsend/v2/audio/prepare-stream, keepalive, and stop with PendingAudioSessionGuard & ActiveStreamGuard | packages/core/src/http/ | Rust Core | Single active audio session enforced (HTTP 409 on conflict) |
| **Phase 1: Rust Core Discovery & TLS Control Plane** | Add Rust integration tests for HTTP 403 fingerprint mismatch, IPv6 PeerIp scope resolution, and session guards | packages/core/tests/ | Rust Core | cargo test \--features full passes |
| **Phase 2: Opus Codec, RTP Framing & Drift Loop** | Integrate libopus bindings (48 kHz stereo, 10/20 ms, PLC) and verify cargo-ndk Android cross-compilation (arm64-v8a, armeabi-v7a) | packages/core/src/audio\_codec/ | Rust Core | cargo-ndk builds with ANDROID\_NDK\_HOME & CMake toolchain |
| **Phase 2: Opus Codec, RTP Framing & Drift Loop** | Build sequence reordering, RFC 3550 jitter estimation, asymmetric adaptive buffer, PI-loop resampler, and 1.0x Bit-Perfect toggle | packages/core/src/jitter/ | Rust Core | Unit tests for growth/recovery steps and PLC fallback |
| **Phase 2: Opus Codec, RTP Framing & Drift Loop** | Write deterministic trace simulations (burst delay, drops, \+80/-100 ppm skew over 30 simulated min) | packages/core/src/jitter/ | Rust Core | Stable buffer convergence & clean cargo clippy \--features full |
| **Phase 3: PC Audio Capture Engines** | Implement Windows WASAPI loopback, discontinuity silence padding, auto default-device re-routing, mute/exclusive alerts, and Win 10 19041+ per-app capture | packages/core/src/capture/windows.rs | PC Sender | Handles mute, exclusive-mode AUDCLNT\_E\_\*, and pause/resume |
| **Phase 3: PC Audio Capture Engines** | Add Linux native PipeWire \+ XDG Desktop Portal and macOS cidre/CoreAudio backends behind \#\[cfg(target\_os \= ...)\] | packages/core/src/capture/ | PC Sender | Cross-platform feature-gated compilation |
| **Phase 3: PC Audio Capture Engines** | Run Windows hardware/virtual-cable loopback duration tests across playback pause/resume transitions | packages/core/src/capture/ | PC Sender | cargo test \--features full \+ zero silence-gap desync |
| **Phase 4: Mobile Audio Playout, Isolates & OS Services** | Implement Android oboe (PerformanceMode::LowLatency, lock-free SPSC ring buffer) and iOS CoreAudio playout | packages/core/src/playout/ | Mobile Receiver | Deterministic real-time callback with zero mutexes/FFI |
| **Phase 4: Mobile Audio Playout, Isolates & OS Services** | Wire parent\_isolate\_provider.dart, actions.dart, child isolates, and pure lib/src/task/ helpers via flutter\_rust\_bridge | packages/audio\_isolates/ | Mobile Receiver | Zero network/audio I/O on Dart UI thread; no isolate spawn in task/ |
| **Phase 4: Mobile Audio Playout, Isolates & OS Services** | Implement Android MediaPlaybackService (mediaPlayback FGS, MediaSession, MulticastLock, WIFI\_MODE\_FULL\_LOW\_LATENCY, PARTIAL\_WAKE\_LOCK) and iOS AVAudioSession \+ multicast entitlement | app/android/, app/ios/ | Mobile Receiver | startForeground() within 10 s; timeout-guarded PII-free wake-lock |
| **Phase 4: Mobile Audio Playout, Isolates & OS Services** | Run physical hardware background tests (Android forced Doze, restricted standby rare bucket, Wi-Fi low-latency pings; iOS detached from Xcode) | Physical Android & iOS | Mobile Receiver | Continuous off-screen audio under Doze and iOS backgrounding |
| **Phase 5: Unified Adaptive Flutter UI/UX & Diagnostics** | Build Refena NotifierProvider/ReduxProvider \+ Actions and dart\_mappable/freezed models | app/lib/ | Flutter UI | fvm dart analyze passes cleanly |
| **Phase 5: Unified Adaptive Flutter UI/UX & Diagnostics** | Build adaptive desktop/mobile screens (Radar Home, Active Stream HUD, Audio & Drift Settings, Mute/Exclusive alerts, LAN Troubleshooter) \+ Slang i18n | app/lib/ | Flutter UI | Adaptive nav rail (desktop) and bottom nav (mobile) |
| **Phase 5: Unified Adaptive Flutter UI/UX & Diagnostics** | Run Flutter widget tests, 150-column formatting, and Antigravity visual layout review | app/ | Flutter UI | fvm flutter test & fvm dart format \--line-length 150 |
| **Phase 6: End-to-End Hardware Validation & Packaging** | Run extended LAN soak tests (PC-to-Android/iOS, screen locks, headphone swaps, noisy Wi-Fi) \+ Perfetto / Background Task Inspector audit | Full system | QA / Release | Zero wake-lock leaks; Play Vitals compliant |
| **Phase 6: End-to-End Hardware Validation & Packaging** | Build desktop installers (Inno Setup / LocalSend scripts) with synced Cargo/pubspec versions & verify Apple multicast entitlement approval | scripts/, manifests | QA / Release | Signed desktop packages & approved iOS multicast entitlement |

### **Ready-to-Use Antigravity Kickoff Sequence**

1. Run /grill-me Read /docs/SPEC\_UNIFIED.md and /AGENTS.md. Challenge any ambiguity in our WASAPI silence-gap logic, Android 14–17 foreground service lifecycle, and Flutter-Rust isolate contracts before scaffolding.  
2. Run /plan Draft the detailed Implementation Plan artifact for Phase 0 and Phase 1 only, listing exact files, Cargo feature gates, and automated tests.  
3. Review the generated /artifact, click **Proceed**, verify cargo test \--features full and fvm dart analyze pass, and run /compact before planning Phase 2\.

