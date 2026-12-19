import 'dart:async';

import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:refena_flutter/refena_flutter.dart';

import 'i18n/strings.g.dart';
import 'lifecycle_bridge.dart';
import 'state/alias_generator.dart';
import 'state/ui_preferences_provider.dart';
import 'state/ui_preferences_state.dart';
import 'ui/local_sound_shell.dart';
import 'ui/theme/localsound_theme.dart';

Future<void> preInit() async {
  WidgetsFlutterBinding.ensureInitialized();
  await LocaleSettings.useDeviceLocale();
}

Future<void> main() async {
  await preInit();

  final bool isMobile = defaultTargetPlatform == TargetPlatform.android || defaultTargetPlatform == TargetPlatform.iOS;
  final String initialAlias = generateRandomDeviceAlias();

  runApp(
    TranslationProvider(
      child: RefenaScope(
        child: LocalSoundBootstrap(
          config: LocalServerConfig(alias: initialAlias, port: 53317, isMobileReceiver: isMobile),
        ),
      ),
    ),
  );
}

/// Root widget bootstrapping the dedicated `audio_isolates` FRB worker after first mount and
/// synchronizing mobile foreground/background state with native Android/iOS services.
class LocalSoundBootstrap extends StatefulWidget {
  const LocalSoundBootstrap({required this.config, this.autoSync = true, this.platformOverride, super.key});

  final LocalServerConfig config;
  final bool autoSync;
  final TargetPlatform? platformOverride;

  @override
  State<LocalSoundBootstrap> createState() => _LocalSoundBootstrapState();
}

class _LocalSoundBootstrapState extends State<LocalSoundBootstrap> with Refena, WidgetsBindingObserver {
  StreamStatus _lastObservedStatus = StreamStatus.idle;
  String? _lastNotifiedPendingSender;
  Timer? _heartbeatTimer;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    if (widget.autoSync) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        ref.global.dispatch(UpdateDeviceAliasAction(widget.config.alias));
        unawaited(LocalSoundLifecycleBridge.acquireMulticastLock(true));
        unawaited(ref.global.dispatchAsync(IsolateSyncServerStateAction(widget.config)));
      });
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (!widget.autoSync) {
      return;
    }
    final bool isForeground = state == AppLifecycleState.resumed;
    final bool isBackground = !isForeground;

    unawaited(LocalSoundLifecycleBridge.setForegroundEligible(isForeground));
    unawaited(LocalSoundLifecycleBridge.setBackgroundState(isBackground));
    try {
      ref.global.dispatch(SetForegroundEligibleAction(eligible: isForeground));
      ref.global.dispatch(SetBackgroundStateAction(background: isBackground));
    } on StateError {
      // Worker not started yet.
    }
  }

  void _syncNativeServiceForEngine(AudioEngineState engine) {
    final StreamTelemetryModel telemetry = engine.telemetry;
    if (telemetry.pendingIncomingSender != null && telemetry.pendingIncomingSender != _lastNotifiedPendingSender && engine.backgroundMode) {
      _lastNotifiedPendingSender = telemetry.pendingIncomingSender;
      unawaited(LocalSoundLifecycleBridge.showIncomingRequestNotification(senderAlias: telemetry.pendingIncomingSender!));
    } else if (telemetry.pendingIncomingSender == null) {
      _lastNotifiedPendingSender = null;
    }

    if (telemetry.status == _lastObservedStatus) {
      return;
    }
    _lastObservedStatus = telemetry.status;

    switch (telemetry.status) {
      case StreamStatus.streaming:
        final String alias = telemetry.peerAlias.isEmpty ? 'LocalSound PC' : telemetry.peerAlias;
        unawaited(LocalSoundLifecycleBridge.startForegroundPlayback(peerAlias: alias));
        unawaited(LocalSoundLifecycleBridge.setPaused(false));
        _heartbeatTimer ??= Timer.periodic(const Duration(seconds: 5), (_) {
          unawaited(LocalSoundLifecycleBridge.reportKeepaliveHeartbeat());
        });
      case StreamStatus.paused:
        unawaited(LocalSoundLifecycleBridge.setPaused(true));
      case StreamStatus.idle || StreamStatus.stopped || StreamStatus.error:
        _heartbeatTimer?.cancel();
        _heartbeatTimer = null;
        unawaited(LocalSoundLifecycleBridge.stopForegroundPlayback());
      case StreamStatus.connecting:
        break;
    }
  }

  @override
  void dispose() {
    _heartbeatTimer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final UiPreferencesState prefs = context.watch(uiPreferencesProvider);
    if (widget.autoSync) {
      final AudioEngineState engine = context.watch(parentIsolateProvider);
      _syncNativeServiceForEngine(engine);
    }

    Locale? resolvedLocale;
    try {
      resolvedLocale = TranslationProvider.of(context).flutterLocale;
    } catch (_) {
      resolvedLocale = null;
    }

    return MaterialApp(
      title: 'LocalSound',
      locale: resolvedLocale,
      supportedLocales: AppLocaleUtils.supportedLocales,
      localizationsDelegates: GlobalMaterialLocalizations.delegates,
      theme: buildLocalSoundTheme(Brightness.light, platformOverride: widget.platformOverride),
      darkTheme: buildLocalSoundTheme(Brightness.dark, platformOverride: widget.platformOverride),
      themeMode: prefs.themeMode,
      home: const LocalSoundShell(),
    );
  }
}
