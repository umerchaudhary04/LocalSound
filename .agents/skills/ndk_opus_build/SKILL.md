---
name: ndk_opus_build
description: Cross-compile LocalSound's Rust core (`localsound_core`) and bundled `libopus` (`opusic-sys`) for Android ABIs (`arm64-v8a`, `armeabi-v7a`) using `cargo-ndk`, `ANDROID_NDK_HOME`, CMake (`-DCMAKE_TOOLCHAIN_FILE`), and NDK LLVM/Clang. Don't use for desktop Windows/macOS/Linux native builds, Flutter UI widget tests, or pure-Dart isolate analysis.
---

# Android NDK & Libopus Cross-Compilation (`ndk_opus_build`)

Use this workflow when verifying or building `packages/core` (`localsound_core`) and `packages/audio_ffi/rust` for Android (`arm64-v8a`, `armeabi-v7a`) with bundled `libopus` (`opusic-sys`).

## 1. Prerequisites & Environment Variables

1. **Android SDK & NDK (API 29+ minSdk):**
   ```powershell
   $env:ANDROID_SDK_ROOT = "$env:LOCALAPPDATA\Android\Sdk"
   $env:ANDROID_SDK_HOME = $env:ANDROID_SDK_ROOT
   $env:ANDROID_NDK_HOME = "$env:ANDROID_SDK_ROOT\ndk\27.0.12077973"
   ```
2. **CMake & Ninja:** Ensure Android SDK CMake (or Visual Studio CMake) is on `PATH`:
   ```powershell
   $env:PATH = "$env:ANDROID_SDK_ROOT\cmake\3.22.1\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
   ```
   `opusic-sys` passes `-DCMAKE_TOOLCHAIN_FILE=$env:ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake` automatically when `ANDROID_NDK_HOME` is set under `cargo-ndk`.
3. **LLVM / Clang:** `opusic-sys` ships pre-generated bindings by default. If enabling `opusic-sys/build-bindgen`, also point `LIBCLANG_PATH` to an installed `libclang.dll` / `libclang.so` (or NDK LLVM toolchain binaries at `$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\bin`).
4. **Rust Android Targets & `cargo-ndk`:**
   ```powershell
   rustup target add aarch64-linux-android armv7-linux-androideabi
   cargo install cargo-ndk
   ```

## 2. Cross-Compilation Verification Commands

Run from the repository root (`e:\LocalSound`):

```powershell
# Check minimal pure-Rust + full feature build across arm64-v8a and armeabi-v7a (API 29)
cargo ndk -t arm64-v8a -t armeabi-v7a -P 29 check -p localsound_core --features full

# Build shared library for cargokit / FRB integration
cargo ndk -t arm64-v8a -t armeabi-v7a -P 29 build -p rust_lib_audio_ffi --release
```

## 3. Common Failure Modes

* **`cmake` not found:** Prepend `$env:ANDROID_SDK_ROOT\cmake\3.22.1\bin` (or Visual Studio's `CMake\bin`) to `PATH`.
* **`ANDROID_NDK_HOME` unset or wrong NDK version:** Confirm `Test-Path "$env:ANDROID_NDK_HOME\build\cmake\android.toolchain.cmake"` evaluates to `True`.
* **Manual CMake invocation (if debugging `opus` directly):**
  ```powershell
  cmake -B build-android-arm64 -G Ninja `
    -DCMAKE_TOOLCHAIN_FILE="$env:ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" `
    -DANDROID_ABI=arm64-v8a `
    -DANDROID_PLATFORM=android-29
  ```
