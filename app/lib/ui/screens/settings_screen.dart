import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../../i18n/strings.g.dart';
import '../../state/ui_preferences_provider.dart';
import '../../state/ui_preferences_state.dart';

/// Unified Screen 3: Audio & Drift Settings + Expandable Diagnostics Accordion.
class SettingsScreen extends StatelessWidget {
  const SettingsScreen({this.onOpenTroubleshooter, super.key});

  final VoidCallback? onOpenTroubleshooter;

  bool _isDesktopPlatform(TargetPlatform platform) {
    return platform == TargetPlatform.windows || platform == TargetPlatform.macOS || platform == TargetPlatform.linux;
  }

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final UiPreferencesState prefs = context.watch(uiPreferencesProvider);
    final AudioEngineState engine = context.watch(parentIsolateProvider);
    final StreamTelemetryModel telemetry = engine.telemetry;
    final TargetPlatform platform = Theme.of(context).platform;
    final bool isDesktop = _isDesktopPlatform(platform);

    return ListView(
      padding: const EdgeInsets.all(16),
      children: <Widget>[
        Semantics(header: true, child: Text(t.settings.title, style: Theme.of(context).textTheme.headlineSmall)),
        const SizedBox(height: 12),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(t.settings.identityCard, style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 8),
                Row(
                  children: <Widget>[
                    Expanded(
                      child: ListTile(contentPadding: EdgeInsets.zero, title: Text(t.settings.aliasFieldLabel), subtitle: Text(prefs.deviceAlias)),
                    ),
                    ConstrainedBox(
                      constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                      child: IconButton(
                        tooltip: t.settings.rerollAlias,
                        icon: const Icon(Icons.casino_outlined),
                        onPressed: () => context.ref.global.dispatch(RerollDeviceAliasAction()),
                      ),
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
                Text(t.settings.codecCard, style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 8),
                ListTile(contentPadding: EdgeInsets.zero, title: Text(t.settings.sampleRateLabel), subtitle: Text(t.settings.sampleRateValue)),
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(t.settings.frameSizeLabel),
                  subtitle: Text(prefs.selectedPreset == AudioPresetMode.lowLatency10ms ? t.settings.frameSize10ms : t.settings.frameSize20ms),
                ),
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(t.settings.silencePaddingLabel),
                  subtitle: Text(t.settings.silencePaddingActive),
                ),
                const SizedBox(height: 8),
                Text(t.settings.bitrateLabel, style: Theme.of(context).textTheme.labelLarge),
                const SizedBox(height: 8),
                SegmentedButton<int>(
                  segments: const <ButtonSegment<int>>[
                    ButtonSegment<int>(value: 128, label: Text('128 kb/s')),
                    ButtonSegment<int>(value: 160, label: Text('160 kb/s')),
                    ButtonSegment<int>(value: 192, label: Text('192 kb/s')),
                  ],
                  selected: <int>{prefs.bitrateKbps},
                  onSelectionChanged: (Set<int> val) {
                    context.ref.global.dispatch(SetBitrateAction(val.first));
                  },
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
                Text(t.settings.mobileJitterCard, style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 8),
                Text(t.settings.jitterCeilingLabel(ms: prefs.foregroundCeilingMs), style: Theme.of(context).textTheme.titleSmall),
                Slider(
                  key: const Key('jitter_ceiling_slider'),
                  value: prefs.foregroundCeilingMs.toDouble(),
                  min: 60,
                  max: 150,
                  divisions: 9,
                  label: '${prefs.foregroundCeilingMs} ms',
                  onChanged: (double value) => context.ref.global.dispatch(SetJitterCeilingAction(value.round())),
                ),
                Text(t.settings.jitterScreenOffNote, style: Theme.of(context).textTheme.bodySmall),
                const SizedBox(height: 16),
                Text(t.settings.driftModeLabel, style: Theme.of(context).textTheme.labelLarge),
                const SizedBox(height: 8),
                SegmentedButton<DriftControlMode>(
                  key: const Key('drift_mode_segmented'),
                  segments: <ButtonSegment<DriftControlMode>>[
                    ButtonSegment<DriftControlMode>(value: DriftControlMode.piResampling, label: Text(t.settings.driftPiResampling)),
                    ButtonSegment<DriftControlMode>(value: DriftControlMode.bitPerfect1x, label: Text(t.settings.driftBitPerfect)),
                  ],
                  selected: <DriftControlMode>{prefs.driftMode},
                  onSelectionChanged: (Set<DriftControlMode> val) {
                    context.ref.global.dispatch(SetDriftModeAction(val.first));
                  },
                ),
                const SizedBox(height: 8),
                SwitchListTile(
                  key: const Key('keep_screen_on_switch'),
                  contentPadding: EdgeInsets.zero,
                  title: Text(t.settings.keepScreenOn),
                  value: prefs.keepScreenOn,
                  onChanged: (bool val) => context.ref.global.dispatch(SetKeepScreenOnAction(val)),
                ),
              ],
            ),
          ),
        ),
        if (isDesktop) ...<Widget>[
          const SizedBox(height: 12),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Text(t.settings.desktopCard, style: Theme.of(context).textTheme.titleMedium),
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: Text(t.settings.minimizeToTray),
                    value: prefs.minimizeToTray,
                    onChanged: (bool val) => context.ref.global.dispatch(SetMinimizeToTrayAction(val)),
                  ),
                ],
              ),
            ),
          ),
        ],
        const SizedBox(height: 12),
        Card(
          child: ExpansionTile(
            key: const Key('diagnostics_accordion'),
            initiallyExpanded: prefs.diagnosticsExpanded,
            onExpansionChanged: (bool expanded) => context.ref.global.dispatch(SetDiagnosticsExpandedAction(expanded)),
            title: Text(t.settings.diagnosticsTitle),
            subtitle: Text(t.settings.diagnosticsSubtitle),
            children: <Widget>[
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                child: Column(
                  children: <Widget>[
                    _DiagRow(label: t.settings.diagJitter, value: '${telemetry.jitterMs.toStringAsFixed(2)} ms'),
                    _DiagRow(
                      label: t.settings.diagBufferVsTarget,
                      value: '${telemetry.bufferMs.toStringAsFixed(1)} / ${telemetry.targetBufferMs.toStringAsFixed(1)} ms',
                    ),
                    _DiagRow(label: t.settings.diagActiveCeiling, value: '${telemetry.activeCeilingMs} ms'),
                    _DiagRow(label: t.settings.diagDriftPpm, value: '${telemetry.driftPpm.toStringAsFixed(1)} ppm'),
                    _DiagRow(label: t.settings.diagLossRate, value: '${(telemetry.lossRate * 100).toStringAsFixed(2)}%'),
                    _DiagRow(
                      label: t.settings.diagPeakLevels,
                      value: '${(telemetry.peakLeft * 100).round()}% / ${(telemetry.peakRight * 100).round()}%',
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
        if (onOpenTroubleshooter != null) ...<Widget>[
          const SizedBox(height: 12),
          OutlinedButton.icon(onPressed: onOpenTroubleshooter, icon: const Icon(Icons.troubleshoot_rounded), label: Text(t.troubleshooter.title)),
        ],
      ],
    );
  }
}

class _DiagRow extends StatelessWidget {
  const _DiagRow({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: <Widget>[
          Expanded(child: Text(label, style: Theme.of(context).textTheme.bodyMedium)),
          Text(value, style: Theme.of(context).textTheme.labelLarge),
        ],
      ),
    );
  }
}
