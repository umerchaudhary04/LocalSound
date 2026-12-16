import 'package:audio_ffi/audio_ffi.dart';

import 'models.dart';
import 'task/state_mapper.dart';

/// Entrypoint executed inside the single dedicated `audio_isolates` FRB worker isolate.
///
/// Architectural invariant: `RustLib.init()` is called ONLY inside this worker isolate, never on
/// the Flutter UI isolate.
Future<void> audioWorkerEntrypoint(
  Stream<AudioWorkerCommand> commands,
  void Function(AudioWorkerEvent event) emit,
) async {
  var frbInitialized = false;

  await for (final AudioWorkerCommand cmd in commands) {
    try {
      if (!frbInitialized) {
        await RustLib.init();
        frbInitialized = true;
      }

      switch (cmd) {
        case SyncServerStateCommand(:final config):
          final FfiInitResult initResult = await initCoreState(
            alias: config.alias,
            port: config.port,
            isMobileReceiver: config.isMobileReceiver,
          );
          emit(WorkerInitializedEvent(localFingerprint: initResult.localFingerprint));
          final List<FfiPeerSummary> peers = await listVerifiedPeers();
          emit(
            PeersSnapshotEvent(
              peers: mapFfiPeers(peers),
              multicastDegradedWarning: initResult.multicastWarning,
            ),
          );
        case RefreshPeersCommand():
          final List<FfiPeerSummary> peers = await listVerifiedPeers();
          emit(PeersSnapshotEvent(peers: mapFfiPeers(peers)));
        case ProbeManualIpCommand(:final ip, :final port):
          await probeManualPeer(ip: ip, port: port);
          final List<FfiPeerSummary> peers = await listVerifiedPeers();
          emit(PeersSnapshotEvent(peers: mapFfiPeers(peers)));
        case ShutdownWorkerCommand():
          await shutdownCore();
          return;
      }
    } catch (err) {
      emit(WorkerErrorEvent(err.toString()));
    }
  }
}
