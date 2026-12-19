import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../../i18n/strings.g.dart';
import '../../state/ui_preferences_provider.dart';
import '../../state/ui_preferences_state.dart';
import '../theme/localsound_theme.dart';
import '../widgets/manual_ip_dialog.dart';
import '../widgets/system_alerts.dart';

/// Unified Screen 1: Discovery Radar (PC Sender & Mobile Receiver roles).
class DiscoveryRadarScreen extends StatelessWidget {
  const DiscoveryRadarScreen({required this.onNavigateToHud, super.key});

  final VoidCallback onNavigateToHud;

  bool _isDesktopPlatform(TargetPlatform platform) {
    return platform == TargetPlatform.windows || platform == TargetPlatform.macOS || platform == TargetPlatform.linux;
  }

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final AudioEngineState engine = context.watch(parentIsolateProvider);
    final UiPreferencesState prefs = context.watch(uiPreferencesProvider);
    final TargetPlatform platform = Theme.of(context).platform;
    final bool isDesktop = _isDesktopPlatform(platform);

    final List<DiscoveredPeerSummary> sortedPeers = List<DiscoveredPeerSummary>.of(engine.peers)
      ..sort((DiscoveredPeerSummary a, DiscoveredPeerSummary b) {
        final bool aFav = a.isFavorite || prefs.favoriteFingerprints.contains(a.fingerprint);
        final bool bFav = b.isFavorite || prefs.favoriteFingerprints.contains(b.fingerprint);
        if (aFav != bFav) {
          return aFav ? -1 : 1;
        }
        return a.alias.compareTo(b.alias);
      });

    return RefreshIndicator(
      onRefresh: () async {
        try {
          context.ref.global.dispatch(RefreshPeersAction());
        } on StateError {
          // Worker not booted yet in test harness.
        }
      },
      child: ListView(
        padding: const EdgeInsets.all(16),
        physics: const AlwaysScrollableScrollPhysics(),
        children: <Widget>[
          if (isDesktop)
            _PcSenderHeaderCard(telemetry: engine.telemetry)
          else
            _MobileReadyHeaderCard(alias: prefs.deviceAlias, localFingerprint: engine.localFingerprint),
          const SizedBox(height: 12),
          SystemAlertsColumn(telemetry: engine.telemetry, onRepickPid: () => showPidPickerDialog(context)),
          if (engine.multicastDegradedWarning != null) ...<Widget>[
            _MulticastFallbackCard(warning: engine.multicastDegradedWarning!),
            const SizedBox(height: 12),
          ],
          Wrap(
            spacing: 8,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            alignment: WrapAlignment.spaceBetween,
            children: <Widget>[
              Semantics(header: true, child: Text(t.radar.discoveredPeersTitle, style: Theme.of(context).textTheme.titleMedium)),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: <Widget>[
                  OutlinedButton.icon(
                    onPressed: () => showCidrScanDialog(context),
                    icon: const Icon(Icons.radar_rounded),
                    label: Text(t.radar.cidrScanAction),
                  ),
                  FilledButton.icon(
                    key: const Key('open_manual_ip_btn'),
                    onPressed: () => showManualIpAndFavoritesDialog(context),
                    icon: const Icon(Icons.add_rounded),
                    label: Text(t.radar.manualIpAction),
                  ),
                ],
              ),
            ],
          ),
          const SizedBox(height: 12),
          if (sortedPeers.isEmpty)
            _EmptyRadarCard(onManualIp: () => showManualIpAndFavoritesDialog(context), onScanCidr: () => showCidrScanDialog(context))
          else
            ...sortedPeers.map(
              (DiscoveredPeerSummary peer) => Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: _PeerDiscoveryCard(
                  peer: peer,
                  isDesktopSender: isDesktop,
                  isFavorite: peer.isFavorite || prefs.favoriteFingerprints.contains(peer.fingerprint),
                  onConnect: () {
                    try {
                      if (isDesktop) {
                        context.ref.global.dispatch(
                          StartSenderStreamAction(
                            peerFingerprint: peer.fingerprint,
                            target: prefs.captureTarget,
                            settings: prefs.toAudioSettingsModel(),
                          ),
                        );
                      } else {
                        context.ref.global.dispatch(AcceptIncomingStreamAction(settings: prefs.toAudioSettingsModel()));
                      }
                    } on StateError {
                      // Safe fallback when worker isn't initialized in widget tests.
                    }
                    onNavigateToHud();
                  },
                  onToggleFavorite: (bool nextFav) {
                    context.ref.global.dispatch(ToggleFavoritePreferenceAction(fingerprint: peer.fingerprint, favorite: nextFav));
                  },
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _PcSenderHeaderCard extends StatelessWidget {
  const _PcSenderHeaderCard({required this.telemetry});

  final StreamTelemetryModel telemetry;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final LocalSoundStatusColors statusColors = Theme.of(context).extension<LocalSoundStatusColors>() ?? LocalSoundStatusColors.light;

    final String deviceLabel = telemetry.activeDeviceName.isEmpty ? t.radar.defaultSystemOutput : telemetry.activeDeviceName;
    final bool hasAlert = telemetry.pcMuted || telemetry.arm64BypassSuspected || telemetry.deviceError != null;

    final String healthLabel = telemetry.deviceError != null
        ? t.radar.captureHealthConflict
        : telemetry.arm64BypassSuspected
        ? t.radar.captureHealthBypass
        : telemetry.pcMuted
        ? t.radar.captureHealthMuted
        : t.radar.captureHealthHealthy;

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Wrap(
          spacing: 12,
          runSpacing: 12,
          alignment: WrapAlignment.spaceBetween,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            Row(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                const Icon(Icons.speaker_group_outlined, size: 28),
                const SizedBox(width: 12),
                Flexible(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(t.radar.pcHeaderTitle, style: Theme.of(context).textTheme.labelMedium),
                      Text(deviceLabel, style: Theme.of(context).textTheme.titleMedium),
                    ],
                  ),
                ),
              ],
            ),
            Chip(
              avatar: Icon(
                hasAlert ? Icons.warning_amber_rounded : Icons.check_circle_outline_rounded,
                size: 18,
                color: hasAlert ? statusColors.onAmberContainer : statusColors.onHealthyContainer,
              ),
              backgroundColor: hasAlert ? statusColors.amberContainer : statusColors.healthyContainer,
              label: Text(healthLabel, style: TextStyle(color: hasAlert ? statusColors.onAmberContainer : statusColors.onHealthyContainer)),
            ),
          ],
        ),
      ),
    );
  }
}

class _MobileReadyHeaderCard extends StatelessWidget {
  const _MobileReadyHeaderCard({required this.alias, required this.localFingerprint});

  final String alias;
  final String localFingerprint;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final LocalSoundStatusColors statusColors = Theme.of(context).extension<LocalSoundStatusColors>() ?? LocalSoundStatusColors.light;
    final String fpDisplay = localFingerprint.isEmpty
        ? 'Pending...'
        : (localFingerprint.length > 16 ? '${localFingerprint.substring(0, 16)}...' : localFingerprint);

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Wrap(
              spacing: 8,
              runSpacing: 8,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: <Widget>[
                Chip(
                  avatar: Icon(Icons.hearing_rounded, size: 18, color: statusColors.onHealthyContainer),
                  backgroundColor: statusColors.healthyContainer,
                  label: Text(
                    t.radar.mobileReadyBadge,
                    style: TextStyle(color: statusColors.onHealthyContainer, fontWeight: FontWeight.w600),
                  ),
                ),
                Chip(avatar: const Icon(Icons.smartphone_rounded, size: 18), label: Text(alias)),
              ],
            ),
            const SizedBox(height: 10),
            ActionChip(
              avatar: const Icon(Icons.verified_user_outlined, size: 18),
              label: Text('${t.radar.fingerprintLabel}: $fpDisplay'),
              backgroundColor: scheme.surfaceContainerLow,
              onPressed: localFingerprint.isEmpty
                  ? null
                  : () {
                      Clipboard.setData(ClipboardData(text: localFingerprint));
                    },
            ),
          ],
        ),
      ),
    );
  }
}

class _MulticastFallbackCard extends StatelessWidget {
  const _MulticastFallbackCard({required this.warning});

  final String warning;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final LocalSoundStatusColors statusColors = Theme.of(context).extension<LocalSoundStatusColors>() ?? LocalSoundStatusColors.light;

    return Material(
      color: statusColors.amberContainer,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: BorderSide(color: statusColors.amberBorder),
      ),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Row(
          children: <Widget>[
            Icon(Icons.wifi_find_rounded, color: statusColors.onAmberContainer),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                t.app.multicastFallbackBanner(reason: warning),
                style: TextStyle(color: statusColors.onAmberContainer),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _EmptyRadarCard extends StatelessWidget {
  const _EmptyRadarCard({required this.onManualIp, required this.onScanCidr});

  final VoidCallback onManualIp;
  final VoidCallback onScanCidr;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          children: <Widget>[
            const Icon(Icons.radar_rounded, size: 44),
            const SizedBox(height: 12),
            Text(t.radar.noPeersEmpty, textAlign: TextAlign.center),
            const SizedBox(height: 16),
            Wrap(
              spacing: 12,
              runSpacing: 8,
              alignment: WrapAlignment.center,
              children: <Widget>[
                OutlinedButton.icon(onPressed: onScanCidr, icon: const Icon(Icons.lan_outlined), label: Text(t.radar.cidrScanAction)),
                FilledButton.icon(onPressed: onManualIp, icon: const Icon(Icons.add_rounded), label: Text(t.radar.manualIpAction)),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _PeerDiscoveryCard extends StatelessWidget {
  const _PeerDiscoveryCard({
    required this.peer,
    required this.isDesktopSender,
    required this.isFavorite,
    required this.onConnect,
    required this.onToggleFavorite,
  });

  final DiscoveredPeerSummary peer;
  final bool isDesktopSender;
  final bool isFavorite;
  final VoidCallback onConnect;
  final ValueChanged<bool> onToggleFavorite;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final IconData roleIcon = peer.deviceType == DeviceRole.mobile ? Icons.smartphone_rounded : Icons.computer_rounded;
    final String shortFp = peer.fingerprint.length > 10 ? peer.fingerprint.substring(0, 10) : peer.fingerprint;

    return Card(
      child: InkWell(
        borderRadius: BorderRadius.circular(16),
        onTap: onConnect,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
          child: Row(
            children: <Widget>[
              Icon(roleIcon, size: 30),
              const SizedBox(width: 14),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(peer.alias, style: Theme.of(context).textTheme.titleMedium),
                    const SizedBox(height: 2),
                    Text('${peer.ip}:${peer.port} · #$shortFp', style: Theme.of(context).textTheme.bodySmall),
                    const SizedBox(height: 4),
                    Text(
                      isDesktopSender ? t.radar.tapToCast : t.radar.tapToReady,
                      style: Theme.of(context).textTheme.labelMedium?.copyWith(color: Theme.of(context).colorScheme.primary),
                    ),
                  ],
                ),
              ),
              ConstrainedBox(
                constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                child: IconButton(
                  tooltip: t.radar.favoriteTooltip,
                  icon: Icon(isFavorite ? Icons.star_rounded : Icons.star_border_rounded),
                  onPressed: () => onToggleFavorite(!isFavorite),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
