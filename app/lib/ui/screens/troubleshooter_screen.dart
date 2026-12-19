import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../../i18n/strings.g.dart';
import '../theme/localsound_theme.dart';
import '../widgets/manual_ip_dialog.dart';

/// Unified Screen 4: Guided 6-step LAN Troubleshooter + Desktop Firewall & Mobile Permission Badges.
class TroubleshooterScreen extends StatelessWidget {
  const TroubleshooterScreen({super.key});

  bool _isDesktopPlatform(TargetPlatform platform) {
    return platform == TargetPlatform.windows || platform == TargetPlatform.macOS || platform == TargetPlatform.linux;
  }

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final AudioEngineState engine = context.watch(parentIsolateProvider);
    final TargetPlatform platform = Theme.of(context).platform;
    final bool isDesktop = _isDesktopPlatform(platform);
    final bool multicastDegraded = engine.multicastDegradedWarning != null;

    final List<({String title, String body, IconData icon})> steps = <({String title, String body, IconData icon})>[
      (title: t.troubleshooter.step1Title, body: t.troubleshooter.step1Body, icon: Icons.wifi_lock_rounded),
      (title: t.troubleshooter.step2Title, body: t.troubleshooter.step2Body, icon: Icons.router_outlined),
      (title: t.troubleshooter.step3Title, body: t.troubleshooter.step3Body, icon: Icons.security_rounded),
      (title: t.troubleshooter.step4Title, body: t.troubleshooter.step4Body, icon: Icons.network_check_rounded),
      (title: t.troubleshooter.step5Title, body: t.troubleshooter.step5Body, icon: Icons.vpn_lock_outlined),
      (title: t.troubleshooter.step6Title, body: t.troubleshooter.step6Body, icon: Icons.edit_location_alt_outlined),
    ];

    return ListView(
      padding: const EdgeInsets.all(16),
      children: <Widget>[
        Semantics(header: true, child: Text(t.troubleshooter.title, style: Theme.of(context).textTheme.headlineSmall)),
        const SizedBox(height: 12),
        if (isDesktop)
          Card(
            child: ListTile(
              contentPadding: const EdgeInsets.all(16),
              leading: const Icon(Icons.shield_outlined, size: 30),
              title: Text(t.troubleshooter.desktopCardTitle),
              subtitle: Padding(padding: const EdgeInsets.only(top: 6), child: Text(t.troubleshooter.desktopCardBody)),
            ),
          )
        else
          _MobilePermissionsCard(multicastDegraded: multicastDegraded, coreInitialized: engine.initialized),
        const SizedBox(height: 16),
        Text(t.troubleshooter.checklistTitle, style: Theme.of(context).textTheme.titleMedium),
        const SizedBox(height: 8),
        ...steps.map(
          (({String title, String body, IconData icon}) step) => Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Card(
              child: ListTile(
                contentPadding: const EdgeInsets.all(14),
                leading: Icon(step.icon),
                title: Text(step.title, style: Theme.of(context).textTheme.titleSmall),
                subtitle: Padding(padding: const EdgeInsets.only(top: 4), child: Text(step.body)),
              ),
            ),
          ),
        ),
        const SizedBox(height: 8),
        FilledButton.icon(
          onPressed: () => showManualIpAndFavoritesDialog(context),
          icon: const Icon(Icons.add_link_rounded),
          label: Text(t.troubleshooter.openManualIp),
        ),
      ],
    );
  }
}

class _MobilePermissionsCard extends StatelessWidget {
  const _MobilePermissionsCard({required this.multicastDegraded, required this.coreInitialized});

  final bool multicastDegraded;
  final bool coreInitialized;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final LocalSoundStatusColors statusColors = Theme.of(context).extension<LocalSoundStatusColors>() ?? LocalSoundStatusColors.light;

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Text(t.troubleshooter.mobilePermissionsTitle, style: Theme.of(context).textTheme.titleMedium),
            const SizedBox(height: 10),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: <Widget>[
                _PermissionChip(
                  label: t.troubleshooter.permLocalNetwork,
                  statusText: coreInitialized ? t.troubleshooter.statusReady : t.troubleshooter.statusRequired,
                  healthy: coreInitialized,
                  colors: statusColors,
                ),
                _PermissionChip(
                  label: t.troubleshooter.permMulticast,
                  statusText: multicastDegraded ? t.troubleshooter.statusFallback : t.troubleshooter.statusReady,
                  healthy: !multicastDegraded,
                  colors: statusColors,
                ),
                _PermissionChip(
                  label: t.troubleshooter.permNotifications,
                  statusText: t.troubleshooter.statusReady,
                  healthy: true,
                  colors: statusColors,
                ),
                _PermissionChip(label: t.troubleshooter.permBattery, statusText: t.troubleshooter.statusReady, healthy: true, colors: statusColors),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _PermissionChip extends StatelessWidget {
  const _PermissionChip({required this.label, required this.statusText, required this.healthy, required this.colors});

  final String label;
  final String statusText;
  final bool healthy;
  final LocalSoundStatusColors colors;

  @override
  Widget build(BuildContext context) {
    final Color bg = healthy ? colors.healthyContainer : colors.amberContainer;
    final Color fg = healthy ? colors.onHealthyContainer : colors.onAmberContainer;
    return Chip(
      backgroundColor: bg,
      avatar: Icon(healthy ? Icons.check_circle_outline_rounded : Icons.warning_amber_rounded, size: 18, color: fg),
      label: Text('$label: $statusText', style: TextStyle(color: fg)),
    );
  }
}
