---
name: rust_core_verification
description: Verify the LocalSound Rust workspace (`localsound_core` and `audio_ffi` FFI crate) across feature gates, clippy lints, and integration tests.
---

# Rust Core Verification (`rust_core_verification`)

Run these checks from the repository root after any edit to `packages/core/` or `packages/audio_ffi/rust/`:

1. Verify minimal feature compilation (no default features):
   ```powershell
   cargo check -p localsound_core --no-default-features
   ```
2. Verify full workspace compilation with all features enabled:
   ```powershell
   cargo check --workspace --features full
   ```
3. Enforce zero Clippy warnings:
   ```powershell
   cargo clippy --workspace --features full --all-targets -- -D warnings
   ```
4. Execute unit and integration tests for `localsound_core`:
   ```powershell
   cargo test -p localsound_core --features full
   ```
