import 'dart:async';

import 'package:refena/refena.dart';
import 'package:typed_isolates/typed_isolates.dart';

import 'child_isolate.dart';
import 'models.dart';

/// Refena provider managing the single dedicated FRB worker isolate and projecting
/// canonical Rust core state into Dart/Flutter.
final parentIsolateProvider = NotifierProvider<ParentIsolateNotifier, AudioEngineState>(
  (Ref ref) => ParentIsolateNotifier(),
);

final class ParentIsolateNotifier extends Notifier<AudioEngineState> {
  TypedIsolate<AudioWorkerCommand, AudioWorkerEvent>? _worker;
  StreamSubscription<AudioWorkerEvent>? _eventsSub;

  @override
  AudioEngineState init() => const AudioEngineState.initial();

  /// Lazily spawns the single FRB worker isolate and subscribes to its typed event stream.
  Future<void> ensureWorkerStarted() async {
    if (_worker != null) {
      return;
    }
    final TypedIsolate<AudioWorkerCommand, AudioWorkerEvent> worker =
        await TypedIsolate.spawn<AudioWorkerCommand, AudioWorkerEvent>(
      audioWorkerEntrypoint,
      debugName: 'localsound_frb_worker',
    );
    _worker = worker;
    _eventsSub = worker.events.listen(_handleWorkerEvent);
  }

  void sendCommand(AudioWorkerCommand command) {
    final TypedIsolate<AudioWorkerCommand, AudioWorkerEvent>? worker = _worker;
    if (worker == null) {
      throw StateError('Worker isolate is not started; dispatch IsolateSyncServerStateAction first.');
    }
    worker.send(command);
  }

  void _handleWorkerEvent(AudioWorkerEvent event) {
    switch (event) {
      case WorkerInitializedEvent(:final localFingerprint):
        state = state.copyWith(
          initialized: true,
          localFingerprint: localFingerprint,
        );
      case PeersSnapshotEvent(:final peers, :final multicastDegradedWarning):
        state = state.copyWith(
          peers: peers,
          multicastDegradedWarning: multicastDegradedWarning,
        );
      case WorkerErrorEvent(:final message):
        state = state.copyWith(lastError: message);
    }
  }

  @override
  void dispose() {
    unawaited(_eventsSub?.cancel());
    unawaited(_worker?.dispose());
    super.dispose();
  }
}
