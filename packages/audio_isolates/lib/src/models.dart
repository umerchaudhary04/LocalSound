/// Peer role advertised during LocalSend v2.2 discovery/registration.
enum DeviceRole { desktop, mobile }

/// Latency/framing preset synchronized between PC Sender and Mobile Receiver.
enum AudioPresetMode { lowLatency10ms, balanced20ms, highStability }

/// Clock-drift adaptation mode (`PiResampling` or `1.0x Bit-Perfect` bypass).
enum DriftControlMode { piResampling, bitPerfect1x }

/// Stream lifecycle state projected from `localsound_core`.
enum StreamStatus { idle, connecting, streaming, paused, stopped, error }

/// PC capture source target (`DefaultOutput` system loopback or Windows 10 19041+ `ProcessTree`).
sealed class CaptureTargetConfig {
  const CaptureTargetConfig();
}

final class DefaultOutputCaptureTarget extends CaptureTargetConfig {
  const DefaultOutputCaptureTarget();
}

final class ProcessTreeCaptureTarget extends CaptureTargetConfig {
  const ProcessTreeCaptureTarget({required this.pid, this.includeTree = true});

  final int pid;
  final bool includeTree;
}

/// User-configurable audio streaming and jitter ceiling settings.
final class AudioSettingsModel {
  const AudioSettingsModel({
    this.preset = AudioPresetMode.balanced20ms,
    this.driftMode = DriftControlMode.piResampling,
    this.bitrateKbps = 160,
    this.foregroundCeilingMs = 120,
  });

  final AudioPresetMode preset;
  final DriftControlMode driftMode;
  final int bitrateKbps;
  final int foregroundCeilingMs;

  AudioSettingsModel copyWith({AudioPresetMode? preset, DriftControlMode? driftMode, int? bitrateKbps, int? foregroundCeilingMs}) {
    return AudioSettingsModel(
      preset: preset ?? this.preset,
      driftMode: driftMode ?? this.driftMode,
      bitrateKbps: bitrateKbps ?? this.bitrateKbps,
      foregroundCeilingMs: foregroundCeilingMs ?? this.foregroundCeilingMs,
    );
  }
}

/// Live sender/receiver stream telemetry snapshot pushed periodically from Rust.
final class StreamTelemetryModel {
  const StreamTelemetryModel({
    this.status = StreamStatus.idle,
    this.peerAlias = '',
    this.bufferMs = 0.0,
    this.targetBufferMs = 0.0,
    this.activeCeilingMs = 120,
    this.jitterMs = 0.0,
    this.lossRate = 0.0,
    this.driftPpm = 0.0,
    this.peakLeft = 0.0,
    this.peakRight = 0.0,
    this.pcMuted = false,
    this.arm64BypassSuspected = false,
    this.targetPidExited = false,
    this.deviceError,
    this.activeDeviceName = '',
    this.pendingIncomingSender,
  });

  const StreamTelemetryModel.idle() : this();

  final StreamStatus status;
  final String peerAlias;
  final double bufferMs;
  final double targetBufferMs;
  final int activeCeilingMs;
  final double jitterMs;
  final double lossRate;
  final double driftPpm;
  final double peakLeft;
  final double peakRight;
  final bool pcMuted;
  final bool arm64BypassSuspected;
  final bool targetPidExited;
  final String? deviceError;
  final String activeDeviceName;
  final String? pendingIncomingSender;
}

/// Immutable projection of the Rust `localsound_core` peer entry for Dart isolates & UI.
final class DiscoveredPeerSummary {
  const DiscoveredPeerSummary({
    required this.alias,
    required this.fingerprint,
    required this.ip,
    required this.port,
    required this.isFavorite,
    this.deviceType = DeviceRole.desktop,
  });

  final String alias;
  final String fingerprint;
  final String ip;
  final int port;
  final bool isFavorite;
  final DeviceRole deviceType;
}

/// Configuration synced into `localsound_core` before discovery/HTTP startup.
final class LocalServerConfig {
  const LocalServerConfig({required this.alias, required this.port, required this.isMobileReceiver});

  final String alias;
  final int port;
  final bool isMobileReceiver;
}

/// Commands dispatched from the Flutter UI isolate to the dedicated `audio_isolates` FRB worker.
sealed class AudioWorkerCommand {
  const AudioWorkerCommand();
}

final class SyncServerStateCommand extends AudioWorkerCommand {
  const SyncServerStateCommand(this.config);

  final LocalServerConfig config;
}

final class RefreshPeersCommand extends AudioWorkerCommand {
  const RefreshPeersCommand();
}

final class ProbeManualIpCommand extends AudioWorkerCommand {
  const ProbeManualIpCommand({required this.ip, required this.port});

  final String ip;
  final int port;
}

final class ProbeCidrSubnetCommand extends AudioWorkerCommand {
  const ProbeCidrSubnetCommand({required this.cidrOrIp, required this.port});

  final String cidrOrIp;
  final int port;
}

final class SetPeerFavoriteCommand extends AudioWorkerCommand {
  const SetPeerFavoriteCommand({required this.fingerprint, required this.favorite});

  final String fingerprint;
  final bool favorite;
}

final class StartSenderStreamCommand extends AudioWorkerCommand {
  const StartSenderStreamCommand({required this.peerFingerprint, required this.target, required this.settings});

  final String peerFingerprint;
  final CaptureTargetConfig target;
  final AudioSettingsModel settings;
}

final class AcceptIncomingStreamCommand extends AudioWorkerCommand {
  const AcceptIncomingStreamCommand({required this.settings});

  final AudioSettingsModel settings;
}

final class PauseStreamCommand extends AudioWorkerCommand {
  const PauseStreamCommand({required this.paused});

  final bool paused;
}

final class StopStreamCommand extends AudioWorkerCommand {
  const StopStreamCommand();
}

final class SetCaptureTargetCommand extends AudioWorkerCommand {
  const SetCaptureTargetCommand(this.target);

  final CaptureTargetConfig target;
}

final class UpdateAudioSettingsCommand extends AudioWorkerCommand {
  const UpdateAudioSettingsCommand(this.settings);

  final AudioSettingsModel settings;
}

final class SetBackgroundStateCommand extends AudioWorkerCommand {
  const SetBackgroundStateCommand({required this.background});

  final bool background;
}

final class SetForegroundEligibleCommand extends AudioWorkerCommand {
  const SetForegroundEligibleCommand({required this.eligible});

  final bool eligible;
}

final class PollTelemetryCommand extends AudioWorkerCommand {
  const PollTelemetryCommand();
}

final class ShutdownWorkerCommand extends AudioWorkerCommand {
  const ShutdownWorkerCommand();
}

/// Events emitted from the `audio_isolates` FRB worker back to the Flutter UI isolate.
sealed class AudioWorkerEvent {
  const AudioWorkerEvent();
}

final class WorkerInitializedEvent extends AudioWorkerEvent {
  const WorkerInitializedEvent({required this.localFingerprint});

  final String localFingerprint;
}

final class PeersSnapshotEvent extends AudioWorkerEvent {
  const PeersSnapshotEvent({required this.peers, this.multicastDegradedWarning});

  final List<DiscoveredPeerSummary> peers;
  final String? multicastDegradedWarning;
}

final class TelemetrySnapshotEvent extends AudioWorkerEvent {
  const TelemetrySnapshotEvent(this.telemetry);

  final StreamTelemetryModel telemetry;
}

final class WorkerErrorEvent extends AudioWorkerEvent {
  const WorkerErrorEvent(this.message);

  final String message;
}

/// Refena-projected state inside `app/`, backed by `packages/core/` as canonical truth.
final class AudioEngineState {
  const AudioEngineState({
    required this.initialized,
    required this.localFingerprint,
    required this.peers,
    required this.settings,
    required this.telemetry,
    required this.backgroundMode,
    this.multicastDegradedWarning,
    this.lastError,
  });

  const AudioEngineState.initial()
    : initialized = false,
      localFingerprint = '',
      peers = const <DiscoveredPeerSummary>[],
      settings = const AudioSettingsModel(),
      telemetry = const StreamTelemetryModel.idle(),
      backgroundMode = false,
      multicastDegradedWarning = null,
      lastError = null;

  final bool initialized;
  final String localFingerprint;
  final List<DiscoveredPeerSummary> peers;
  final AudioSettingsModel settings;
  final StreamTelemetryModel telemetry;
  final bool backgroundMode;
  final String? multicastDegradedWarning;
  final String? lastError;

  AudioEngineState copyWith({
    bool? initialized,
    String? localFingerprint,
    List<DiscoveredPeerSummary>? peers,
    AudioSettingsModel? settings,
    StreamTelemetryModel? telemetry,
    bool? backgroundMode,
    String? multicastDegradedWarning,
    String? lastError,
    bool clearError = false,
  }) {
    return AudioEngineState(
      initialized: initialized ?? this.initialized,
      localFingerprint: localFingerprint ?? this.localFingerprint,
      peers: peers ?? this.peers,
      settings: settings ?? this.settings,
      telemetry: telemetry ?? this.telemetry,
      backgroundMode: backgroundMode ?? this.backgroundMode,
      multicastDegradedWarning: multicastDegradedWarning ?? this.multicastDegradedWarning,
      lastError: clearError ? null : (lastError ?? this.lastError),
    );
  }
}
