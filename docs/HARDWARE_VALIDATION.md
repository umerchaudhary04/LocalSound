# LocalSound — Hardware Soak, Play Vitals & Latency Validation Protocol

This document governs physical-device validation across **Windows 10/11 (x64 & ARM64)**, **Android 14–17 (API 34–37)**, and **iOS 14+** prior to release sign-off.

---

## 1. Automated Host & ADB Helper Scripts

* **Windows Host Preflight & WASAPI Smoke:**
  ```powershell
  powershell -File scripts/verify/windows_soak_check.ps1
  ```
* **Android Forced Doze, Standby & Wake-Lock Leak Audit:**
  ```powershell
  powershell -File scripts/verify/android_soak_audit.ps1 -PhoneLanIp <PHONE_LAN_IP>
  ```

---

## 2. End-to-End Hardware Soak Test Matrix

| # | Scenario | Expected System Behavior (Locked Decisions #1–#10) | Pass / Fail |
| :--- | :--- | :--- | :--- |
| 1 | **60-min PC -> Android Extended Soak (Balanced 20 ms)** | Smooth PI resampling tracks clock skew cleanly; `Loss < 0.1%`; zero audio dropouts across Doze transitions (`dumpsys deviceidle force-idle`) and `rare` standby bucket. | [ ] |
| 2 | **60-min PC -> iOS Detached Background Soak** | Detach Xcode debugger, start stream from foreground **Connect / Ready** (`AVAudioSession(playback)`), lock screen for 60 min, verify continuous playback + Control Center pause/resume. | [ ] |
| 3 | **PC Headphone Plug / Unplug & Endpoint Swap** | WASAPI detects `AUDCLNT_E_DEVICE_INVALIDATED`, auto-rebinds new default render endpoint, emits `DefaultDeviceRerouted`, zero UDP session drops. | [ ] |
| 4 | **PC Hardware Mute & Unmute** | Continuous QPC silence frames maintain monotonic RTP sequence/timestamps; UI renders non-blocking amber `PC Host Audio Is Muted` banner. | [ ] |
| 5 | **Exclusive Mode Conflict (`AUDCLNT_E_DEVICE_IN_USE`)** | Captured cleanly without panic; UI opens inline Exclusive Mode fix dialog. | [ ] |
| 6 | **Windows 10 19041+ Per-App PID Exit** | Target app closes -> sender streams silence and surfaces `Target App Exited or Stopped Audio` amber banner; **never** leaks system-wide audio. | [ ] |
| 7 | **Noisy Wi-Fi Burst & Screen-Off Ceiling Expansion** | Screen-off transitions trigger `BackgroundState(true)` stepping adaptive ceiling from `60–150 ms` to `200 ms` in Balanced/High Stability mode (disabled in `LowLatency10ms`). | [ ] |
| 8 | **Android Lock-Screen & Bluetooth Headless Controls** | Lock phone -> press Pause/Stop via lock-screen `MediaStyle` or Bluetooth headset -> `NativeControlBridge` invokes `localsound_pause_stream` / `localsound_stop_stream` directly cleanly even if Flutter UI is backgrounded. | [ ] |
| 9 | **30 s Inactivity Watchdog (No `/stop` Packet)** | Kill PC process mid-stream -> wait `35 s` -> `adb shell dumpsys power` shows zero `"localsound:audio_stream"` wake locks; `MediaPlaybackService` stopped. | [ ] |
| 10 | **Long >2 h Playback Session** | Verify active `mediaPlayback` FGS + Oboe stream stays alive past 2 hours (watchdog applies to dead-peer inactivity only, not an artificial 2 h cap). | [ ] |

---

## 3. Google Play Vitals & Perfetto Audit

1. **Android Studio Background Task Inspector:** Confirm `MediaPlaybackService` starts within `<= 10 s` strictly after user-foreground initiation or high-priority **Accept** tap (`Option A`), with `foregroundServiceType="mediaPlayback"` and `PARTIAL_WAKE_LOCK` tagged `"localsound:audio_stream"`.
2. **Perfetto System Trace (`atrace` `audio` + `power` + `sched`):**
   * Verify Oboe `on_audio_ready` callback period stays within nominal device burst (`2–5 ms`) with **zero** mutex lock contention, heap allocations, or JNI calls on the real-time audio thread.

---

## 4. Pipeline Latency Profiling Worksheet

Record measured values on target hardware across presets:

| Pipeline Stage | Low Latency (10 ms) Target | Balanced (20 ms) Target | Measured (ms) | Notes |
| :--- | :--- | :--- | :--- | :--- |
| Windows WASAPI Loopback Capture | `10 ms` | `20 ms` | | Shared event-driven capture |
| `libopus` Encode + RTP Packetize | `< 1.5 ms` | `< 2.5 ms` | | 48 kHz stereo `128–192 kb/s` |
| LAN Wi-Fi UDP Transit (`ping / 2`) | `1–4 ms` | `1–6 ms` | | Verify `WIFI_MODE_FULL_LOW_LATENCY` screen-on |
| Adaptive Jitter Buffer Depth | `20–40 ms` | `50–80 ms` | | Auto safety ceiling `200 ms` screen-off (Balanced+) |
| SPSC Ring + Oboe / CoreAudio Burst | `4–10 ms` | `6–15 ms` | | `PerformanceMode::LowLatency` (Oboe) |
| **Estimated End-to-End Total** | **`~36–55 ms`** | **`~78–123 ms`** | | Target `< 60 ms` (LL) / `< 125 ms` (Balanced) |
