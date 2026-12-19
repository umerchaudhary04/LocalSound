import 'dart:async';

import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../lifecycle_bridge.dart';
import 'alias_generator.dart';
import 'ui_preferences_state.dart';

/// Refena UI preferences and navigation state provider.
final uiPreferencesProvider = NotifierProvider<UiPreferencesNotifier, UiPreferencesState>((Ref ref) => UiPreferencesNotifier());

final class UiPreferencesNotifier extends Notifier<UiPreferencesState> {
  @override
  UiPreferencesState init() => UiPreferencesState(deviceAlias: generateRandomDeviceAlias());

  void setState(UiPreferencesState next) {
    state = next;
  }
}

void _tryDispatchWorkerAction(Ref ref, GlobalAction action) {
  try {
    ref.global.dispatch(action);
  } on StateError {
    // Worker not started yet (e.g., isolated widget test harness); local UI state remains updated.
  }
}

/// Switches audio latency preset (`Low Latency 10 ms`, `Balanced 20 ms`, `High Stability`).
final class SetAudioPresetAction extends GlobalAction {
  SetAudioPresetAction(this.preset);

  final AudioPresetMode preset;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    final UiPreferencesState next = notifier.state.copyWith(selectedPreset: preset);
    notifier.setState(next);
    _tryDispatchWorkerAction(ref, UpdateAudioSettingsAction(next.toAudioSettingsModel()));
  }
}

/// Updates Opus encoding bitrate (`128`, `160`, or `192 kb/s`).
final class SetBitrateAction extends GlobalAction {
  SetBitrateAction(this.bitrateKbps);

  final int bitrateKbps;

  @override
  void reduce() {
    final int clamped = bitrateKbps.clamp(128, 192);
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    final UiPreferencesState next = notifier.state.copyWith(bitrateKbps: clamped);
    notifier.setState(next);
    _tryDispatchWorkerAction(ref, UpdateAudioSettingsAction(next.toAudioSettingsModel()));
  }
}

/// Updates user foreground/screen-on max jitter ceiling (`60–150 ms`).
final class SetJitterCeilingAction extends GlobalAction {
  SetJitterCeilingAction(this.ceilingMs);

  final int ceilingMs;

  @override
  void reduce() {
    final int clamped = ceilingMs.clamp(60, 150);
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    final UiPreferencesState next = notifier.state.copyWith(foregroundCeilingMs: clamped);
    notifier.setState(next);
    _tryDispatchWorkerAction(ref, UpdateAudioSettingsAction(next.toAudioSettingsModel()));
  }
}

/// Toggles clock-drift compensation between Smooth PI Resampling and Bit-Perfect 1.0x.
final class SetDriftModeAction extends GlobalAction {
  SetDriftModeAction(this.mode);

  final DriftControlMode mode;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    final UiPreferencesState next = notifier.state.copyWith(driftMode: mode);
    notifier.setState(next);
    _tryDispatchWorkerAction(ref, UpdateAudioSettingsAction(next.toAudioSettingsModel()));
  }
}

/// Toggles Keep Screen On while streaming.
final class SetKeepScreenOnAction extends GlobalAction {
  SetKeepScreenOnAction(this.enabled);

  final bool enabled;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(keepScreenOn: enabled));
    unawaited(LocalSoundLifecycleBridge.setKeepScreenOn(enabled));
  }
}

/// Adjusts UI local monitoring/output volume slider (`0.0–1.0`).
final class SetLocalVolumeAction extends GlobalAction {
  SetLocalVolumeAction(this.volume);

  final double volume;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(localVolume: volume.clamp(0.0, 1.0)));
  }
}

/// Updates PC capture source (`DefaultOutput` or Windows 10 19041+ `ProcessTree`).
final class SelectCaptureTargetAction extends GlobalAction {
  SelectCaptureTargetAction(this.target);

  final CaptureTargetConfig target;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(captureTarget: target));
    _tryDispatchWorkerAction(ref, SetCaptureTargetAction(target));
  }
}

/// Records a manual IP:port entry in UI history and triggers an HTTPS `/register` probe.
final class RecordManualIpAction extends GlobalAction {
  RecordManualIpAction({required this.ip, required this.port});

  final String ip;
  final int port;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    final ManualIpEntry entry = ManualIpEntry(ip: ip, port: port);
    final List<ManualIpEntry> updated = <ManualIpEntry>[
      entry,
      ...notifier.state.manualIpHistory.where((ManualIpEntry e) => e != entry),
    ].take(8).toList(growable: false);
    notifier.setState(notifier.state.copyWith(manualIpHistory: updated));
    _tryDispatchWorkerAction(ref, ProbeManualIpAction(ip: ip, port: port));
  }
}

/// Toggles favorite star in both UI history and `localsound_core` `PeerStore`.
final class ToggleFavoritePreferenceAction extends GlobalAction {
  ToggleFavoritePreferenceAction({required this.fingerprint, required this.favorite});

  final String fingerprint;
  final bool favorite;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    final Set<String> updated = Set<String>.from(notifier.state.favoriteFingerprints);
    if (favorite) {
      updated.add(fingerprint);
    } else {
      updated.remove(fingerprint);
    }
    notifier.setState(notifier.state.copyWith(favoriteFingerprints: updated));
    _tryDispatchWorkerAction(ref, ToggleFavoriteAction(fingerprint: fingerprint, favorite: favorite));
  }
}

/// Switches the active top-level adaptive shell destination index.
final class SetActiveNavIndexAction extends GlobalAction {
  SetActiveNavIndexAction(this.index);

  final int index;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(activeNavIndex: index));
  }
}

/// Expands or collapses the Settings Diagnostics accordion.
final class SetDiagnosticsExpandedAction extends GlobalAction {
  SetDiagnosticsExpandedAction(this.expanded);

  final bool expanded;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(diagnosticsExpanded: expanded));
  }
}

/// Toggles desktop minimize-to-tray preference placeholder.
final class SetMinimizeToTrayAction extends GlobalAction {
  SetMinimizeToTrayAction(this.enabled);

  final bool enabled;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(minimizeToTray: enabled));
  }
}

/// Collapses or restores the persistent stream mini-bar.
final class SetMiniBarCollapsedAction extends GlobalAction {
  SetMiniBarCollapsedAction(this.collapsed);

  final bool collapsed;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(miniBarCollapsed: collapsed));
  }
}

/// Randomizes or manually updates the local two-word peer alias.
final class UpdateDeviceAliasAction extends GlobalAction {
  UpdateDeviceAliasAction(this.alias);

  final String alias;

  @override
  void reduce() {
    final String trimmed = alias.trim();
    if (trimmed.isEmpty) {
      return;
    }
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(deviceAlias: trimmed));
  }
}

final class RerollDeviceAliasAction extends GlobalAction {
  RerollDeviceAliasAction();

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(deviceAlias: generateRandomDeviceAlias()));
  }
}

final class SetThemeModeAction extends GlobalAction {
  SetThemeModeAction(this.themeMode);

  final ThemeMode themeMode;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    notifier.setState(notifier.state.copyWith(themeMode: themeMode));
  }
}

final class DismissAlertAction extends GlobalAction {
  DismissAlertAction(this.alertKey);

  final String alertKey;

  @override
  void reduce() {
    final UiPreferencesNotifier notifier = ref.notifier(uiPreferencesProvider);
    final Set<String> updated = Set<String>.from(notifier.state.dismissedAlerts)..add(alertKey);
    notifier.setState(notifier.state.copyWith(dismissedAlerts: updated));
  }
}
