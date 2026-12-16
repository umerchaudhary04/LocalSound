# Rust Core & Real-Time Audio Invariants

* **MSRV:** Workspace `rust-version = "1.88"` in `/Cargo.toml` (required for `wasapi` per-process loopback `record_application`).
* **Zero Flutter Dependencies:** `packages/core/` (`localsound_core`) must remain pure Rust with no Flutter/Dart SDK coupling.
* **Zero-Panic Real-Time Audio Path:** Decoding, resampling, and OS playout callbacks (Oboe / CoreAudio) must operate exclusively over a lock-free SPSC ring buffer with zero mutexes, panics, allocations, JNI/FFI calls, Dart GC pauses, or Dart/Swift timers.
* **Windows WASAPI Loopback Silence & ARM64 Rules:**
  * On `GetNextPacketSize() == 0`, synthesize continuous `10 ms` / `20 ms` zeroed PCM frames on a monotonic QPC cadence encoded as lightweight Opus silence frames (never use DTX pause markers or RTP timestamp jumps).
  * On `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY`, reconcile the QPC delta against the synthesized RTP timestamp cursor so sequence numbers and timestamps (`+480` / `+960` ticks) remain strictly monotonic.
  * Detect `aarch64` host and monitor `IAudioMeterInformation::GetPeakValue()`. If `GetNextPacketSize() == 0` persists for `> 3 s` from stream start or while `GetPeakValue() > 0`, continue streaming silence and emit a non-blocking amber HUD warning.
  * In per-process loopback mode (`Win 10 19041+`), if the target PID exits or stops audio, keep streaming synthesized silence and emit a telemetry/HUD warning; **never** auto-fallback to system-wide default output.
* **Cargo Verification Gate:** Always validate with both `cargo check --workspace --no-default-features` and `cargo test -p localsound_core --features full` + `cargo clippy --workspace --features full --all-targets -- -D warnings`.
