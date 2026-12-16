# Flutter–Rust Unidirectional Isolate Contract

* **Unidirectional Dependency Graph:**
  `app/` -> `packages/audio_isolates/` -> `packages/typed_isolates/` + `packages/audio_ffi/` -> `packages/core/` (`localsound_core`).
  Reverse imports or direct `app/ -> packages/audio_ffi/` FRB calls are forbidden.
* **Pure Dart Boundaries:**
  * `packages/typed_isolates/` and `packages/audio_isolates/` MUST remain pure Dart (zero `package:flutter` imports).
  * All networking (UDP multicast, CIDR HTTPS probing, TLS/HTTPS control plane, RTP), Opus coding, DSP, and audio I/O execute in Rust (`packages/core/`). `packages/audio_isolates/` is solely a thin Dart FFI/event-pump worker.
  * `packages/audio_isolates/lib/src/task/` MUST contain only pure helpers; never call `Isolate.spawn` inside `lib/src/task/`.
* **Single FRB Worker Isolate:**
  * Route **all** `flutter_rust_bridge` v2 calls through the single dedicated Dart worker isolate in `packages/audio_isolates/`.
  * Call `RustLib.init()` exactly once inside that worker isolate before dispatching `IsolateSyncServerStateAction`.
  * The Flutter UI isolate (`app/`) communicates solely via `packages/typed_isolates/` channels.
* **FRB Crate Layout:** `packages/audio_ffi/rust/` contains only `Cargo.toml` and `lib.rs`; `cargokit` native build scripts live in `packages/audio_ffi/rust_builder/`.
* **Canonical State:** `packages/core/` owns verified peers (`discovery/store.rs`), TLS cert/fingerprint, and active sessions (`ActiveStreamGuard`). Refena (`app/`) maintains a reactive projection and UI settings.
* **Dart Conventions:** Pin Flutter via `/.fvmrc`, format at **150 columns** (`dart format --line-length 150`), and use `Theme.of(context).platform` in widgets, `defaultTargetPlatform` in lower layers, and `dart:io.Platform` only for OS API calls.
