package com.localsound.localsound_app

/// Direct JNI bridge into `localsound_core` (`librust_lib_audio_ffi.so`).
///
/// Enables headless `MediaSession.Callback` (Bluetooth / lock-screen) pause and stop actions to
/// invoke Rust C-ABI hooks directly even when the Flutter UI engine is detached (locked decision #10).
object NativeControlBridge {
    @Volatile
    private var libraryLoaded = false

    init {
        try {
            System.loadLibrary("rust_lib_audio_ffi")
            libraryLoaded = true
        } catch (_: UnsatisfiedLinkError) {
            libraryLoaded = false
        }
    }

    fun pauseStream(paused: Boolean): Boolean =
        if (libraryLoaded) nativePauseStream(paused) else false

    fun stopStream(): Boolean =
        if (libraryLoaded) nativeStopStream() else false

    fun setBackgroundState(background: Boolean) {
        if (libraryLoaded) nativeSetBackgroundState(background)
    }

    fun setForegroundEligible(eligible: Boolean) {
        if (libraryLoaded) nativeSetForegroundEligible(eligible)
    }

    @JvmStatic
    external fun nativePauseStream(paused: Boolean): Boolean

    @JvmStatic
    external fun nativeStopStream(): Boolean

    @JvmStatic
    external fun nativeSetBackgroundState(background: Boolean)

    @JvmStatic
    external fun nativeSetForegroundEligible(eligible: Boolean)
}
