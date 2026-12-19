import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localsound_app/i18n/strings.g.dart';
import 'package:localsound_app/main.dart';
import 'package:refena_flutter/refena_flutter.dart';

void main() {
  testWidgets('LocalSound shell renders adaptive role without spawning native FFI', (WidgetTester tester) async {
    LocaleSettings.setLocaleRawSync('en');

    await tester.pumpWidget(
      TranslationProvider(
        child: RefenaScope(
          child: const LocalSoundBootstrap(
            autoSync: false,
            platformOverride: TargetPlatform.windows,
            config: LocalServerConfig(alias: 'Nice Orange', port: 53317, isMobileReceiver: false),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('LocalSound'), findsOneWidget);
    expect(find.text('PC Sender Mode'), findsOneWidget);
    expect(find.text('Nearby Verified Devices'), findsOneWidget);

    await expectLater(tester, meetsGuideline(labeledTapTargetGuideline));
  });
}
