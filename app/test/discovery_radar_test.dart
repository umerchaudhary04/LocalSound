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

  testWidgets('Discovery Radar renders Mobile Ready badge, fingerprint, favorites & Manual IP probe', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(480, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    final _FakeParentIsolateNotifier fakeWorker = _FakeParentIsolateNotifier(
      const AudioEngineState(
        initialized: true,
        localFingerprint: 'ABCDEF0123456789ABCDEF',
        peers: <DiscoveredPeerSummary>[
          DiscoveredPeerSummary(
            alias: 'Studio Desktop',
            fingerprint: 'FF1122334455',
            ip: '192.168.1.10',
            port: 53317,
            isFavorite: false,
            deviceType: DeviceRole.desktop,
          ),
        ],
        settings: AudioSettingsModel(),
        telemetry: StreamTelemetryModel.idle(),
        backgroundMode: false,
      ),
    );

    await tester.pumpWidget(
      TranslationProvider(
        child: RefenaScope(
          overrides: <ProviderOverride>[parentIsolateProvider.overrideWithNotifier((Ref _) => fakeWorker)],
          child: const LocalSoundBootstrap(
            autoSync: false,
            platformOverride: TargetPlatform.android,
            config: LocalServerConfig(alias: 'Nice Orange', port: 53317, isMobileReceiver: true),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Ready to Receive'), findsOneWidget);
    expect(find.textContaining('ABCDEF0123456789'), findsOneWidget);
    expect(find.text('Studio Desktop'), findsOneWidget);

    // Toggle favorite on discovered peer
    await tester.tap(find.byTooltip('Toggle favorite peer'));
    await tester.pump();
    expect(fakeWorker.sentCommands.whereType<SetPeerFavoriteCommand>().length, 1);

    // Open Manual IP modal and probe 192.168.1.42
    await tester.tap(find.byKey(const Key('open_manual_ip_btn')));
    await tester.pumpAndSettle();

    await tester.enterText(find.byKey(const Key('manual_ip_field')), '192.168.1.42');
    await tester.tap(find.byKey(const Key('manual_ip_probe_btn')));
    await tester.pumpAndSettle();

    final ProbeManualIpCommand cmd = fakeWorker.sentCommands.whereType<ProbeManualIpCommand>().single;
    expect(cmd.ip, '192.168.1.42');
    expect(cmd.port, 53317);
  });
}
