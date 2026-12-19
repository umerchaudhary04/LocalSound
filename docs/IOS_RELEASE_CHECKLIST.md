# LocalSound — iOS Release & Multicast Entitlement Checklist

Follow this checklist on macOS/Xcode before submitting LocalSound iOS builds to TestFlight or the App Store (locked decisions #7 and #11).

---

## 1. Apple Multicast Networking Entitlement (`com.apple.developer.networking.multicast`)

1. Apply for the **Multicast Networking Entitlement** for your exact production App Bundle ID via the Apple Developer portal.
2. In Xcode (`app/ios/Runner.xcodeproj`):
   * **Local Dev Signing (before Apple approval):** Point `CODE_SIGN_ENTITLEMENTS` to [RunnerDev.entitlements](file:///e:/LocalSound/app/ios/Runner/RunnerDev.entitlements) (empty dict). UDP multicast binds degrade gracefully to CIDR `/24` HTTPS `/register` probing, Manual IP, and Favorites with a non-fatal HUD notice.
   * **App Store / Ad-Hoc Release Signing (after Apple approval):** Point Release/Profile `CODE_SIGN_ENTITLEMENTS` to [Runner.entitlements](file:///e:/LocalSound/app/ios/Runner/Runner.entitlements) (`com.apple.developer.networking.multicast = true`) and regenerate your provisioning profile with the Multicast capability enabled.

---

## 2. `Info.plist`, Audio Session & CoreAudio Verification

- [ ] Verify [Info.plist](file:///e:/LocalSound/app/ios/Runner/Info.plist) contains `UIBackgroundModes` -> `audio` and `NSLocalNetworkUsageDescription`.
- [ ] Verify Rust staticlib symbols (`localsound_pause_stream`, `localsound_stop_stream`, `localsound_set_background_state`, `localsound_set_foreground_eligible`) are stripped-protected / reachable by `dlsym` inside [AudioSessionManager.swift](file:///e:/LocalSound/app/ios/Runner/AudioSessionManager.swift).
- [ ] Compile Rust iOS targets (`aarch64-apple-ios`) and build IPA cleanly on macOS (`fvm flutter build ipa --release`).

---

## 3. Xcode-Detached Physical Device Verification

- [ ] Install Release/TestFlight build onto physical iPhone/iPad and **detach completely from Xcode** (launch directly from SpringBoard).
- [ ] Tap **Connect / Ready** in the foreground to activate `AVAudioSession(playback)` and CoreAudio RemoteIO pull (`ios.rs`).
- [ ] Lock device screen and press Home; confirm uninterrupted playback and Control Center / AirPods Play, Pause, and Stop responsiveness.
- [ ] Verify no background PC-initiated start attempts crash or violate iOS background audio rules, and verify fallback CIDR `/24` scan works on dev-signed (`RunnerDev.entitlements`) builds.
