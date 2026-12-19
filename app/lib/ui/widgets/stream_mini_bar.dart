import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../../i18n/strings.g.dart';
import '../../state/ui_preferences_provider.dart';

/// Persistent collapsible mini-bar keeping stream pause/stop controls reachable across screens.
class StreamMiniBar extends StatelessWidget {
  const StreamMiniBar({required this.telemetry, required this.onOpenHud, super.key});

  final StreamTelemetryModel telemetry;
  final VoidCallback onOpenHud;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final bool collapsed = context.watch(uiPreferencesProvider.select((s) => s.miniBarCollapsed));
    final bool isActive =
        telemetry.status == StreamStatus.connecting || telemetry.status == StreamStatus.streaming || telemetry.status == StreamStatus.paused;
    if (!isActive) {
      return const SizedBox.shrink();
    }

    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool isPaused = telemetry.status == StreamStatus.paused;
    final String peerName = telemetry.peerAlias.isEmpty ? t.hud.targetPeer : telemetry.peerAlias;

    return Semantics(
      container: true,
      child: Material(
        color: scheme.secondaryContainer,
        elevation: 2,
        child: InkWell(
          onTap: onOpenHud,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
            child: Row(
              children: <Widget>[
                Icon(isPaused ? Icons.pause_circle_filled_rounded : Icons.graphic_eq_rounded, color: scheme.onSecondaryContainer),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      Text(
                        peerName,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.titleSmall?.copyWith(color: scheme.onSecondaryContainer),
                      ),
                      if (!collapsed)
                        Text(
                          '${t.hud.bufferMetric(ms: telemetry.bufferMs.round())} · ${t.hud.lossMetric(pct: (telemetry.lossRate * 100).toStringAsFixed(1))}',
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(color: scheme.onSecondaryContainer),
                        ),
                    ],
                  ),
                ),
                ConstrainedBox(
                  constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                  child: IconButton(
                    tooltip: collapsed ? t.hud.title : t.hud.collapseMiniBar,
                    icon: Icon(collapsed ? Icons.expand_less : Icons.expand_more, color: scheme.onSecondaryContainer),
                    onPressed: () => context.ref.global.dispatch(SetMiniBarCollapsedAction(!collapsed)),
                  ),
                ),
                ConstrainedBox(
                  constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                  child: IconButton(
                    tooltip: isPaused ? t.hud.playResume : t.hud.pause,
                    icon: Icon(isPaused ? Icons.play_arrow_rounded : Icons.pause_rounded, color: scheme.onSecondaryContainer),
                    onPressed: () {
                      try {
                        context.ref.global.dispatch(PauseStreamAction(paused: !isPaused));
                      } on StateError {
                        // Safe no-op in tests without worker.
                      }
                    },
                  ),
                ),
                ConstrainedBox(
                  constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                  child: IconButton(
                    tooltip: t.hud.disconnect,
                    icon: Icon(Icons.stop_circle_outlined, color: scheme.error),
                    onPressed: () {
                      try {
                        context.ref.global.dispatch(StopStreamAction());
                      } on StateError {
                        // Safe no-op in tests without worker.
                      }
                    },
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
