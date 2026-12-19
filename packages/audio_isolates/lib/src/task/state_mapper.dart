import 'package:audio_ffi/audio_ffi.dart';

import '../models.dart';

/// Pure task helpers converting FRB v2 structs/enums into UI-friendly immutable Dart models.
///
/// Architectural invariant: files inside `lib/src/task/` must NEVER spawn isolates or import Flutter.
List<DiscoveredPeerSummary> mapFfiPeers(List<FfiPeerSummary> raw) {
  return raw
      .map(
        (FfiPeerSummary item) => DiscoveredPeerSummary(
          alias: item.alias,
          fingerprint: item.fingerprint,
          ip: item.ip,
          port: item.port,
          isFavorite: item.isFavorite,
          deviceType: switch (item.deviceType) {
            FfiDeviceType.desktop => DeviceRole.desktop,
            FfiDeviceType.mobile => DeviceRole.mobile,
          },
        ),
      )
      .toList(growable: false);
}

FfiAudioSettings toFfiAudioSettings(AudioSettingsModel model) {
  return FfiAudioSettings(
    preset: switch (model.preset) {
      AudioPresetMode.lowLatency10ms => FfiAudioPreset.lowLatency10Ms,
      AudioPresetMode.balanced20ms => FfiAudioPreset.balanced20Ms,
      AudioPresetMode.highStability => FfiAudioPreset.highStability,
    },
    driftMode: switch (model.driftMode) {
      DriftControlMode.piResampling => FfiDriftMode.piResampling,
      DriftControlMode.bitPerfect1x => FfiDriftMode.bitPerfect1X,
    },
    bitrateKbps: model.bitrateKbps,
    foregroundCeilingMs: model.foregroundCeilingMs,
  );
}

FfiCaptureTarget toFfiCaptureTarget(CaptureTargetConfig target) {
  return switch (target) {
    DefaultOutputCaptureTarget() => const FfiCaptureTarget(includeTree: true),
    ProcessTreeCaptureTarget(:final pid, :final includeTree) => FfiCaptureTarget(processPid: pid, includeTree: includeTree),
  };
}

StreamTelemetryModel mapFfiTelemetry(FfiTelemetrySnapshot raw) {
  return StreamTelemetryModel(
    status: switch (raw.status) {
      FfiStreamStatus.idle => StreamStatus.idle,
      FfiStreamStatus.connecting => StreamStatus.connecting,
      FfiStreamStatus.streaming => StreamStatus.streaming,
      FfiStreamStatus.paused => StreamStatus.paused,
      FfiStreamStatus.stopped => StreamStatus.stopped,
      FfiStreamStatus.error => StreamStatus.error,
    },
    peerAlias: raw.peerAlias,
    bufferMs: raw.bufferMs,
    targetBufferMs: raw.targetBufferMs,
    activeCeilingMs: raw.activeCeilingMs,
    jitterMs: raw.jitterMs,
    lossRate: raw.lossRate,
    driftPpm: raw.driftPpm,
    peakLeft: raw.peakLeft,
    peakRight: raw.peakRight,
    pcMuted: raw.pcMuted,
    arm64BypassSuspected: raw.arm64BypassSuspected,
    targetPidExited: raw.targetPidExited,
    deviceError: raw.deviceError,
    activeDeviceName: raw.activeDeviceName,
    pendingIncomingSender: raw.pendingIncomingSender,
  );
}
