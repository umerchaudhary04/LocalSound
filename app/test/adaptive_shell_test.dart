import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localsound_app/i18n/strings.g.dart';
import 'package:localsound_app/main.dart';
import 'package:refena_flutter/refena_flutter.dart';

void main() {
  setUp(() {
    LocaleSettings.setLocaleRawSync('en');
  });

  testWidgets('Desktop platform shows NavigationRail and tray minimize button', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    await tester.pumpWidget(
      TranslationProvider(
        child: RefenaScope(
          child: const LocalSoundBootstrap(
            autoSync: false,
            platformOverride: TargetPlatform.windows,
            config: LocalServerConfig(alias: 'Calm Cedar', port: 53317, isMobileReceiver: false),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('desktop_navigation_rail')), findsOneWidget);
    expect(find.byKey(const Key('desktop_rail_brand_icon')), findsOneWidget);
    expect(find.byKey(const Key('mobile_navigation_bar')), findsNothing);
    expect(find.text('Radar'), findsOneWidget);
    expect(find.text('Stream'), findsOneWidget);
    expect(find.text('Settings'), findsOneWidget);
    expect(find.text('Troubleshooter'), findsOneWidget);

    await tester.tap(find.byKey(const Key('desktop_tray_minimize_btn')));
    await tester.pump();
    expect(find.text('Minimize to tray enabled (desktop background hook armed)'), findsOneWidget);

    await expectLater(tester, meetsGuideline(androidTapTargetGuideline));
    await expectLater(tester, meetsGuideline(labeledTapTargetGuideline));
  });

  testWidgets('Mobile platform shows NavigationBar with Receive, Cast, Settings', (WidgetTester tester) async {
    tester.view.physicalSize = const Size(430, 860);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.reset);

    await tester.pumpWidget(
      TranslationProvider(
        child: RefenaScope(
          child: const LocalSoundBootstrap(
            autoSync: false,
            platformOverride: TargetPlatform.android,
            config: LocalServerConfig(alias: 'Nice Orange', port: 53317, isMobileReceiver: true),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('mobile_navigation_bar')), findsOneWidget);
    expect(find.byKey(const Key('mobile_appbar_brand_icon')), findsOneWidget);
    expect(find.byKey(const Key('desktop_navigation_rail')), findsNothing);
    expect(find.text('Receive'), findsOneWidget);
    expect(find.text('Cast'), findsOneWidget);
    expect(find.text('Settings'), findsOneWidget);

    await expectLater(tester, meetsGuideline(androidTapTargetGuideline));
    await expectLater(tester, meetsGuideline(labeledTapTargetGuideline));
  });
}
