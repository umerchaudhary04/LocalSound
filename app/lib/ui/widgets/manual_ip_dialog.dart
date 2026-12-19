import 'package:audio_isolates/audio_isolates.dart';
import 'package:flutter/material.dart';
import 'package:refena_flutter/refena_flutter.dart';

import '../../i18n/strings.g.dart';
import '../../state/ui_preferences_provider.dart';
import '../../state/ui_preferences_state.dart';

/// Opens the Manual IP & Saved Favorites dialog for unicast HTTPS discovery (zero multicast needed).
Future<void> showManualIpAndFavoritesDialog(BuildContext context) {
  return showDialog<void>(context: context, builder: (BuildContext _) => const _ManualIpDialog());
}

class _ManualIpDialog extends StatefulWidget {
  const _ManualIpDialog();

  @override
  State<_ManualIpDialog> createState() => _ManualIpDialogState();
}

class _ManualIpDialogState extends State<_ManualIpDialog> with Refena {
  late final TextEditingController _ipController;
  late final TextEditingController _portController;
  String? _validationError;

  @override
  void initState() {
    super.initState();
    _ipController = TextEditingController();
    _portController = TextEditingController(text: '53317');
  }

  @override
  void dispose() {
    _ipController.dispose();
    _portController.dispose();
    super.dispose();
  }

  void _submit() {
    final String rawIp = _ipController.text.trim();
    final int? parsedPort = int.tryParse(_portController.text.trim());
    if (rawIp.isEmpty) {
      setState(() => _validationError = 'Enter a valid IPv4 or IPv6 address');
      return;
    }
    if (parsedPort == null || parsedPort < 1 || parsedPort > 65535) {
      setState(() => _validationError = 'Port must be 1–65535');
      return;
    }
    ref.global.dispatch(RecordManualIpAction(ip: rawIp, port: parsedPort));
    Navigator.of(context).pop();
  }

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    final UiPreferencesState prefs = context.watch(uiPreferencesProvider);
    final AudioEngineState engine = context.watch(parentIsolateProvider);
    final List<DiscoveredPeerSummary> favorites = engine.peers
        .where((DiscoveredPeerSummary p) => p.isFavorite || prefs.favoriteFingerprints.contains(p.fingerprint))
        .toList(growable: false);

    return AlertDialog(
      title: Text(t.dialogs.manualIpTitle),
      content: SizedBox(
        width: 420,
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              TextField(
                key: const Key('manual_ip_field'),
                controller: _ipController,
                decoration: InputDecoration(
                  labelText: t.dialogs.ipLabel,
                  hintText: t.dialogs.ipHint,
                  errorText: _validationError,
                  border: const OutlineInputBorder(),
                ),
                keyboardType: TextInputType.url,
              ),
              const SizedBox(height: 12),
              TextField(
                key: const Key('manual_port_field'),
                controller: _portController,
                decoration: InputDecoration(labelText: t.dialogs.portLabel, border: const OutlineInputBorder()),
                keyboardType: TextInputType.number,
              ),
              if (prefs.manualIpHistory.isNotEmpty) ...<Widget>[
                const SizedBox(height: 16),
                Text(t.dialogs.recentHistory, style: Theme.of(context).textTheme.labelLarge),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: prefs.manualIpHistory
                      .map(
                        (ManualIpEntry entry) => ActionChip(
                          label: Text('${entry.ip}:${entry.port}'),
                          onPressed: () {
                            ref.global.dispatch(RecordManualIpAction(ip: entry.ip, port: entry.port));
                            Navigator.of(context).pop();
                          },
                        ),
                      )
                      .toList(growable: false),
                ),
              ],
              const SizedBox(height: 16),
              Text(t.dialogs.savedFavorites, style: Theme.of(context).textTheme.labelLarge),
              const SizedBox(height: 8),
              if (favorites.isEmpty)
                Text(t.dialogs.noFavorites, style: Theme.of(context).textTheme.bodySmall)
              else
                ...favorites.map(
                  (DiscoveredPeerSummary peer) => ListTile(
                    contentPadding: EdgeInsets.zero,
                    leading: const Icon(Icons.star_rounded),
                    title: Text(peer.alias),
                    subtitle: Text('${peer.ip}:${peer.port}'),
                    onTap: () {
                      ref.global.dispatch(RecordManualIpAction(ip: peer.ip, port: peer.port));
                      Navigator.of(context).pop();
                    },
                  ),
                ),
            ],
          ),
        ),
      ),
      actions: <Widget>[
        TextButton(onPressed: () => Navigator.of(context).pop(), child: Text(t.dialogs.close)),
        FilledButton(key: const Key('manual_ip_probe_btn'), onPressed: _submit, child: Text(t.dialogs.connectProbe)),
      ],
    );
  }
}

/// Opens a `/24` LAN subnet HTTPS scan dialog (crucial fallback on iOS dev signing or strict Wi-Fi).
Future<void> showCidrScanDialog(BuildContext context) {
  return showDialog<void>(context: context, builder: (BuildContext _) => const _CidrScanDialog());
}

class _CidrScanDialog extends StatefulWidget {
  const _CidrScanDialog();

  @override
  State<_CidrScanDialog> createState() => _CidrScanDialogState();
}

class _CidrScanDialogState extends State<_CidrScanDialog> with Refena {
  late final TextEditingController _cidrController;

  @override
  void initState() {
    super.initState();
    _cidrController = TextEditingController(text: '192.168.1.0/24');
  }

  @override
  void dispose() {
    _cidrController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    return AlertDialog(
      title: Text(t.dialogs.cidrTitle),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Text(t.dialogs.cidrSubtitle),
          const SizedBox(height: 12),
          TextField(
            controller: _cidrController,
            decoration: InputDecoration(labelText: t.dialogs.cidrFieldLabel, border: const OutlineInputBorder()),
          ),
        ],
      ),
      actions: <Widget>[
        TextButton(onPressed: () => Navigator.of(context).pop(), child: Text(t.dialogs.close)),
        FilledButton(
          onPressed: () {
            final String cidr = _cidrController.text.trim();
            if (cidr.isNotEmpty) {
              try {
                ref.global.dispatch(ProbeCidrAction(cidrOrIp: cidr, port: 53317));
              } on StateError {
                // Worker uninitialized in test harness.
              }
            }
            Navigator.of(context).pop();
          },
          child: Text(t.dialogs.scanNow),
        ),
      ],
    );
  }
}

/// Opens Windows 10 19041+ per-process PID capture picker modal.
Future<void> showPidPickerDialog(BuildContext context) {
  return showDialog<void>(context: context, builder: (BuildContext _) => const _PidPickerDialog());
}

class _PidPickerDialog extends StatefulWidget {
  const _PidPickerDialog();

  @override
  State<_PidPickerDialog> createState() => _PidPickerDialogState();
}

class _PidPickerDialogState extends State<_PidPickerDialog> with Refena {
  late final TextEditingController _pidController;
  bool _includeTree = true;
  String? _error;

  @override
  void initState() {
    super.initState();
    _pidController = TextEditingController();
  }

  @override
  void dispose() {
    _pidController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final Translations t = Translations.of(context);
    return AlertDialog(
      title: Text(t.dialogs.pidTitle),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Text(t.dialogs.pidSubtitle),
          const SizedBox(height: 12),
          TextField(
            controller: _pidController,
            keyboardType: TextInputType.number,
            decoration: InputDecoration(labelText: t.dialogs.pidLabel, hintText: '1234', errorText: _error, border: const OutlineInputBorder()),
          ),
          const SizedBox(height: 8),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(t.dialogs.includeChildTree),
            value: _includeTree,
            onChanged: (bool val) => setState(() => _includeTree = val),
          ),
        ],
      ),
      actions: <Widget>[
        TextButton(
          onPressed: () {
            ref.global.dispatch(SelectCaptureTargetAction(const DefaultOutputCaptureTarget()));
            Navigator.of(context).pop();
          },
          child: Text(t.alerts.switchToDefaultOutput),
        ),
        FilledButton(
          onPressed: () {
            final int? pid = int.tryParse(_pidController.text.trim());
            if (pid == null || pid <= 0) {
              setState(() => _error = 'Enter a positive numeric PID');
              return;
            }
            ref.global.dispatch(SelectCaptureTargetAction(ProcessTreeCaptureTarget(pid: pid, includeTree: _includeTree)));
            Navigator.of(context).pop();
          },
          child: Text(t.dialogs.applyTarget),
        ),
      ],
    );
  }
}
