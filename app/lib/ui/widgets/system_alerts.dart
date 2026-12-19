import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../../i18n/strings.g.dart';
import '../../state/ui_preferences_provider.dart';
import '../theme/localsound_theme.dart';

/// Opens an inline dialog explaining how to disable exclusive audio control on Windows endpoints.
Future<void> showExclusiveModeDialog(BuildContext context, {VoidCallback? onRetry}) {
  final Translations t = Translations.of(context);
  return showDialog<void>(
    context: context,
    builder: (BuildContext dialogContext) => AlertDialog(
      icon: const Icon(Icons.speaker_phone_outlined),
      title: Text(t.dialogs.exclusiveTitle),
      content: SingleChildScrollView(child: Text(t.dialogs.exclusiveSteps)),
      actions: <Widget>[
        TextButton(onPressed: () => Navigator.of(dialogContext).pop(), child: Text(t.dialogs.close)),
        FilledButton(
          onPressed: () {
            Navigator.of(dialogContext).pop();
            onRetry?.call();
          },
          child: Text(t.dialogs.retry),
        ),
      ],
    ),
  );
}

/// Non-blocking amber HUD warnings and exclusive-mode conflict alerts.
class SystemAlertsColumn extends StatelessWidget {
  const SystemAlertsColumn({required this.telemetry, this.onRepickPid, this.onRetryExclusive, super.key});

  final StreamTelemetryModel telemetry;
  final VoidCallback? onRepickPid;
  final VoidCallback? onRetryExclusive;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final Set<String> dismissed = context.watch(uiPreferencesProvider.select((s) => s.dismissedAlerts));
    final List<Widget> banners = <Widget>[];

    if (telemetry.pcMuted && !dismissed.contains('pcMuted')) {
      banners.add(
        _AmberBanner(
          icon: Icons.volume_off_rounded,
          title: t.alerts.hardwareMuteTitle,
          message: t.alerts.hardwareMuteBody,
          onDismiss: () => context.ref.global.dispatch(DismissAlertAction('pcMuted')),
        ),
      );
    }

    if (telemetry.arm64BypassSuspected && !dismissed.contains('arm64Bypass')) {
      banners.add(
        _AmberBanner(
          icon: Icons.developer_board_outlined,
          title: t.alerts.arm64BypassTitle,
          message: t.alerts.arm64BypassBody,
          onDismiss: () => context.ref.global.dispatch(DismissAlertAction('arm64Bypass')),
        ),
      );
    }

    if (telemetry.targetPidExited && !dismissed.contains('pidExited')) {
      banners.add(
        _AmberBanner(
          icon: Icons.privacy_tip_outlined,
          title: t.alerts.pidExitedTitle,
          message: t.alerts.pidExitedBody,
          actions: <Widget>[
            TextButton(
              onPressed: () => context.ref.global.dispatch(SelectCaptureTargetAction(const DefaultOutputCaptureTarget())),
              child: Text(t.alerts.switchToDefaultOutput),
            ),
            if (onRepickPid != null) TextButton(onPressed: onRepickPid, child: Text(t.alerts.repickApp)),
          ],
          onDismiss: () => context.ref.global.dispatch(DismissAlertAction('pidExited')),
        ),
      );
    }

    if (telemetry.deviceError != null && telemetry.deviceError!.isNotEmpty) {
      banners.add(
        _AmberBanner(
          icon: Icons.error_outline_rounded,
          title: t.alerts.exclusiveConflictTitle,
          message: t.alerts.exclusiveConflictBanner(error: telemetry.deviceError!),
          actions: <Widget>[
            FilledButton.tonal(
              onPressed: () => showExclusiveModeDialog(context, onRetry: onRetryExclusive),
              child: Text(t.alerts.openFixDialog),
            ),
          ],
        ),
      );
    }

    if (banners.isEmpty) {
      return const SizedBox.shrink();
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: banners.map((Widget banner) => Padding(padding: const EdgeInsets.only(bottom: 12), child: banner)).toList(growable: false),
    );
  }
}

class _AmberBanner extends StatelessWidget {
  const _AmberBanner({required this.icon, required this.title, required this.message, this.actions = const <Widget>[], this.onDismiss});

  final IconData icon;
  final String title;
  final String message;
  final List<Widget> actions;
  final VoidCallback? onDismiss;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final LocalSoundStatusColors statusColors = Theme.of(context).extension<LocalSoundStatusColors>() ?? LocalSoundStatusColors.light;

    return Semantics(
      container: true,
      liveRegion: true,
      child: Material(
        color: statusColors.amberContainer,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(14),
          side: BorderSide(color: statusColors.amberBorder, width: 1.5),
        ),
        child: Padding(
          padding: const EdgeInsets.all(14),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Icon(icon, color: statusColors.onAmberContainer, size: 24),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      title,
                      style: Theme.of(context).textTheme.titleSmall?.copyWith(color: statusColors.onAmberContainer, fontWeight: FontWeight.w700),
                    ),
                    const SizedBox(height: 4),
                    Text(message, style: Theme.of(context).textTheme.bodyMedium?.copyWith(color: statusColors.onAmberContainer)),
                    if (actions.isNotEmpty) ...<Widget>[const SizedBox(height: 8), Wrap(spacing: 8, runSpacing: 4, children: actions)],
                  ],
                ),
              ),
              if (onDismiss != null)
                ConstrainedBox(
                  constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                  child: IconButton(
                    tooltip: t.alerts.dismiss,
                    icon: Icon(Icons.close, color: statusColors.onAmberContainer),
                    onPressed: onDismiss,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
