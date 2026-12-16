import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

Future<void> preInit() async {
  WidgetsFlutterBinding.ensureInitialized();
}

Future<void> main() async {
  await preInit();

  final bool isMobile = defaultTargetPlatform == TargetPlatform.android || defaultTargetPlatform == TargetPlatform.iOS;

  runApp(
    RefenaScope(
      child: LocalSoundBootstrap(
        config: LocalServerConfig(
          alias: 'LocalSound Peer',
          port: 53317,
          isMobileReceiver: isMobile,
        ),
      ),
    ),
  );
}

/// Root widget bootstrapping the dedicated `audio_isolates` FRB worker after first mount.
class LocalSoundBootstrap extends StatefulWidget {
  const LocalSoundBootstrap({
    required this.config,
    this.autoSync = true,
    super.key,
  });

  final LocalServerConfig config;
  final bool autoSync;

  @override
  State<LocalSoundBootstrap> createState() => _LocalSoundBootstrapState();
}

class _LocalSoundBootstrapState extends State<LocalSoundBootstrap> with Refena {
  @override
  void initState() {
    super.initState();
    if (widget.autoSync) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        ref.global.dispatchAsync(IsolateSyncServerStateAction(widget.config));
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'LocalSound',
      theme: ThemeData(
        colorSchemeSeed: Colors.teal,
        useMaterial3: true,
      ),
      home: const LocalSoundShellStub(),
    );
  }
}

/// Minimal Phase 0 adaptive shell stub verifying unidirectional Refena -> audio_isolates state flow.
class LocalSoundShellStub extends StatelessWidget {
  const LocalSoundShellStub({super.key});

  @override
  Widget build(BuildContext context) {
    final AudioEngineState engine = context.watch(parentIsolateProvider);
    final TargetPlatform platform = Theme.of(context).platform;
    final bool isDesktop = platform == TargetPlatform.windows || platform == TargetPlatform.macOS || platform == TargetPlatform.linux;

    return Scaffold(
      appBar: AppBar(
        title: const Text('LocalSound'),
      ),
      body: Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Text(
                isDesktop ? 'PC Sender Mode' : 'Mobile Receiver Mode',
                style: Theme.of(context).textTheme.headlineSmall,
              ),
              const SizedBox(height: 12),
              Text(
                engine.initialized ? 'Core Ready (${engine.localFingerprint})' : 'Waiting for Rust Worker Isolate...',
              ),
              if (engine.multicastDegradedWarning != null) ...<Widget>[
                const SizedBox(height: 8),
                Text(
                  'Multicast Fallback Active: ${engine.multicastDegradedWarning}',
                  textAlign: TextAlign.center,
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
