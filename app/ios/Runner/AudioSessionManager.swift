import AVFoundation
import MediaPlayer
import UIKit

/// Manages foreground user-activated `AVAudioSession` (`playback` category) and lock-screen
/// remote commands (`MPRemoteCommandCenter`), enforcing locked decision #7 and #10.
final class AudioSessionManager {
  static let shared = AudioSessionManager()

  private typealias PauseFn = @convention(c) (Bool) -> Bool
  private typealias StopFn = @convention(c) () -> Bool
  private typealias BackgroundFn = @convention(c) (Bool) -> Void
  private typealias ForegroundEligibleFn = @convention(c) (Bool) -> Void

  private var isObserving = false

  private init() {}

  func activatePlaybackSession() throws {
    let session = AVAudioSession.sharedInstance()
    try session.setCategory(.playback, mode: .default, options: [])
    try session.setPreferredSampleRate(48_000)
    try session.setActive(true)
    setForegroundEligible(true)
    registerObserversIfNeeded()
    configureRemoteCommands()
  }

  func deactivatePlaybackSession() {
    setForegroundEligible(false)
    let session = AVAudioSession.sharedInstance()
    try? session.setActive(false, options: .notifyOthersOnDeactivation)
  }

  func setBackgroundState(_ background: Bool) {
    if let sym = resolveSymbol("localsound_set_background_state", as: BackgroundFn.self) {
      sym(background)
    }
  }

  func setForegroundEligible(_ eligible: Bool) {
    if let sym = resolveSymbol("localsound_set_foreground_eligible", as: ForegroundEligibleFn.self) {
      sym(eligible)
    }
  }

  @discardableResult
  func pauseStream(_ paused: Bool) -> Bool {
    guard let sym = resolveSymbol("localsound_pause_stream", as: PauseFn.self) else {
      return false
    }
    return sym(paused)
  }

  @discardableResult
  func stopStream() -> Bool {
    guard let sym = resolveSymbol("localsound_stop_stream", as: StopFn.self) else {
      return false
    }
    return sym()
  }

  private func resolveSymbol<T>(_ name: String, as type: T.Type) -> T? {
    let rtldDefault = UnsafeMutableRawPointer(bitPattern: -2)
    guard let ptr = dlsym(rtldDefault, name) else {
      return nil
    }
    return unsafeBitCast(ptr, to: T.self)
  }

  private func registerObserversIfNeeded() {
    guard !isObserving else { return }
    isObserving = true

    let center = NotificationCenter.default
    center.addObserver(
      self,
      selector: #selector(handleInterruption(_:)),
      name: AVAudioSession.interruptionNotification,
      object: AVAudioSession.sharedInstance()
    )
    center.addObserver(
      self,
      selector: #selector(handleRouteChange(_:)),
      name: AVAudioSession.routeChangeNotification,
      object: AVAudioSession.sharedInstance()
    )
    center.addObserver(
      self,
      selector: #selector(handleDidEnterBackground),
      name: UIApplication.didEnterBackgroundNotification,
      object: nil
    )
    center.addObserver(
      self,
      selector: #selector(handleWillEnterForeground),
      name: UIApplication.willEnterForegroundNotification,
      object: nil
    )
  }

  private func configureRemoteCommands() {
    let remote = MPRemoteCommandCenter.shared()
    remote.playCommand.isEnabled = true
    remote.playCommand.addTarget { [weak self] _ in
      self?.pauseStream(false)
      return .success
    }
    remote.pauseCommand.isEnabled = true
    remote.pauseCommand.addTarget { [weak self] _ in
      self?.pauseStream(true)
      return .success
    }
    remote.stopCommand.isEnabled = true
    remote.stopCommand.addTarget { [weak self] _ in
      self?.stopStream()
      self?.deactivatePlaybackSession()
      return .success
    }
  }

  @objc private func handleInterruption(_ notification: Notification) {
    guard let userInfo = notification.userInfo,
          let rawType = userInfo[AVAudioSessionInterruptionTypeKey] as? UInt,
          let type = AVAudioSession.InterruptionType(rawValue: rawType) else {
      return
    }
    switch type {
    case .began:
      pauseStream(true)
    case .ended:
      let optionsRaw = userInfo[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
      let options = AVAudioSession.InterruptionOptions(rawValue: optionsRaw)
      if options.contains(.shouldResume) {
        try? AVAudioSession.sharedInstance().setActive(true)
        pauseStream(false)
      }
    @unknown default:
      break
    }
  }

  @objc private func handleRouteChange(_ notification: Notification) {
    guard let userInfo = notification.userInfo,
          let rawReason = userInfo[AVAudioSessionRouteChangeReasonKey] as? UInt,
          let reason = AVAudioSession.RouteChangeReason(rawValue: rawReason) else {
      return
    }
    if reason == .oldDeviceUnavailable {
      pauseStream(true)
    }
  }

  @objc private func handleDidEnterBackground() {
    setBackgroundState(true)
    // iOS cannot start background audio pulls without an already foreground-activated session.
    setForegroundEligible(false)
  }

  @objc private func handleWillEnterForeground() {
    setBackgroundState(false)
    setForegroundEligible(true)
  }
}
