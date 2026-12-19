///
/// Generated file. Do not edit.
///
// coverage:ignore-file
// ignore_for_file: type=lint, unused_import
// dart format off

part of 'strings.g.dart';

// Path: <root>
typedef TranslationsEn = Translations; // ignore: unused_element
class Translations with BaseTranslations<AppLocale, Translations> {
	/// Returns the current translations of the given [context].
	///
	/// Usage:
	/// final t = Translations.of(context);
	static Translations of(BuildContext context) => InheritedLocaleData.of<AppLocale, Translations>(context).translations;

	/// You can call this constructor and build your own translation instance of this locale.
	/// Constructing via the enum [AppLocale.build] is preferred.
	Translations({Map<String, Node>? overrides, PluralResolver? cardinalResolver, PluralResolver? ordinalResolver, TranslationMetadata<AppLocale, Translations>? meta})
		: assert(overrides == null, 'Set "translation_overrides: true" in order to enable this feature.'),
		  _meta = meta ?? TranslationMetadata(
		    locale: AppLocale.en,
		    overrides: overrides ?? {},
		    cardinalResolver: cardinalResolver,
		    ordinalResolver: ordinalResolver,
		  ) {
		_meta.setFlatMapFunction(_flatMapFunction);
	}

	/// Metadata for the translations of <en>.
	final TranslationMetadata<AppLocale, Translations> _meta;
	@override TranslationMetadata<AppLocale, Translations> get $meta => _meta;

	/// Access flat map
	dynamic operator[](String key) => _meta.getTranslation(key);

	late final Translations _root = this; // ignore: unused_field

	Translations $copyWith({TranslationMetadata<AppLocale, Translations>? meta}) => Translations(meta: meta ?? this.$meta);

	// Translations
	late final Translations$app$en app = Translations$app$en.internal(_root);
	late final Translations$nav$en nav = Translations$nav$en.internal(_root);
	late final Translations$radar$en radar = Translations$radar$en.internal(_root);
	late final Translations$hud$en hud = Translations$hud$en.internal(_root);
	late final Translations$settings$en settings = Translations$settings$en.internal(_root);
	late final Translations$alerts$en alerts = Translations$alerts$en.internal(_root);
	late final Translations$dialogs$en dialogs = Translations$dialogs$en.internal(_root);
	late final Translations$troubleshooter$en troubleshooter = Translations$troubleshooter$en.internal(_root);
}

// Path: app
class Translations$app$en {
	Translations$app$en.internal(this._root);

	final Translations _root; // ignore: unused_field

	// Translations

	/// en: 'LocalSound'
	String get title => 'LocalSound';

	/// en: 'PC Sender Mode'
	String get desktopMode => 'PC Sender Mode';

	/// en: 'Mobile Receiver Mode'
	String get mobileMode => 'Mobile Receiver Mode';

	/// en: 'Core Ready'
	String get coreReady => 'Core Ready';

	/// en: 'Starting audio core worker...'
	String get waitingWorker => 'Starting audio core worker...';

	/// en: 'Multicast fallback active: {reason}'
	String multicastFallbackBanner({required Object reason}) => 'Multicast fallback active: ${reason}';

	/// en: 'Minimize to tray enabled (desktop background hook armed)'
	String get trayMinimizeEnabled => 'Minimize to tray enabled (desktop background hook armed)';

	/// en: 'Minimize to tray disabled'
	String get trayMinimizeDisabled => 'Minimize to tray disabled';
}

// Path: nav
class Translations$nav$en {
	Translations$nav$en.internal(this._root);

	final Translations _root; // ignore: unused_field

	// Translations

	/// en: 'Radar'
	String get radar => 'Radar';

	/// en: 'Receive'
	String get receive => 'Receive';

	/// en: 'Cast'
	String get cast => 'Cast';

	/// en: 'Stream'
	String get stream => 'Stream';

	/// en: 'Settings'
	String get settings => 'Settings';

	/// en: 'Troubleshooter'
	String get troubleshooter => 'Troubleshooter';
}

// Path: radar
class Translations$radar$en {
	Translations$radar$en.internal(this._root);

	final Translations _root; // ignore: unused_field

	// Translations

	/// en: 'Active PC Capture Source'
	String get pcHeaderTitle => 'Active PC Capture Source';

	/// en: 'Default System Output'
	String get defaultSystemOutput => 'Default System Output';

	/// en: 'Capture Ready'
	String get captureHealthHealthy => 'Capture Ready';

	/// en: 'Hardware Muted'
	String get captureHealthMuted => 'Hardware Muted';

	/// en: 'ARM64 Bypass Risk'
	String get captureHealthBypass => 'ARM64 Bypass Risk';

	/// en: 'Exclusive Conflict'
	String get captureHealthConflict => 'Exclusive Conflict';

	/// en: 'Ready to Receive'
	String get mobileReadyBadge => 'Ready to Receive';

	/// en: 'TLS SHA-256'
	String get fingerprintLabel => 'TLS SHA-256';

	/// en: 'Nearby Verified Devices'
	String get discoveredPeersTitle => 'Nearby Verified Devices';

	/// en: 'No verified peers nearby yet. Pull to refresh, scan your LAN subnet, or add a Manual IP.'
	String get noPeersEmpty => 'No verified peers nearby yet. Pull to refresh, scan your LAN subnet, or add a Manual IP.';

	/// en: 'Tap to stream audio to this receiver'
	String get tapToCast => 'Tap to stream audio to this receiver';

	/// en: 'Tap to prepare mobile playback and accept stream'
	String get tapToReady => 'Tap to prepare mobile playback and accept stream';

	/// en: 'Manual IP & Favorites'
	String get manualIpAction => 'Manual IP & Favorites';

	/// en: 'Scan Subnet (/24)'
	String get cidrScanAction => 'Scan Subnet (/24)';

	/// en: 'Refresh Radar'
	String get refreshAction => 'Refresh Radar';

	/// en: 'Toggle favorite peer'
	String get favoriteTooltip => 'Toggle favorite peer';
}

// Path: hud
class Translations$hud$en {
	Translations$hud$en.internal(this._root);

	final Translations _root; // ignore: unused_field

	// Translations

	/// en: 'Active Stream HUD'
	String get title => 'Active Stream HUD';

	/// en: 'No Active Stream'
	String get idleTitle => 'No Active Stream';

	/// en: 'Select a verified peer on the Radar tab to begin streaming 48 kHz Opus audio.'
	String get idleSubtitle => 'Select a verified peer on the Radar tab to begin streaming 48 kHz Opus audio.';

	/// en: 'Idle'
	String get statusIdle => 'Idle';

	/// en: 'Connecting'
	String get statusConnecting => 'Connecting';

	/// en: 'Streaming'
	String get statusStreaming => 'Streaming';

	/// en: 'Paused'
	String get statusPaused => 'Paused';

	/// en: 'Stopped'
	String get statusStopped => 'Stopped';

	/// en: 'Error'
	String get statusError => 'Error';

	/// en: 'Target Receiver'
	String get targetPeer => 'Target Receiver';

	/// en: 'Capture Source'
	String get sourcePickerTitle => 'Capture Source';

	/// en: 'Default Output (All System Audio)'
	String get sourceDefaultOutput => 'Default Output (All System Audio)';

	/// en: 'Specific App PID (Win 10 19041+)'
	String get sourcePerProcess => 'Specific App PID (Win 10 19041+)';

	/// en: 'Targeting PID {pid}'
	String activePidLabel({required Object pid}) => 'Targeting PID ${pid}';

	/// en: 'Stereo Output Level'
	String get stereoMeterLabel => 'Stereo Output Level';

	/// en: 'Buffer: {ms} ms'
	String bufferMetric({required Object ms}) => 'Buffer: ${ms} ms';

	/// en: 'Loss: {pct}%'
	String lossMetric({required Object pct}) => 'Loss: ${pct}%';

	/// en: 'Ceiling: {ms} ms'
	String ceilingMetric({required Object ms}) => 'Ceiling: ${ms} ms';

	/// en: 'Local Monitoring / Output Volume'
	String get localVolume => 'Local Monitoring / Output Volume';

	/// en: 'PC Host Muted'
	String get hostMuteBadge => 'PC Host Muted';

	/// en: 'Latency Preset'
	String get presetLabel => 'Latency Preset';

	/// en: 'Low Latency (10 ms)'
	String get presetLowLatency => 'Low Latency (10 ms)';

	/// en: 'Balanced (20 ms)'
	String get presetBalanced => 'Balanced (20 ms)';

	/// en: 'High Stability'
	String get presetHighStability => 'High Stability';

	/// en: 'Resume Audio'
	String get playResume => 'Resume Audio';

	/// en: 'Pause Audio'
	String get pause => 'Pause Audio';

	/// en: 'Disconnect'
	String get disconnect => 'Disconnect';

	/// en: 'Minimize to Bar'
	String get collapseMiniBar => 'Minimize to Bar';

	/// en: 'Ready / Accept Incoming Stream'
	String get acceptReady => 'Ready / Accept Incoming Stream';
}

// Path: settings
class Translations$settings$en {
	Translations$settings$en.internal(this._root);

	final Translations _root; // ignore: unused_field

	// Translations

	/// en: 'Audio & Drift Settings'
	String get title => 'Audio & Drift Settings';

	/// en: 'Device Identity'
	String get identityCard => 'Device Identity';

	/// en: 'Device Alias'
	String get aliasFieldLabel => 'Device Alias';

	/// en: 'Randomize Alias'
	String get rerollAlias => 'Randomize Alias';

	/// en: 'PC Capture & Opus Encoding'
	String get codecCard => 'PC Capture & Opus Encoding';

	/// en: 'Captured Sample Rate'
	String get sampleRateLabel => 'Captured Sample Rate';

	/// en: '48 kHz Stereo'
	String get sampleRateValue => '48 kHz Stereo';

	/// en: 'Opus Bitrate'
	String get bitrateLabel => 'Opus Bitrate';

	/// en: 'Opus Frame Size'
	String get frameSizeLabel => 'Opus Frame Size';

	/// en: '10 ms (+480 RTP ticks)'
	String get frameSize10ms => '10 ms (+480 RTP ticks)';

	/// en: '20 ms (+960 RTP ticks)'
	String get frameSize20ms => '20 ms (+960 RTP ticks)';

	/// en: 'Silence Padding Cadence'
	String get silencePaddingLabel => 'Silence Padding Cadence';

	/// en: 'Continuous QPC Silence Synthesis (zero DTX jumps)'
	String get silencePaddingActive => 'Continuous QPC Silence Synthesis (zero DTX jumps)';

	/// en: 'Mobile Jitter & Clock Drift'
	String get mobileJitterCard => 'Mobile Jitter & Clock Drift';

	/// en: 'Max Jitter Ceiling: {ms} ms'
	String jitterCeilingLabel({required Object ms}) => 'Max Jitter Ceiling: ${ms} ms';

	/// en: 'Automatically expands up to 200 ms off-screen/backgrounded to absorb Wi-Fi DTIM bursts (disabled in Low Latency 10 ms mode).'
	String get jitterScreenOffNote => 'Automatically expands up to 200 ms off-screen/backgrounded to absorb Wi-Fi DTIM bursts (disabled in Low Latency 10 ms mode).';

	/// en: 'Clock-Drift Adaptation'
	String get driftModeLabel => 'Clock-Drift Adaptation';

	/// en: 'Smooth PI Resampling'
	String get driftPiResampling => 'Smooth PI Resampling';

	/// en: 'Bit-Perfect 1.0x'
	String get driftBitPerfect => 'Bit-Perfect 1.0x';

	/// en: 'Keep Screen On During Session'
	String get keepScreenOn => 'Keep Screen On During Session';

	/// en: 'Desktop Behavior'
	String get desktopCard => 'Desktop Behavior';

	/// en: 'Minimize to System Tray on Close'
	String get minimizeToTray => 'Minimize to System Tray on Close';

	/// en: 'Real-Time DSP & RTP Diagnostics'
	String get diagnosticsTitle => 'Real-Time DSP & RTP Diagnostics';

	/// en: 'Expand for smoothed jitter, ppm drift, and packet loss metrics'
	String get diagnosticsSubtitle => 'Expand for smoothed jitter, ppm drift, and packet loss metrics';

	/// en: 'Smoothed RFC 3550 Jitter'
	String get diagJitter => 'Smoothed RFC 3550 Jitter';

	/// en: 'Buffer / Target Delay'
	String get diagBufferVsTarget => 'Buffer / Target Delay';

	/// en: 'Active Ceiling'
	String get diagActiveCeiling => 'Active Ceiling';

	/// en: 'Clock Drift Estimate'
	String get diagDriftPpm => 'Clock Drift Estimate';

	/// en: 'PLC / Packet Loss Rate'
	String get diagLossRate => 'PLC / Packet Loss Rate';

	/// en: 'Stereo Peaks (L / R)'
	String get diagPeakLevels => 'Stereo Peaks (L / R)';
}

// Path: alerts
class Translations$alerts$en {
	Translations$alerts$en.internal(this._root);

	final Translations _root; // ignore: unused_field

	// Translations

	/// en: 'PC Host Audio Is Muted'
	String get hardwareMuteTitle => 'PC Host Audio Is Muted';

	/// en: 'Your PC playback endpoint is muted. Consider switching to Per-App Capture on Windows 10 19041+, or unmute PC speakers and lower individual app volume.'
	String get hardwareMuteBody => 'Your PC playback endpoint is muted. Consider switching to Per-App Capture on Windows 10 19041+, or unmute PC speakers and lower individual app volume.';

	/// en: 'ARM64 Mixer Bypass Suspected'
	String get arm64BypassTitle => 'ARM64 Mixer Bypass Suspected';

	/// en: 'Silence packets persisted while audio meters showed activity. Check Windows 11 ARM64 audio driver enhancements or switch to Per-App Capture.'
	String get arm64BypassBody => 'Silence packets persisted while audio meters showed activity. Check Windows 11 ARM64 audio driver enhancements or switch to Per-App Capture.';

	/// en: 'Target App Exited or Stopped Audio'
	String get pidExitedTitle => 'Target App Exited or Stopped Audio';

	/// en: 'Privacy safeguard: LocalSound is streaming continuous silence instead of falling back to system audio. Re-pick an app or switch explicitly to Default Output.'
	String get pidExitedBody => 'Privacy safeguard: LocalSound is streaming continuous silence instead of falling back to system audio. Re-pick an app or switch explicitly to Default Output.';

	/// en: 'Switch to Default Output'
	String get switchToDefaultOutput => 'Switch to Default Output';

	/// en: 'Re-pick App PID'
	String get repickApp => 'Re-pick App PID';

	/// en: 'Audio Endpoint Locked in Exclusive Mode'
	String get exclusiveConflictTitle => 'Audio Endpoint Locked in Exclusive Mode';

	/// en: 'Another application holds exclusive audio control ({error}). Tap to view fix instructions.'
	String exclusiveConflictBanner({required Object error}) => 'Another application holds exclusive audio control (${error}). Tap to view fix instructions.';

	/// en: 'View Fix'
	String get openFixDialog => 'View Fix';

	/// en: 'Dismiss'
	String get dismiss => 'Dismiss';
}

// Path: dialogs
class Translations$dialogs$en {
	Translations$dialogs$en.internal(this._root);

	final Translations _root; // ignore: unused_field

	// Translations

	/// en: 'Manual IP & Saved Favorites'
	String get manualIpTitle => 'Manual IP & Saved Favorites';

	/// en: 'Peer IP Address (IPv4 or Link-Local IPv6)'
	String get ipLabel => 'Peer IP Address (IPv4 or Link-Local IPv6)';

	/// en: '192.168.1.42'
	String get ipHint => '192.168.1.42';

	/// en: 'Control Port'
	String get portLabel => 'Control Port';

	/// en: 'Probe & Verify'
	String get connectProbe => 'Probe & Verify';

	/// en: 'Recent Manual IPs'
	String get recentHistory => 'Recent Manual IPs';

	/// en: 'Saved Favorites'
	String get savedFavorites => 'Saved Favorites';

	/// en: 'No saved favorites yet.'
	String get noFavorites => 'No saved favorites yet.';

	/// en: 'Scan LAN Subnet (/24)'
	String get cidrTitle => 'Scan LAN Subnet (/24)';

	/// en: 'Probes peers over HTTPS /register when UDP multicast is unavailable.'
	String get cidrSubtitle => 'Probes peers over HTTPS /register when UDP multicast is unavailable.';

	/// en: 'Local Subnet or Gateway IP'
	String get cidrFieldLabel => 'Local Subnet or Gateway IP';

	/// en: 'Scan Subnet'
	String get scanNow => 'Scan Subnet';

	/// en: 'Per-Process Audio Capture (Win 10 19041+)'
	String get pidTitle => 'Per-Process Audio Capture (Win 10 19041+)';

	/// en: 'Enter the numeric Windows Process ID (PID) to isolate.'
	String get pidSubtitle => 'Enter the numeric Windows Process ID (PID) to isolate.';

	/// en: 'Target Process PID'
	String get pidLabel => 'Target Process PID';

	/// en: 'Include child process audio tree'
	String get includeChildTree => 'Include child process audio tree';

	/// en: 'Apply Capture Target'
	String get applyTarget => 'Apply Capture Target';

	/// en: 'Disable Exclusive Mode Control'
	String get exclusiveTitle => 'Disable Exclusive Mode Control';

	/// en: '1. Open Windows Sound Settings -> More sound settings. 2. Double-click your active Playback device. 3. Open the Advanced tab. 4. Uncheck 'Allow applications to take exclusive control of this device'. 5. Click OK and retry streaming.'
	String get exclusiveSteps => '1. Open Windows Sound Settings -> More sound settings.\n2. Double-click your active Playback device.\n3. Open the Advanced tab.\n4. Uncheck \'Allow applications to take exclusive control of this device\'.\n5. Click OK and retry streaming.';

	/// en: 'Retry Stream'
	String get retry => 'Retry Stream';

	/// en: 'Close'
	String get close => 'Close';
}

// Path: troubleshooter
class Translations$troubleshooter$en {
	Translations$troubleshooter$en.internal(this._root);

	final Translations _root; // ignore: unused_field

	// Translations

	/// en: 'LAN Troubleshooter'
	String get title => 'LAN Troubleshooter';

	/// en: 'Windows Network Profile & Firewall'
	String get desktopCardTitle => 'Windows Network Profile & Firewall';

	/// en: 'Ensure your Wi-Fi network profile is set to Private (not Public) and inbound TCP/UDP port 53317 is allowed through Windows Defender Firewall.'
	String get desktopCardBody => 'Ensure your Wi-Fi network profile is set to Private (not Public) and inbound TCP/UDP port 53317 is allowed through Windows Defender Firewall.';

	/// en: 'Mobile Runtime Status & Permissions'
	String get mobilePermissionsTitle => 'Mobile Runtime Status & Permissions';

	/// en: 'Local Network'
	String get permLocalNetwork => 'Local Network';

	/// en: 'UDP Multicast'
	String get permMulticast => 'UDP Multicast';

	/// en: 'Foreground Alerts'
	String get permNotifications => 'Foreground Alerts';

	/// en: 'Unrestricted / Doze Safe'
	String get permBattery => 'Unrestricted / Doze Safe';

	/// en: 'Ready'
	String get statusReady => 'Ready';

	/// en: 'HTTPS Fallback'
	String get statusFallback => 'HTTPS Fallback';

	/// en: 'Foreground Required'
	String get statusRequired => 'Foreground Required';

	/// en: '6-Step LAN Discovery Checklist'
	String get checklistTitle => '6-Step LAN Discovery Checklist';

	/// en: '1. Avoid Guest Wi-Fi Networks'
	String get step1Title => '1. Avoid Guest Wi-Fi Networks';

	/// en: 'Guest SSIDs almost always isolate wireless clients from communicating with each other on the LAN.'
	String get step1Body => 'Guest SSIDs almost always isolate wireless clients from communicating with each other on the LAN.';

	/// en: '2. Disable Router AP Isolation'
	String get step2Title => '2. Disable Router AP Isolation';

	/// en: 'Check router wireless settings and disable 'AP Isolation', 'Client Isolation', or 'Wireless Isolation'.'
	String get step2Body => 'Check router wireless settings and disable \'AP Isolation\', \'Client Isolation\', or \'Wireless Isolation\'.';

	/// en: '3. Windows Private Profile & Port 53317'
	String get step3Title => '3. Windows Private Profile & Port 53317';

	/// en: 'Set Windows Wi-Fi to Private and permit inbound TCP (HTTPS control) and UDP (RTP media + 224.0.0.167:53317 announce) on port 53317.'
	String get step3Body => 'Set Windows Wi-Fi to Private and permit inbound TCP (HTTPS control) and UDP (RTP media + 224.0.0.167:53317 announce) on port 53317.';

	/// en: '4. macOS / iOS Local Network Permission'
	String get step4Title => '4. macOS / iOS Local Network Permission';

	/// en: 'Allow LocalSound in System Settings -> Privacy & Security -> Local Network. When iOS multicast entitlement is unavailable, use Manual IP or Subnet Scan.'
	String get step4Body => 'Allow LocalSound in System Settings -> Privacy & Security -> Local Network. When iOS multicast entitlement is unavailable, use Manual IP or Subnet Scan.';

	/// en: '5. VPN LAN Subnet Bypass'
	String get step5Title => '5. VPN LAN Subnet Bypass';

	/// en: 'Enable 'Allow local LAN traffic' (split tunneling) in WireGuard, Tailscale, NordVPN, or corporate VPN clients.'
	String get step5Body => 'Enable \'Allow local LAN traffic\' (split tunneling) in WireGuard, Tailscale, NordVPN, or corporate VPN clients.';

	/// en: '6. Manual IP & CIDR Fallback'
	String get step6Title => '6. Manual IP & CIDR Fallback';

	/// en: 'If multicast drops, open Manual IP (+) or scan your /24 subnet directly over TLS-pinned HTTPS /register.'
	String get step6Body => 'If multicast drops, open Manual IP (+) or scan your /24 subnet directly over TLS-pinned HTTPS /register.';

	/// en: 'Open Manual IP'
	String get openManualIp => 'Open Manual IP';
}

/// The flat map containing all translations for locale <en>.
/// Only for edge cases! For simple maps, use the map function of this library.
///
/// The Dart AOT compiler has issues with very large switch statements,
/// so the map is split into smaller functions (512 entries each).
extension on Translations {
	dynamic _flatMapFunction(String path) {
		return switch (path) {
			'app.title' => 'LocalSound',
			'app.desktopMode' => 'PC Sender Mode',
			'app.mobileMode' => 'Mobile Receiver Mode',
			'app.coreReady' => 'Core Ready',
			'app.waitingWorker' => 'Starting audio core worker...',
			'app.multicastFallbackBanner' => ({required Object reason}) => 'Multicast fallback active: ${reason}',
			'app.trayMinimizeEnabled' => 'Minimize to tray enabled (desktop background hook armed)',
			'app.trayMinimizeDisabled' => 'Minimize to tray disabled',
			'nav.radar' => 'Radar',
			'nav.receive' => 'Receive',
			'nav.cast' => 'Cast',
			'nav.stream' => 'Stream',
			'nav.settings' => 'Settings',
			'nav.troubleshooter' => 'Troubleshooter',
			'radar.pcHeaderTitle' => 'Active PC Capture Source',
			'radar.defaultSystemOutput' => 'Default System Output',
			'radar.captureHealthHealthy' => 'Capture Ready',
			'radar.captureHealthMuted' => 'Hardware Muted',
			'radar.captureHealthBypass' => 'ARM64 Bypass Risk',
			'radar.captureHealthConflict' => 'Exclusive Conflict',
			'radar.mobileReadyBadge' => 'Ready to Receive',
			'radar.fingerprintLabel' => 'TLS SHA-256',
			'radar.discoveredPeersTitle' => 'Nearby Verified Devices',
			'radar.noPeersEmpty' => 'No verified peers nearby yet. Pull to refresh, scan your LAN subnet, or add a Manual IP.',
			'radar.tapToCast' => 'Tap to stream audio to this receiver',
			'radar.tapToReady' => 'Tap to prepare mobile playback and accept stream',
			'radar.manualIpAction' => 'Manual IP & Favorites',
			'radar.cidrScanAction' => 'Scan Subnet (/24)',
			'radar.refreshAction' => 'Refresh Radar',
			'radar.favoriteTooltip' => 'Toggle favorite peer',
			'hud.title' => 'Active Stream HUD',
			'hud.idleTitle' => 'No Active Stream',
			'hud.idleSubtitle' => 'Select a verified peer on the Radar tab to begin streaming 48 kHz Opus audio.',
			'hud.statusIdle' => 'Idle',
			'hud.statusConnecting' => 'Connecting',
			'hud.statusStreaming' => 'Streaming',
			'hud.statusPaused' => 'Paused',
			'hud.statusStopped' => 'Stopped',
			'hud.statusError' => 'Error',
			'hud.targetPeer' => 'Target Receiver',
			'hud.sourcePickerTitle' => 'Capture Source',
			'hud.sourceDefaultOutput' => 'Default Output (All System Audio)',
			'hud.sourcePerProcess' => 'Specific App PID (Win 10 19041+)',
			'hud.activePidLabel' => ({required Object pid}) => 'Targeting PID ${pid}',
			'hud.stereoMeterLabel' => 'Stereo Output Level',
			'hud.bufferMetric' => ({required Object ms}) => 'Buffer: ${ms} ms',
			'hud.lossMetric' => ({required Object pct}) => 'Loss: ${pct}%',
			'hud.ceilingMetric' => ({required Object ms}) => 'Ceiling: ${ms} ms',
			'hud.localVolume' => 'Local Monitoring / Output Volume',
			'hud.hostMuteBadge' => 'PC Host Muted',
			'hud.presetLabel' => 'Latency Preset',
			'hud.presetLowLatency' => 'Low Latency (10 ms)',
			'hud.presetBalanced' => 'Balanced (20 ms)',
			'hud.presetHighStability' => 'High Stability',
			'hud.playResume' => 'Resume Audio',
			'hud.pause' => 'Pause Audio',
			'hud.disconnect' => 'Disconnect',
			'hud.collapseMiniBar' => 'Minimize to Bar',
			'hud.acceptReady' => 'Ready / Accept Incoming Stream',
			'settings.title' => 'Audio & Drift Settings',
			'settings.identityCard' => 'Device Identity',
			'settings.aliasFieldLabel' => 'Device Alias',
			'settings.rerollAlias' => 'Randomize Alias',
			'settings.codecCard' => 'PC Capture & Opus Encoding',
			'settings.sampleRateLabel' => 'Captured Sample Rate',
			'settings.sampleRateValue' => '48 kHz Stereo',
			'settings.bitrateLabel' => 'Opus Bitrate',
			'settings.frameSizeLabel' => 'Opus Frame Size',
			'settings.frameSize10ms' => '10 ms (+480 RTP ticks)',
			'settings.frameSize20ms' => '20 ms (+960 RTP ticks)',
			'settings.silencePaddingLabel' => 'Silence Padding Cadence',
			'settings.silencePaddingActive' => 'Continuous QPC Silence Synthesis (zero DTX jumps)',
			'settings.mobileJitterCard' => 'Mobile Jitter & Clock Drift',
			'settings.jitterCeilingLabel' => ({required Object ms}) => 'Max Jitter Ceiling: ${ms} ms',
			'settings.jitterScreenOffNote' => 'Automatically expands up to 200 ms off-screen/backgrounded to absorb Wi-Fi DTIM bursts (disabled in Low Latency 10 ms mode).',
			'settings.driftModeLabel' => 'Clock-Drift Adaptation',
			'settings.driftPiResampling' => 'Smooth PI Resampling',
			'settings.driftBitPerfect' => 'Bit-Perfect 1.0x',
			'settings.keepScreenOn' => 'Keep Screen On During Session',
			'settings.desktopCard' => 'Desktop Behavior',
			'settings.minimizeToTray' => 'Minimize to System Tray on Close',
			'settings.diagnosticsTitle' => 'Real-Time DSP & RTP Diagnostics',
			'settings.diagnosticsSubtitle' => 'Expand for smoothed jitter, ppm drift, and packet loss metrics',
			'settings.diagJitter' => 'Smoothed RFC 3550 Jitter',
			'settings.diagBufferVsTarget' => 'Buffer / Target Delay',
			'settings.diagActiveCeiling' => 'Active Ceiling',
			'settings.diagDriftPpm' => 'Clock Drift Estimate',
			'settings.diagLossRate' => 'PLC / Packet Loss Rate',
			'settings.diagPeakLevels' => 'Stereo Peaks (L / R)',
			'alerts.hardwareMuteTitle' => 'PC Host Audio Is Muted',
			'alerts.hardwareMuteBody' => 'Your PC playback endpoint is muted. Consider switching to Per-App Capture on Windows 10 19041+, or unmute PC speakers and lower individual app volume.',
			'alerts.arm64BypassTitle' => 'ARM64 Mixer Bypass Suspected',
			'alerts.arm64BypassBody' => 'Silence packets persisted while audio meters showed activity. Check Windows 11 ARM64 audio driver enhancements or switch to Per-App Capture.',
			'alerts.pidExitedTitle' => 'Target App Exited or Stopped Audio',
			'alerts.pidExitedBody' => 'Privacy safeguard: LocalSound is streaming continuous silence instead of falling back to system audio. Re-pick an app or switch explicitly to Default Output.',
			'alerts.switchToDefaultOutput' => 'Switch to Default Output',
			'alerts.repickApp' => 'Re-pick App PID',
			'alerts.exclusiveConflictTitle' => 'Audio Endpoint Locked in Exclusive Mode',
			'alerts.exclusiveConflictBanner' => ({required Object error}) => 'Another application holds exclusive audio control (${error}). Tap to view fix instructions.',
			'alerts.openFixDialog' => 'View Fix',
			'alerts.dismiss' => 'Dismiss',
			'dialogs.manualIpTitle' => 'Manual IP & Saved Favorites',
			'dialogs.ipLabel' => 'Peer IP Address (IPv4 or Link-Local IPv6)',
			'dialogs.ipHint' => '192.168.1.42',
			'dialogs.portLabel' => 'Control Port',
			'dialogs.connectProbe' => 'Probe & Verify',
			'dialogs.recentHistory' => 'Recent Manual IPs',
			'dialogs.savedFavorites' => 'Saved Favorites',
			'dialogs.noFavorites' => 'No saved favorites yet.',
			'dialogs.cidrTitle' => 'Scan LAN Subnet (/24)',
			'dialogs.cidrSubtitle' => 'Probes peers over HTTPS /register when UDP multicast is unavailable.',
			'dialogs.cidrFieldLabel' => 'Local Subnet or Gateway IP',
			'dialogs.scanNow' => 'Scan Subnet',
			'dialogs.pidTitle' => 'Per-Process Audio Capture (Win 10 19041+)',
			'dialogs.pidSubtitle' => 'Enter the numeric Windows Process ID (PID) to isolate.',
			'dialogs.pidLabel' => 'Target Process PID',
			'dialogs.includeChildTree' => 'Include child process audio tree',
			'dialogs.applyTarget' => 'Apply Capture Target',
			'dialogs.exclusiveTitle' => 'Disable Exclusive Mode Control',
			'dialogs.exclusiveSteps' => '1. Open Windows Sound Settings -> More sound settings.\n2. Double-click your active Playback device.\n3. Open the Advanced tab.\n4. Uncheck \'Allow applications to take exclusive control of this device\'.\n5. Click OK and retry streaming.',
			'dialogs.retry' => 'Retry Stream',
			'dialogs.close' => 'Close',
			'troubleshooter.title' => 'LAN Troubleshooter',
			'troubleshooter.desktopCardTitle' => 'Windows Network Profile & Firewall',
			'troubleshooter.desktopCardBody' => 'Ensure your Wi-Fi network profile is set to Private (not Public) and inbound TCP/UDP port 53317 is allowed through Windows Defender Firewall.',
			'troubleshooter.mobilePermissionsTitle' => 'Mobile Runtime Status & Permissions',
			'troubleshooter.permLocalNetwork' => 'Local Network',
			'troubleshooter.permMulticast' => 'UDP Multicast',
			'troubleshooter.permNotifications' => 'Foreground Alerts',
			'troubleshooter.permBattery' => 'Unrestricted / Doze Safe',
			'troubleshooter.statusReady' => 'Ready',
			'troubleshooter.statusFallback' => 'HTTPS Fallback',
			'troubleshooter.statusRequired' => 'Foreground Required',
			'troubleshooter.checklistTitle' => '6-Step LAN Discovery Checklist',
			'troubleshooter.step1Title' => '1. Avoid Guest Wi-Fi Networks',
			'troubleshooter.step1Body' => 'Guest SSIDs almost always isolate wireless clients from communicating with each other on the LAN.',
			'troubleshooter.step2Title' => '2. Disable Router AP Isolation',
			'troubleshooter.step2Body' => 'Check router wireless settings and disable \'AP Isolation\', \'Client Isolation\', or \'Wireless Isolation\'.',
			'troubleshooter.step3Title' => '3. Windows Private Profile & Port 53317',
			'troubleshooter.step3Body' => 'Set Windows Wi-Fi to Private and permit inbound TCP (HTTPS control) and UDP (RTP media + 224.0.0.167:53317 announce) on port 53317.',
			'troubleshooter.step4Title' => '4. macOS / iOS Local Network Permission',
			'troubleshooter.step4Body' => 'Allow LocalSound in System Settings -> Privacy & Security -> Local Network. When iOS multicast entitlement is unavailable, use Manual IP or Subnet Scan.',
			'troubleshooter.step5Title' => '5. VPN LAN Subnet Bypass',
			'troubleshooter.step5Body' => 'Enable \'Allow local LAN traffic\' (split tunneling) in WireGuard, Tailscale, NordVPN, or corporate VPN clients.',
			'troubleshooter.step6Title' => '6. Manual IP & CIDR Fallback',
			'troubleshooter.step6Body' => 'If multicast drops, open Manual IP (+) or scan your /24 subnet directly over TLS-pinned HTTPS /register.',
			'troubleshooter.openManualIp' => 'Open Manual IP',
			_ => null,
		};
	}
}
