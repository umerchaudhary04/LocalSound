import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// Native Android/iOS OS-lifecycle MethodChannel wrapper (`com.localsound/lifecycle`).
///
/// Lives strictly inside `app/` so `packages/audio_isolates` and `packages/typed_isolates` stay
/// pure Dart with zero `package:flutter` imports (locked decision #11).
class LocalSoundLifecycleBridge {
  static const MethodChannel _channel = MethodChannel('com.localsound/lifecycle');

  static bool get _isMobilePlatform => defaultTargetPlatform == TargetPlatform.android || defaultTargetPlatform == TargetPlatform.iOS;

  static Future<void> setForegroundEligible(bool eligible) async {
    if (!_isMobilePlatform) return;
    await _invokeSafely('setForegroundEligible', <String, Object?>{'eligible': eligible});
  }

  static Future<void> setBackgroundState(bool background) async {
    if (!_isMobilePlatform) return;
    await _invokeSafely('setBackgroundState', <String, Object?>{'background': background});
  }

  static Future<void> startForegroundPlayback({required String peerAlias}) async {
    if (!_isMobilePlatform) return;
    await _invokeSafely('startForegroundPlayback', <String, Object?>{'peerAlias': peerAlias});
  }

  static Future<void> stopForegroundPlayback() async {
    if (!_isMobilePlatform) return;
    await _invokeSafely('stopForegroundPlayback');
  }

  static Future<void> setPaused(bool paused) async {
    if (!_isMobilePlatform) return;
    await _invokeSafely('setPaused', <String, Object?>{'paused': paused});
  }

  static Future<void> acquireMulticastLock(bool active) async {
    if (defaultTargetPlatform != TargetPlatform.android) return;
    await _invokeSafely('acquireMulticastLock', <String, Object?>{'active': active});
  }

  static Future<void> showIncomingRequestNotification({required String senderAlias}) async {
    if (defaultTargetPlatform != TargetPlatform.android) return;
    await _invokeSafely('showIncomingRequestNotification', <String, Object?>{'senderAlias': senderAlias});
  }

  static Future<void> reportKeepaliveHeartbeat() async {
    if (defaultTargetPlatform != TargetPlatform.android) return;
    await _invokeSafely('reportKeepaliveHeartbeat');
  }

  static Future<void> setKeepScreenOn(bool enabled) async {
    if (!_isMobilePlatform) return;
    await _invokeSafely('setKeepScreenOn', <String, Object?>{'enabled': enabled});
  }

  static Future<void> _invokeSafely(String method, [Map<String, Object?>? arguments]) async {
    try {
      await _channel.invokeMethod<void>(method, arguments);
    } on MissingPluginException {
      // Safe no-op in widget test harnesses or unsupported desktop embeds.
    }
  }
}
