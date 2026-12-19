import 'dart:async';

import 'package:audio_ffi/audio_ffi.dart';

import 'models.dart';
import 'task/state_mapper.dart';

/// Entrypoint executed inside the single dedicated `audio_isolates` FRB worker isolate.
///
/// Architectural invariant (locked decision #9): `RustLib.init()` is called ONLY inside this worker
/// isolate before `IsolateSyncServerStateAction`, never on the Flutter UI isolate.
Future<void> audioWorkerEntrypoint(Stream<AudioWorkerCommand> commands, void Function(AudioWorkerEvent event) emit) async {
  var frbInitialized = false;
  var coreInitialized = false;
  Timer? telemetryTimer;

  Future<void> emitCurrentTelemetry() async {
    if (!frbInitialized || !coreInitialized) {
      return;
    }
    try {
      final FfiTelemetrySnapshot snapshot = await getStreamTelemetry();
      emit(TelemetrySnapshotEvent(mapFfiTelemetry(snapshot)));
    } catch (err) {
      emit(WorkerErrorEvent(err.toString()));
    }
  }

  void ensureTelemetryTimerStarted() {
    telemetryTimer ??= Timer.periodic(const Duration(milliseconds: 100), (_) {
      unawaited(emitCurrentTelemetry());
    });
  }

  try {
    await for (final AudioWorkerCommand cmd in commands) {
      try {
        if (!frbInitialized) {
          await RustLib.init();
          frbInitialized = true;
        }

        switch (cmd) {
          case SyncServerStateCommand(:final config):
            final FfiInitResult initResult = await initCoreState(alias: config.alias, port: config.port, isMobileReceiver: config.isMobileReceiver);
            coreInitialized = true;
            emit(WorkerInitializedEvent(localFingerprint: initResult.localFingerprint));
            final List<FfiPeerSummary> peers = await listVerifiedPeers();
            emit(PeersSnapshotEvent(peers: mapFfiPeers(peers), multicastDegradedWarning: initResult.multicastWarning));
            ensureTelemetryTimerStarted();
            await emitCurrentTelemetry();
          case RefreshPeersCommand():
            final List<FfiPeerSummary> peers = await listVerifiedPeers();
            emit(PeersSnapshotEvent(peers: mapFfiPeers(peers)));
          case ProbeManualIpCommand(:final ip, :final port):
            await probeManualPeer(ip: ip, port: port);
            final List<FfiPeerSummary> peers = await listVerifiedPeers();
            emit(PeersSnapshotEvent(peers: mapFfiPeers(peers)));
          case ProbeCidrSubnetCommand(:final cidrOrIp, :final port):
            await probeCidrSubnet(cidrOrIp: cidrOrIp, port: port);
            final List<FfiPeerSummary> peers = await listVerifiedPeers();
            emit(PeersSnapshotEvent(peers: mapFfiPeers(peers)));
          case SetPeerFavoriteCommand(:final fingerprint, :final favorite):
            await setPeerFavorite(fingerprint: fingerprint, favorite: favorite);
            final List<FfiPeerSummary> peers = await listVerifiedPeers();
            emit(PeersSnapshotEvent(peers: mapFfiPeers(peers)));
          case StartSenderStreamCommand(:final peerFingerprint, :final target, :final settings):
            await startSenderStream(peerFingerprint: peerFingerprint, target: toFfiCaptureTarget(target), settings: toFfiAudioSettings(settings));
            await emitCurrentTelemetry();
          case AcceptIncomingStreamCommand(:final settings):
            await acceptIncomingStream(settings: toFfiAudioSettings(settings));
            await emitCurrentTelemetry();
          case PauseStreamCommand(:final paused):
            await pauseStream(paused: paused);
            await emitCurrentTelemetry();
          case StopStreamCommand():
            await stopStream();
            await emitCurrentTelemetry();
          case SetCaptureTargetCommand(:final target):
            await setCaptureTarget(target: toFfiCaptureTarget(target));
          case UpdateAudioSettingsCommand(:final settings):
            await updateAudioSettings(settings: toFfiAudioSettings(settings));
          case SetBackgroundStateCommand(:final background):
            await setReceiverBackgroundState(background: background);
          case SetForegroundEligibleCommand(:final eligible):
            await setReceiverForegroundEligible(eligible: eligible);
          case PollTelemetryCommand():
            await emitCurrentTelemetry();
          case ShutdownWorkerCommand():
            telemetryTimer?.cancel();
            telemetryTimer = null;
            coreInitialized = false;
            await shutdownCore();
            return;
        }
      } catch (err) {
        emit(WorkerErrorEvent(err.toString()));
      }
    }
  } finally {
    telemetryTimer?.cancel();
  }
}
