import 'package:refena/refena.dart';

import 'models.dart';
import 'parent_isolate_provider.dart';

/// Synchronizes startup server configuration into `localsound_core` via the dedicated FRB worker
/// isolate (which calls `RustLib.init()` once before executing the sync).
final class IsolateSyncServerStateAction extends AsyncGlobalAction {
  IsolateSyncServerStateAction(this.config);

  final LocalServerConfig config;

  @override
  Future<void> reduce() async {
    final ParentIsolateNotifier notifier = ref.notifier(parentIsolateProvider);
    await notifier.ensureWorkerStarted();
    notifier.sendCommand(SyncServerStateCommand(config));
  }
}

/// Triggers a peer snapshot refresh from `localsound_core`'s canonical `discovery/store.rs`.
final class RefreshPeersAction extends GlobalAction {
  RefreshPeersAction();

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(const RefreshPeersCommand());
  }
}

/// Probes a manual IP target over HTTPS `/api/localsend/v2/register` (no multicast required).
final class ProbeManualIpAction extends GlobalAction {
  ProbeManualIpAction({required this.ip, required this.port});

  final String ip;
  final int port;

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(ProbeManualIpCommand(ip: ip, port: port));
  }
}

/// Probes an IPv4 `/24` LAN subnet via concurrent HTTPS `/register` calls (iOS dev-signing fallback).
final class ProbeCidrAction extends GlobalAction {
  ProbeCidrAction({required this.cidrOrIp, required this.port});

  final String cidrOrIp;
  final int port;

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(ProbeCidrSubnetCommand(cidrOrIp: cidrOrIp, port: port));
  }
}

/// Toggles favorite status of a verified peer in `localsound_core`'s canonical `PeerStore`.
final class ToggleFavoriteAction extends GlobalAction {
  ToggleFavoriteAction({required this.fingerprint, required this.favorite});

  final String fingerprint;
  final bool favorite;

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(SetPeerFavoriteCommand(fingerprint: fingerprint, favorite: favorite));
  }
}

/// Starts a desktop capture -> Opus RTP -> UDP audio stream to [peerFingerprint].
final class StartSenderStreamAction extends GlobalAction {
  StartSenderStreamAction({required this.peerFingerprint, required this.target, required this.settings});

  final String peerFingerprint;
  final CaptureTargetConfig target;
  final AudioSettingsModel settings;

  @override
  void reduce() {
    final ParentIsolateNotifier notifier = ref.notifier(parentIsolateProvider);
    notifier.updateLocalSettingsProjection(settings);
    notifier.sendCommand(StartSenderStreamCommand(peerFingerprint: peerFingerprint, target: target, settings: settings));
  }
}

/// Option A mobile acceptance: marks foreground-eligible and accepts incoming PC audio streams.
final class AcceptIncomingStreamAction extends GlobalAction {
  AcceptIncomingStreamAction({required this.settings});

  final AudioSettingsModel settings;

  @override
  void reduce() {
    final ParentIsolateNotifier notifier = ref.notifier(parentIsolateProvider);
    notifier.updateLocalSettingsProjection(settings);
    notifier.sendCommand(AcceptIncomingStreamCommand(settings: settings));
  }
}

/// Pauses or resumes audio without tearing down the session.
final class PauseStreamAction extends GlobalAction {
  PauseStreamAction({required this.paused});

  final bool paused;

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(PauseStreamCommand(paused: paused));
  }
}

/// Deterministically stops the active stream and notifies the peer.
final class StopStreamAction extends GlobalAction {
  StopStreamAction();

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(const StopStreamCommand());
  }
}

/// Updates live capture source target (`DefaultOutput` vs Windows per-process tree PID).
final class SetCaptureTargetAction extends GlobalAction {
  SetCaptureTargetAction(this.target);

  final CaptureTargetConfig target;

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(SetCaptureTargetCommand(target));
  }
}

/// Updates latency preset, bitrate, jitter ceiling, or `Bit-Perfect 1.0x` bypass mode.
final class UpdateAudioSettingsAction extends GlobalAction {
  UpdateAudioSettingsAction(this.settings);

  final AudioSettingsModel settings;

  @override
  void reduce() {
    final ParentIsolateNotifier notifier = ref.notifier(parentIsolateProvider);
    notifier.updateLocalSettingsProjection(settings);
    notifier.sendCommand(UpdateAudioSettingsCommand(settings));
  }
}

/// Reports mobile foreground/screen-off state so Rust enforces the two-tier jitter ceiling.
final class SetBackgroundStateAction extends GlobalAction {
  SetBackgroundStateAction({required this.background});

  final bool background;

  @override
  void reduce() {
    final ParentIsolateNotifier notifier = ref.notifier(parentIsolateProvider);
    notifier.updateLocalBackgroundProjection(background);
    notifier.sendCommand(SetBackgroundStateCommand(background: background));
  }
}

/// Reports Option A foreground readiness to Rust `AtomicForegroundGate`.
final class SetForegroundEligibleAction extends GlobalAction {
  SetForegroundEligibleAction({required this.eligible});

  final bool eligible;

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(SetForegroundEligibleCommand(eligible: eligible));
  }
}
