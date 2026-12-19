---
name: frb_codegen_sync
description: Regenerate flutter_rust_bridge v2 bindings in packages/audio_ffi from packages/audio_ffi/rust/src/lib.rs and verify pure-Dart and Flutter analysis gates.
---

# FRB Codegen Sync (`frb_codegen_sync`)

Run these steps whenever `packages/audio_ffi/rust/src/lib.rs` changes:

1. Regenerate FRB v2 Dart + Rust glue inside `packages/audio_ffi/`:
   ```powershell
   Push-Location packages/audio_ffi
   flutter_rust_bridge_codegen generate
   Pop-Location
   ```
2. Verify that `packages/audio_isolates/` and `packages/typed_isolates/` contain zero `package:flutter` imports.
3. Run Dart static analysis and 150-column formatting checks:
   ```powershell
   fvm dart analyze
   fvm dart format --line-length 150 --output=none --set-exit-if-changed app packages
   ```
