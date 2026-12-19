import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)

    if let messenger = engineBridge.pluginRegistry.registrar(forPlugin: "LocalSoundLifecyclePlugin")?.messenger() {
      let channel = FlutterMethodChannel(name: "com.localsound/lifecycle", binaryMessenger: messenger)
      channel.setMethodCallHandler { call, result in
        switch call.method {
        case "startForegroundPlayback":
          do {
            try AudioSessionManager.shared.activatePlaybackSession()
            result(nil)
          } catch {
            result(FlutterError(code: "AUDIO_SESSION_ERROR", message: error.localizedDescription, details: nil))
          }
        case "stopForegroundPlayback":
          AudioSessionManager.shared.stopStream()
          AudioSessionManager.shared.deactivatePlaybackSession()
          result(nil)
        case "setPaused":
          let args = call.arguments as? [String: Any]
          let paused = args?["paused"] as? Bool ?? false
          AudioSessionManager.shared.pauseStream(paused)
          result(nil)
        case "setBackgroundState":
          let args = call.arguments as? [String: Any]
          let background = args?["background"] as? Bool ?? false
          AudioSessionManager.shared.setBackgroundState(background)
          result(nil)
        case "setForegroundEligible":
          let args = call.arguments as? [String: Any]
          let eligible = args?["eligible"] as? Bool ?? true
          AudioSessionManager.shared.setForegroundEligible(eligible)
          result(nil)
        case "acquireMulticastLock", "reportKeepaliveHeartbeat", "showIncomingRequestNotification":
          // Android-only lifecycle calls; no-op cleanly on iOS.
          result(nil)
        default:
          result(FlutterMethodNotImplemented)
        }
      }
    }
  }
}
