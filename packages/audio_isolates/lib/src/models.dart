/// Immutable projection of the Rust `localsound_core` peer entry for Dart isolates & UI.
final class DiscoveredPeerSummary {
  const DiscoveredPeerSummary({
    required this.alias,
    required this.fingerprint,
    required this.ip,
    required this.port,
    required this.isFavorite,
  });

  final String alias;
  final String fingerprint;
  final String ip;
  final int port;
  final bool isFavorite;
}

/// Configuration synced into `localsound_core` before discovery/HTTP startup.
final class LocalServerConfig {
  const LocalServerConfig({
    required this.alias,
    required this.port,
    required this.isMobileReceiver,
  });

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
  const ProbeManualIpCommand({
    required this.ip,
    required this.port,
  });

  final String ip;
  final int port;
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
  const PeersSnapshotEvent({
    required this.peers,
    this.multicastDegradedWarning,
  });

  final List<DiscoveredPeerSummary> peers;
  final String? multicastDegradedWarning;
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
    this.multicastDegradedWarning,
    this.lastError,
  });

  const AudioEngineState.initial()
      : initialized = false,
        localFingerprint = '',
        peers = const <DiscoveredPeerSummary>[],
        multicastDegradedWarning = null,
        lastError = null;

  final bool initialized;
  final String localFingerprint;
  final List<DiscoveredPeerSummary> peers;
  final String? multicastDegradedWarning;
  final String? lastError;

  AudioEngineState copyWith({
    bool? initialized,
    String? localFingerprint,
    List<DiscoveredPeerSummary>? peers,
    String? multicastDegradedWarning,
    String? lastError,
  }) {
    return AudioEngineState(
      initialized: initialized ?? this.initialized,
      localFingerprint: localFingerprint ?? this.localFingerprint,
      peers: peers ?? this.peers,
      multicastDegradedWarning: multicastDegradedWarning ?? this.multicastDegradedWarning,
      lastError: lastError ?? this.lastError,
    );
  }
}
