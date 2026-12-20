import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../i18n/strings.g.dart';
import '../state/ui_preferences_provider.dart';
import '../state/ui_preferences_state.dart';
import 'screens/discovery_radar_screen.dart';
import 'screens/settings_screen.dart';
import 'screens/stream_hud_screen.dart';
import 'screens/troubleshooter_screen.dart';
import 'widgets/stream_mini_bar.dart';

/// Unified adaptive Material 3 shell switching cleanly on `Theme.of(context).platform`:
/// - Desktop (`Windows`/`macOS`/`Linux`): `NavigationRail` + Tray-Minimize placeholder + 4 workspaces.
/// - Mobile (`Android`/`iOS`): Thumb-friendly `NavigationBar` (**Receive**, **Cast**, **Settings**).
class LocalSoundShell extends StatelessWidget {
  const LocalSoundShell({super.key});

  bool _isDesktopPlatform(TargetPlatform platform) {
    return platform == TargetPlatform.windows || platform == TargetPlatform.macOS || platform == TargetPlatform.linux;
  }

  void _openMobileTroubleshooter(BuildContext context) {
    final Translations t = Translations.of(context);
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (BuildContext _) => Scaffold(
          appBar: AppBar(title: Text(t.troubleshooter.title)),
          body: const TroubleshooterScreen(),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final AudioEngineState engine = context.watch(parentIsolateProvider);
    final UiPreferencesState prefs = context.watch(uiPreferencesProvider);
    final bool isDesktop = _isDesktopPlatform(Theme.of(context).platform);

    final int maxIndex = isDesktop ? 3 : 2;
    final int activeIndex = prefs.activeNavIndex.clamp(0, maxIndex);

    final Widget screenBody = switch (activeIndex) {
      0 => DiscoveryRadarScreen(onNavigateToHud: () => context.ref.global.dispatch(SetActiveNavIndexAction(1))),
      1 => StreamHudScreen(onCollapseToRadar: () => context.ref.global.dispatch(SetActiveNavIndexAction(0))),
      2 => SettingsScreen(onOpenTroubleshooter: isDesktop ? null : () => _openMobileTroubleshooter(context)),
      _ => const TroubleshooterScreen(),
    };

    if (isDesktop) {
      return Scaffold(
        appBar: AppBar(
          title: Text(t.app.title),
          actions: <Widget>[
            Chip(avatar: const Icon(Icons.computer_rounded, size: 18), label: Text(t.app.desktopMode)),
            const SizedBox(width: 8),
            Chip(
              avatar: Icon(engine.initialized ? Icons.verified_outlined : Icons.hourglass_top_rounded, size: 18),
              label: Text(engine.initialized ? t.app.coreReady : t.app.waitingWorker),
            ),
            const SizedBox(width: 8),
            ConstrainedBox(
              constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
              child: IconButton(
                key: const Key('desktop_tray_minimize_btn'),
                tooltip: t.settings.minimizeToTray,
                icon: Icon(prefs.minimizeToTray ? Icons.minimize_rounded : Icons.open_in_new_off_rounded),
                onPressed: () {
                  final bool next = !prefs.minimizeToTray;
                  context.ref.global.dispatch(SetMinimizeToTrayAction(next));
                  ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(next ? t.app.trayMinimizeEnabled : t.app.trayMinimizeDisabled)));
                },
              ),
            ),
            const SizedBox(width: 8),
          ],
        ),
        body: FocusTraversalGroup(
          child: Column(
            children: <Widget>[
              Expanded(
                child: Row(
                  children: <Widget>[
                    NavigationRail(
                      key: const Key('desktop_navigation_rail'),
                      leading: const Padding(
                        padding: EdgeInsets.only(top: 12, bottom: 16),
                        child: _BrandMark(key: Key('desktop_rail_brand_icon'), size: 40),
                      ),
                      selectedIndex: activeIndex,
                      labelType: NavigationRailLabelType.all,
                      onDestinationSelected: (int index) => context.ref.global.dispatch(SetActiveNavIndexAction(index)),
                      destinations: <NavigationRailDestination>[
                        NavigationRailDestination(icon: const Icon(Icons.radar_rounded), label: Text(t.nav.radar)),
                        NavigationRailDestination(icon: const Icon(Icons.graphic_eq_rounded), label: Text(t.nav.stream)),
                        NavigationRailDestination(icon: const Icon(Icons.tune_rounded), label: Text(t.nav.settings)),
                        NavigationRailDestination(icon: const Icon(Icons.troubleshoot_rounded), label: Text(t.nav.troubleshooter)),
                      ],
                    ),
                    const VerticalDivider(width: 1),
                    Expanded(child: screenBody),
                  ],
                ),
              ),
              if (activeIndex != 1)
                StreamMiniBar(telemetry: engine.telemetry, onOpenHud: () => context.ref.global.dispatch(SetActiveNavIndexAction(1))),
            ],
          ),
        ),
      );
    }

    final bool showMobileChip = MediaQuery.sizeOf(context).width >= 540;

    return Scaffold(
      appBar: AppBar(
        title: Row(
          children: <Widget>[
            const _BrandMark(key: Key('mobile_appbar_brand_icon'), size: 28),
            const SizedBox(width: 10),
            Flexible(child: Text(t.app.title, overflow: TextOverflow.ellipsis)),
          ],
        ),
        actions: <Widget>[
          if (showMobileChip)
            Chip(avatar: const Icon(Icons.smartphone_rounded, size: 18), label: Text(t.app.mobileMode))
          else
            Tooltip(
              message: t.app.mobileMode,
              child: Semantics(
                label: t.app.mobileMode,
                child: const Padding(padding: EdgeInsets.symmetric(horizontal: 6), child: Icon(Icons.smartphone_rounded, size: 20)),
              ),
            ),
          ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
            child: IconButton(
              key: const Key('mobile_troubleshooter_btn'),
              tooltip: t.troubleshooter.title,
              icon: const Icon(Icons.troubleshoot_rounded),
              onPressed: () => _openMobileTroubleshooter(context),
            ),
          ),
        ],
      ),
      body: screenBody,
      bottomNavigationBar: Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (activeIndex != 1) StreamMiniBar(telemetry: engine.telemetry, onOpenHud: () => context.ref.global.dispatch(SetActiveNavIndexAction(1))),
          NavigationBar(
            key: const Key('mobile_navigation_bar'),
            selectedIndex: activeIndex,
            onDestinationSelected: (int index) => context.ref.global.dispatch(SetActiveNavIndexAction(index)),
            destinations: <NavigationDestination>[
              NavigationDestination(icon: const Icon(Icons.hearing_rounded), label: t.nav.receive),
              NavigationDestination(icon: const Icon(Icons.cast_connected_rounded), label: t.nav.cast),
              NavigationDestination(icon: const Icon(Icons.tune_rounded), label: t.nav.settings),
            ],
          ),
        ],
      ),
    );
  }
}

class _BrandMark extends StatelessWidget {
  const _BrandMark({super.key, required this.size});

  final double size;

  @override
  Widget build(BuildContext context) {
    return ExcludeSemantics(
      child: ClipRRect(
        borderRadius: BorderRadius.circular(size * 0.22),
        child: Image.asset('assets/icon/localsound_icon.png', width: size, height: size, fit: BoxFit.cover, filterQuality: FilterQuality.medium),
      ),
    );
  }
}
