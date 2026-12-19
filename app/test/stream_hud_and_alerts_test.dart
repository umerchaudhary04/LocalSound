import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localsound_app/i18n/strings.g.dart';
import 'package:localsound_app/main.dart';
import 'package:refena_flutter/refena_flutter.dart';

final class _FakeParentIsolateNotifier extends ParentIsolateNotifier {
  _FakeParentIsolateNotifier(this.initialEngineState);

  final AudioEngineState initialEngineState;
  final List<AudioWorkerCommand> sentCommands = <AudioWorkerCommand>[];

  @override
  AudioEngineState init() => initialEngineState;

  @override
  Future<void> ensureWorkerStarted() async {}

  @override
  void sendCommand(AudioWorkerCommand command) {
    sentCommands.add(command);
  }
}

void main() {
  setUp(() {
    LocaleSettings.setLocaleRawSync('en');
  });

  testWidgets('Stream HUD shows telemetry, switches presets, renders amber warnings & Exclusive dialog', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1280, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final _FakeParentIsolateNotifier fakeWorker = _FakeParentIsolateNotifier(
      const AudioEngineState(
        initialized: true,
        localFingerprint: 'LOCALFP',
        peers: <DiscoveredPeerSummary>[],
        settings: AudioSettingsModel(),
        telemetry: StreamTelemetryModel(
          status: StreamStatus.streaming,
          peerAlias: 'Pixel 9 Pro',
          bufferMs: 45,
          targetBufferMs: 50,
          activeCeilingMs: 120,
          jitterMs: 6.4,
          lossRate: 0.0,
          driftPpm: -14.0,
          peakLeft: 0.62,
          peakRight: 0.58,
          pcMuted: true,
          arm64BypassSuspected: true,
          targetPidExited: true,
          deviceError: 'AUDCLNT_E_DEVICE_IN_USE',
          activeDeviceName: 'Speakers (Realtek Audio)',
        ),
        backgroundMode: false,
      ),
    );

    await tester.pumpWidget(
      TranslationProvider(
        child: RefenaScope(
          overrides: <ProviderOverride>[parentIsolateProvider.overrideWithNotifier((Ref _) => fakeWorker)],
          child: const LocalSoundBootstrap(
            autoSync: false,
            platformOverride: TargetPlatform.windows,
            config: LocalServerConfig(alias: 'Swift Cedar', port: 53317, isMobileReceiver: false),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Navigate to Stream HUD tab (index 1 on desktop rail)
    await tester.tap(find.text('Stream'));
    await tester.pumpAndSettle();

    // Non-blocking amber warnings visible
    expect(find.text('PC Host Audio Is Muted'), findsOneWidget);
    expect(find.text('ARM64 Mixer Bypass Suspected'), findsOneWidget);
    expect(find.text('Target App Exited or Stopped Audio'), findsOneWidget);
    expect(find.text('Audio Endpoint Locked in Exclusive Mode'), findsOneWidget);

    // Quick-switch back to Default Output from PID exited warning
    await tester.tap(find.text('Switch to Default Output'));
    await tester.pump();
    expect(fakeWorker.sentCommands.whereType<SetCaptureTargetCommand>().length, 1);

    // Instant preset switcher
    await tester.tap(find.text('Low Latency (10 ms)'));
    await tester.pump();
    final UpdateAudioSettingsCommand presetCmd = fakeWorker.sentCommands.whereType<UpdateAudioSettingsCommand>().last;
    expect(presetCmd.settings.preset, AudioPresetMode.lowLatency10ms);

    // Open Exclusive Mode fix dialog
    await tester.tap(find.text('View Fix'));
    await tester.pumpAndSettle();
    expect(find.text('Disable Exclusive Mode Control'), findsOneWidget);
    expect(find.textContaining('Allow applications to take exclusive control of this device'), findsOneWidget);
  });
}
