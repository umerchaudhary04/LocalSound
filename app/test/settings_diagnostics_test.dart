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

  testWidgets('Settings toggles, Diagnostics accordion & 6-step Troubleshooter scale cleanly at 1.5x font', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1280, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final _FakeParentIsolateNotifier fakeWorker = _FakeParentIsolateNotifier(
      const AudioEngineState(
        initialized: true,
        localFingerprint: 'FP-TEST',
        peers: <DiscoveredPeerSummary>[],
        settings: AudioSettingsModel(),
        telemetry: StreamTelemetryModel(
          status: StreamStatus.streaming,
          peerAlias: 'Phone',
          bufferMs: 48.0,
          targetBufferMs: 50.0,
          activeCeilingMs: 120,
          jitterMs: 7.25,
          lossRate: 0.012,
          driftPpm: 42.5,
          peakLeft: 0.5,
          peakRight: 0.4,
        ),
        backgroundMode: false,
      ),
    );

    await tester.pumpWidget(
      MediaQuery(
        data: const MediaQueryData(textScaler: TextScaler.linear(1.5)),
        child: TranslationProvider(
          child: RefenaScope(
            overrides: <ProviderOverride>[parentIsolateProvider.overrideWithNotifier((Ref _) => fakeWorker)],
            child: const LocalSoundBootstrap(
              autoSync: false,
              platformOverride: TargetPlatform.windows,
              config: LocalServerConfig(alias: 'Warm Finch', port: 53317, isMobileReceiver: false),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Navigate to Settings
    await tester.tap(find.text('Settings'));
    await tester.pumpAndSettle();

    expect(find.text('48 kHz Stereo'), findsOneWidget);
    expect(find.textContaining('200 ms'), findsOneWidget);

    // Toggle Bit-Perfect 1.0x
    await tester.ensureVisible(find.text('Bit-Perfect 1.0x'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Bit-Perfect 1.0x'));
    await tester.pump();
    expect(fakeWorker.sentCommands.whereType<UpdateAudioSettingsCommand>().last.settings.driftMode, DriftControlMode.bitPerfect1x);

    // Expand Diagnostics accordion
    await tester.ensureVisible(find.byKey(const Key('diagnostics_accordion')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('diagnostics_accordion')));
    await tester.pumpAndSettle();

    expect(find.text('7.25 ms'), findsOneWidget);
    expect(find.text('42.5 ppm'), findsOneWidget);
    expect(find.text('1.20%'), findsOneWidget);

    // Navigate to Troubleshooter tab and check 6-step checklist
    await tester.tap(find.text('Troubleshooter'));
    await tester.pumpAndSettle();

    expect(find.text('6-Step LAN Discovery Checklist'), findsOneWidget);
    expect(find.text('1. Avoid Guest Wi-Fi Networks'), findsOneWidget);
    await tester.dragUntilVisible(find.text('6. Manual IP & CIDR Fallback'), find.byType(ListView), const Offset(0, -300));
    await tester.ensureVisible(find.text('6. Manual IP & CIDR Fallback'));
    await tester.pumpAndSettle();
    expect(find.text('6. Manual IP & CIDR Fallback'), findsOneWidget);
  });
}
