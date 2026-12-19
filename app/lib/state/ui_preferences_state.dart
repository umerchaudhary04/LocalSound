import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';

/// Saved manual peer IP/port entry displayed in the Manual IP & Favorites modal.
final class ManualIpEntry {
  const ManualIpEntry({required this.ip, required this.port});

  final String ip;
  final int port;

  @override
  bool operator ==(Object other) => identical(this, other) || (other is ManualIpEntry && other.ip == ip && other.port == port);

  @override
  int get hashCode => Object.hash(ip, port);
}

/// UI preferences and navigation state managed in `app/` by Refena while `localsound_core`
/// remains the single source of truth for verified peers and active sessions.
final class UiPreferencesState {
  const UiPreferencesState({
    required this.deviceAlias,
    this.selectedPreset = AudioPresetMode.balanced20ms,
    this.bitrateKbps = 160,
    this.foregroundCeilingMs = 120,
    this.driftMode = DriftControlMode.piResampling,
    this.keepScreenOn = false,
    this.localVolume = 1.0,
    this.captureTarget = const DefaultOutputCaptureTarget(),
    this.favoriteFingerprints = const <String>{},
    this.manualIpHistory = const <ManualIpEntry>[],
    this.activeNavIndex = 0,
    this.diagnosticsExpanded = false,
    this.minimizeToTray = false,
    this.miniBarCollapsed = false,
    this.themeMode = ThemeMode.system,
    this.dismissedAlerts = const <String>{},
  });

  final String deviceAlias;
  final AudioPresetMode selectedPreset;
  final int bitrateKbps;
  final int foregroundCeilingMs;
  final DriftControlMode driftMode;
  final bool keepScreenOn;
  final double localVolume;
  final CaptureTargetConfig captureTarget;
  final Set<String> favoriteFingerprints;
  final List<ManualIpEntry> manualIpHistory;
  final int activeNavIndex;
  final bool diagnosticsExpanded;
  final bool minimizeToTray;
  final bool miniBarCollapsed;
  final ThemeMode themeMode;
  final Set<String> dismissedAlerts;

  AudioSettingsModel toAudioSettingsModel() {
    return AudioSettingsModel(preset: selectedPreset, driftMode: driftMode, bitrateKbps: bitrateKbps, foregroundCeilingMs: foregroundCeilingMs);
  }

  UiPreferencesState copyWith({
    String? deviceAlias,
    AudioPresetMode? selectedPreset,
    int? bitrateKbps,
    int? foregroundCeilingMs,
    DriftControlMode? driftMode,
    bool? keepScreenOn,
    double? localVolume,
    CaptureTargetConfig? captureTarget,
    Set<String>? favoriteFingerprints,
    List<ManualIpEntry>? manualIpHistory,
    int? activeNavIndex,
    bool? diagnosticsExpanded,
    bool? minimizeToTray,
    bool? miniBarCollapsed,
    ThemeMode? themeMode,
    Set<String>? dismissedAlerts,
  }) {
    return UiPreferencesState(
      deviceAlias: deviceAlias ?? this.deviceAlias,
      selectedPreset: selectedPreset ?? this.selectedPreset,
      bitrateKbps: bitrateKbps ?? this.bitrateKbps,
      foregroundCeilingMs: foregroundCeilingMs ?? this.foregroundCeilingMs,
      driftMode: driftMode ?? this.driftMode,
      keepScreenOn: keepScreenOn ?? this.keepScreenOn,
      localVolume: localVolume ?? this.localVolume,
      captureTarget: captureTarget ?? this.captureTarget,
      favoriteFingerprints: favoriteFingerprints ?? this.favoriteFingerprints,
      manualIpHistory: manualIpHistory ?? this.manualIpHistory,
      activeNavIndex: activeNavIndex ?? this.activeNavIndex,
      diagnosticsExpanded: diagnosticsExpanded ?? this.diagnosticsExpanded,
      minimizeToTray: minimizeToTray ?? this.minimizeToTray,
      miniBarCollapsed: miniBarCollapsed ?? this.miniBarCollapsed,
      themeMode: themeMode ?? this.themeMode,
      dismissedAlerts: dismissedAlerts ?? this.dismissedAlerts,
    );
  }
}
