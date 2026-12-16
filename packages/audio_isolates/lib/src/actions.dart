import 'package:refena/refena.dart';

import 'models.dart';
import 'parent_isolate_provider.dart';

/// Synchronizes startup server configuration into `localsound_core` via the dedicated FRB worker
/// isolate (which calls `RustLib.init()` once before executing the sync).
final class IsolateSyncServerStateAction extends AsyncGlobalAction {
  const IsolateSyncServerStateAction(this.config);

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
  const RefreshPeersAction();

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(const RefreshPeersCommand());
  }
}

/// Probes a manual IP target over HTTPS `/api/localsend/v2/register` (no multicast required).
final class ProbeManualIpAction extends GlobalAction {
  const ProbeManualIpAction({
    required this.ip,
    required this.port,
  });

  final String ip;
  final int port;

  @override
  void reduce() {
    ref.notifier(parentIsolateProvider).sendCommand(
          ProbeManualIpCommand(ip: ip, port: port),
        );
  }
}
