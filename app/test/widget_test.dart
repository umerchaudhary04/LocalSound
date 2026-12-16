import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localsound_app/main.dart';
import 'package:refena_flutter/refena_flutter.dart';

void main() {
  testWidgets('LocalSound shell renders adaptive role without spawning native FFI', (WidgetTester tester) async {
    await tester.pumpWidget(
      const RefenaScope(
        child: LocalSoundBootstrap(
          autoSync: false,
          config: LocalServerConfig(
            alias: 'Test Peer',
            port: 53317,
            isMobileReceiver: false,
          ),
        ),
      ),
    );

    expect(find.text('LocalSound'), findsOneWidget);
    expect(find.text('Waiting for Rust Worker Isolate...'), findsOneWidget);
  });
}
