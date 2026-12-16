import 'package:audio_ffi/audio_ffi.dart';

import '../models.dart';

/// Pure task helper converting FRB peer snapshots into UI-friendly immutable models.
///
/// Architectural invariant: files inside `lib/src/task/` must NEVER spawn isolates.
List<DiscoveredPeerSummary> mapFfiPeers(List<FfiPeerSummary> raw) {
  return raw
      .map(
        (FfiPeerSummary item) => DiscoveredPeerSummary(
          alias: item.alias,
          fingerprint: item.fingerprint,
          ip: item.ip,
          port: item.port,
          isFavorite: item.isFavorite,
        ),
      )
      .toList(growable: false);
}
