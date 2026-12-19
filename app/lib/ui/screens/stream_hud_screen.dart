import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../../i18n/strings.g.dart';
import '../../state/ui_preferences_provider.dart';
import '../../state/ui_preferences_state.dart';
import '../theme/localsound_theme.dart';
import '../widgets/manual_ip_dialog.dart';
import '../widgets/stereo_level_meter.dart';
import '../widgets/system_alerts.dart';

/// Unified Screen 2: Active Stream HUD (PC Sender meters/source picker + Mobile Receiver controls).
class StreamHudScreen extends StatelessWidget {
  const StreamHudScreen({required this.onCollapseToRadar, super.key});

  final VoidCallback onCollapseToRadar;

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
    final StreamTelemetryModel telemetry = engine.telemetry;
    final bool isPaused = telemetry.status == StreamStatus.paused;
    final bool isStreamingOrPaused =
        telemetry.status == StreamStatus.streaming || telemetry.status == StreamStatus.paused || telemetry.status == StreamStatus.connecting;

    return ListView(
      padding: const EdgeInsets.all(16),
      children: <Widget>[
        Wrap(
          spacing: 8,
          runSpacing: 8,
          alignment: WrapAlignment.spaceBetween,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            Semantics(header: true, child: Text(t.hud.title, style: Theme.of(context).textTheme.headlineSmall)),
            if (isStreamingOrPaused)
              OutlinedButton.icon(
                onPressed: onCollapseToRadar,
                icon: const Icon(Icons.picture_in_picture_alt_rounded),
                label: Text(t.hud.collapseMiniBar),
              ),
          ],
        ),
        const SizedBox(height: 12),
        SystemAlertsColumn(telemetry: telemetry, onRepickPid: () => showPidPickerDialog(context)),
        _PresetSwitchCard(selectedPreset: prefs.selectedPreset),
        const SizedBox(height: 12),
        if (isDesktop)
          _PcSenderHudSection(telemetry: telemetry, captureTarget: prefs.captureTarget, isPaused: isPaused, isStreamingOrPaused: isStreamingOrPaused)
        else
          _MobileReceiverHudSection(
            telemetry: telemetry,
            localVolume: prefs.localVolume,
            settings: prefs.toAudioSettingsModel(),
            isPaused: isPaused,
            isStreamingOrPaused: isStreamingOrPaused,
          ),
      ],
    );
  }
}

class _PresetSwitchCard extends StatelessWidget {
  const _PresetSwitchCard({required this.selectedPreset});

  final AudioPresetMode selectedPreset;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Text(t.hud.presetLabel, style: Theme.of(context).textTheme.titleSmall),
            const SizedBox(height: 10),
            SegmentedButton<AudioPresetMode>(
              segments: <ButtonSegment<AudioPresetMode>>[
                ButtonSegment<AudioPresetMode>(value: AudioPresetMode.lowLatency10ms, label: Text(t.hud.presetLowLatency)),
                ButtonSegment<AudioPresetMode>(value: AudioPresetMode.balanced20ms, label: Text(t.hud.presetBalanced)),
                ButtonSegment<AudioPresetMode>(value: AudioPresetMode.highStability, label: Text(t.hud.presetHighStability)),
              ],
              selected: <AudioPresetMode>{selectedPreset},
              onSelectionChanged: (Set<AudioPresetMode> next) {
                context.ref.global.dispatch(SetAudioPresetAction(next.first));
              },
            ),
          ],
        ),
      ),
    );
  }
}

class _PcSenderHudSection extends StatelessWidget {
  const _PcSenderHudSection({required this.telemetry, required this.captureTarget, required this.isPaused, required this.isStreamingOrPaused});

  final StreamTelemetryModel telemetry;
  final CaptureTargetConfig captureTarget;
  final bool isPaused;
  final bool isStreamingOrPaused;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool isPerProcess = captureTarget is ProcessTreeCaptureTarget;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Card(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  alignment: WrapAlignment.spaceBetween,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: <Widget>[
                    Chip(
                      avatar: const Icon(Icons.smartphone_rounded, size: 18),
                      label: Text('${t.hud.targetPeer}: ${telemetry.peerAlias.isEmpty ? t.hud.idleTitle : telemetry.peerAlias}'),
                    ),
                    Chip(label: Text(telemetry.status.name.toUpperCase())),
                  ],
                ),
                const SizedBox(height: 16),
                StereoLevelMeter(label: t.hud.stereoMeterLabel, peakLeft: telemetry.peakLeft, peakRight: telemetry.peakRight),
                const SizedBox(height: 16),
                Wrap(
                  spacing: 12,
                  runSpacing: 8,
                  children: <Widget>[
                    FilledButton.tonalIcon(
                      onPressed: isStreamingOrPaused
                          ? () {
                              try {
                                context.ref.global.dispatch(PauseStreamAction(paused: !isPaused));
                              } on StateError {
                                // Safe no-op without booted worker.
                              }
                            }
                          : null,
                      icon: Icon(isPaused ? Icons.play_arrow_rounded : Icons.pause_rounded),
                      label: Text(isPaused ? t.hud.playResume : t.hud.pause),
                    ),
                    FilledButton.icon(
                      style: FilledButton.styleFrom(backgroundColor: scheme.error, foregroundColor: scheme.onError),
                      onPressed: isStreamingOrPaused
                          ? () {
                              try {
                                context.ref.global.dispatch(StopStreamAction());
                              } on StateError {
                                // Safe no-op without booted worker.
                              }
                            }
                          : null,
                      icon: const Icon(Icons.stop_circle_outlined),
                      label: Text(t.hud.disconnect),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(t.hud.sourcePickerTitle, style: Theme.of(context).textTheme.titleSmall),
                const SizedBox(height: 8),
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: Icon(!isPerProcess ? Icons.radio_button_checked : Icons.radio_button_unchecked),
                  title: Text(t.hud.sourceDefaultOutput),
                  onTap: () => context.ref.global.dispatch(SelectCaptureTargetAction(const DefaultOutputCaptureTarget())),
                ),
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  leading: Icon(isPerProcess ? Icons.radio_button_checked : Icons.radio_button_unchecked),
                  title: Text(t.hud.sourcePerProcess),
                  subtitle: isPerProcess ? Text(t.hud.activePidLabel(pid: (captureTarget as ProcessTreeCaptureTarget).pid)) : null,
                  onTap: () => showPidPickerDialog(context),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _MobileReceiverHudSection extends StatelessWidget {
  const _MobileReceiverHudSection({
    required this.telemetry,
    required this.localVolume,
    required this.settings,
    required this.isPaused,
    required this.isStreamingOrPaused,
  });

  final StreamTelemetryModel telemetry;
  final double localVolume;
  final AudioSettingsModel settings;
  final bool isPaused;
  final bool isStreamingOrPaused;

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final LocalSoundStatusColors statusColors = Theme.of(context).extension<LocalSoundStatusColors>() ?? LocalSoundStatusColors.light;

    return Card(
      child: Padding(
        padding: const EdgeInsets.all(18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Wrap(
              spacing: 8,
              runSpacing: 8,
              alignment: WrapAlignment.spaceBetween,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: <Widget>[
                Text(telemetry.peerAlias.isEmpty ? t.hud.idleTitle : telemetry.peerAlias, style: Theme.of(context).textTheme.titleLarge),
                if (telemetry.pcMuted)
                  Chip(
                    avatar: Icon(Icons.volume_off_rounded, size: 18, color: statusColors.onAmberContainer),
                    backgroundColor: statusColors.amberContainer,
                    label: Text(t.hud.hostMuteBadge, style: TextStyle(color: statusColors.onAmberContainer)),
                  ),
              ],
            ),
            const SizedBox(height: 12),
            Semantics(
              container: true,
              child: Chip(
                avatar: const Icon(Icons.speed_rounded, size: 18),
                label: Text(
                  '${t.hud.bufferMetric(ms: telemetry.bufferMs.round())} · '
                  '${t.hud.lossMetric(pct: (telemetry.lossRate * 100).toStringAsFixed(1))} · '
                  '${t.hud.ceilingMetric(ms: telemetry.activeCeilingMs)}',
                ),
              ),
            ),
            const SizedBox(height: 18),
            Wrap(
              spacing: 12,
              runSpacing: 8,
              alignment: WrapAlignment.center,
              children: <Widget>[
                if (!isStreamingOrPaused)
                  FilledButton.icon(
                    onPressed: () {
                      try {
                        context.ref.global.dispatch(AcceptIncomingStreamAction(settings: settings));
                      } on StateError {
                        // Safe no-op without booted worker.
                      }
                    },
                    icon: const Icon(Icons.play_circle_outline_rounded),
                    label: Text(t.hud.acceptReady),
                  )
                else ...<Widget>[
                  FilledButton.icon(
                    onPressed: () {
                      try {
                        context.ref.global.dispatch(PauseStreamAction(paused: !isPaused));
                      } on StateError {
                        // Safe no-op without booted worker.
                      }
                    },
                    icon: Icon(isPaused ? Icons.play_arrow_rounded : Icons.pause_rounded),
                    label: Text(isPaused ? t.hud.playResume : t.hud.pause),
                  ),
                  FilledButton.tonalIcon(
                    style: FilledButton.styleFrom(backgroundColor: scheme.errorContainer, foregroundColor: scheme.onErrorContainer),
                    onPressed: () {
                      try {
                        context.ref.global.dispatch(StopStreamAction());
                      } on StateError {
                        // Safe no-op without booted worker.
                      }
                    },
                    icon: const Icon(Icons.stop_circle_outlined),
                    label: Text(t.hud.disconnect),
                  ),
                ],
              ],
            ),
            const SizedBox(height: 18),
            Text('${t.hud.localVolume} (${(localVolume * 100).round()}%)', style: Theme.of(context).textTheme.titleSmall),
            Slider(value: localVolume, onChanged: (double value) => context.ref.global.dispatch(SetLocalVolumeAction(value))),
          ],
        ),
      ),
    );
  }
}
