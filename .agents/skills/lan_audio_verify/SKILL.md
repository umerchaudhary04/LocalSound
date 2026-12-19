---
name: lan_audio_verify
description: Verify LocalSound end-to-end LAN audio streaming via Rust core tests, Android ADB forced Doze, standby bucket checks, Wi-Fi low-latency ping/jitter verification, wake-lock leak checks, and iOS Xcode-detached background audio verification. Don't use for pure-Dart formatting, Cargo clippy-only checks, or iOS/Android NDK CMake compilation.
---

# LAN Audio Streaming & Mobile Background Verification (`lan_audio_verify`)

Run this workflow after modifying `packages/core/src/playout/`, `app/android/`, `app/ios/`, or `packages/audio_isolates/` to verify real-time LAN streaming, Android 14–17 FGS/Doze survival, and iOS background playback.

## 1. Rust Core & Playout Verification Gate

Run from `e:\LocalSound` (ensure CMake is on `PATH` for `opusic-sys`):

```powershell
cargo check -p localsound_core --no-default-features
cargo clippy --workspace --features full --all-targets -- -D warnings
cargo test -p localsound_core --features full
```

Confirm all jitter, capture, and `playout_pipeline_test` cases pass (UDP -> `ReceiverDspPipeline` -> `SpscAudioRing` -> callback drain, two-tier jitter ceiling switching, and `localsound_pause_stream` / `localsound_stop_stream` C-ABI hooks).

## 2. Android Physical Device Doze, Standby & Wake-Lock Checks

Connect an Android 14–17 physical test device over USB (`adb devices`) and start an active stream first via foreground UI (Option A) or high-priority incoming-stream **Accept**:

1. **Force Doze & Deep Idle:**
   ```powershell
   adb shell dumpsys battery unplug
   adb shell dumpsys deviceidle force-idle
   ```
   Verify `MediaPlaybackService` remains active in `mediaPlayback` FGS and audio continues uninterrupted (absorbing DTIM beacon jitter up to `200 ms` in Balanced/High Stability mode).
2. **Restricted Standby Bucket Simulation:**
   ```powershell
   adb shell am set-standby-bucket com.localsound.localsound_app rare
   ```
3. **Wi-Fi Low-Latency Ping / Variance Check (Screen-On vs. Screen-Off):**
   ```powershell
   adb shell cmd wifi force-low-latency-mode enabled
   ping -n 30 <PHONE_LAN_IP>
   ```
   Inspect `AudioTelemetrySnapshot` / `dumpsys activity services com.localsound.localsound_app/.MediaPlaybackService` to verify zero underruns on screen-on and automatic `200 ms` ceiling safety on screen-off.
4. **30 s Inactivity Watchdog & Wake-Lock Leak Audit (Play Vitals):**
   Stop the PC sender without sending `/stop`, wait `35 s`, then run:
   ```powershell
   adb shell dumpsys power | Select-String "localsound:audio_stream"
   ```
   Confirm `PARTIAL_WAKE_LOCK` (`"localsound:audio_stream"`) and `MediaPlaybackService` have been cleanly released and stopped with zero leaked wake locks.
5. **Restore Device State:**
   ```powershell
   adb shell dumpsys deviceidle unforce
   adb shell dumpsys battery reset
   adb shell cmd wifi force-low-latency-mode disabled
   adb shell am set-standby-bucket com.localsound.localsound_app active
   ```

## 3. iOS Physical Device Detached Background Check

1. Launch on a physical iPhone/iPad, **stop Xcode debugger** (detaching debug keep-alive), and open the app directly from SpringBoard.
2. Tap **Connect / Ready** in the foreground to activate `AVAudioSession` (`playback` category) + CoreAudio pull.
3. Lock the screen / press Home and verify continuous playback across Control Center / AirPods pause & resume commands.
4. When building with `RunnerDev.entitlements` (without `com.apple.developer.networking.multicast`), verify multicast binds degrade gracefully with a HUD warning and manual IP / CIDR HTTPS probing succeeds.
