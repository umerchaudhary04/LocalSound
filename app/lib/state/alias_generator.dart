import 'dart:math';

const List<String> _adjectives = <String>['Nice', 'Calm', 'Swift', 'Bright', 'Gentle', 'Warm', 'Clear', 'Crisp', 'Merry', 'Solid', 'Quiet', 'Noble'];

const List<String> _nouns = <String>['Orange', 'Cedar', 'Kiwi', 'River', 'Pebble', 'Mango', 'Finch', 'Beacon', 'Pine', 'Harbor', 'Cloud', 'Maple'];

/// Generates a friendly two-word LocalSend-style peer alias (e.g. `"Nice Orange"`).
String generateRandomDeviceAlias([int? seed]) {
  final Random rng = seed != null ? Random(seed) : Random();
  final String adj = _adjectives[rng.nextInt(_adjectives.length)];
  final String noun = _nouns[rng.nextInt(_nouns.length)];
  return '$adj $noun';
}
