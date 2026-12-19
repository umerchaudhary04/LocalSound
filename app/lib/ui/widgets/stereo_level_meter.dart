import 'package:flutter/material.dart';

/// Accessible real-time stereo peak/RMS level bar meter wrapped so decorative bars do not chatter
/// during screen-reader traversal.
class StereoLevelMeter extends StatelessWidget {
  const StereoLevelMeter({required this.label, required this.peakLeft, required this.peakRight, super.key});

  final String label;
  final double peakLeft;
  final double peakRight;

  @override
  Widget build(BuildContext context) {
    final double clampedLeft = peakLeft.clamp(0.0, 1.0);
    final double clampedRight = peakRight.clamp(0.0, 1.0);
    final int leftPct = (clampedLeft * 100).round();
    final int rightPct = (clampedRight * 100).round();

    return Semantics(
      container: true,
      label: '$label, Left $leftPct percent, Right $rightPct percent',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(label, style: Theme.of(context).textTheme.titleSmall),
          const SizedBox(height: 8),
          ExcludeSemantics(
            child: Column(
              children: <Widget>[
                _ChannelBar(channelTag: 'L', level: clampedLeft),
                const SizedBox(height: 6),
                _ChannelBar(channelTag: 'R', level: clampedRight),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _ChannelBar extends StatelessWidget {
  const _ChannelBar({required this.channelTag, required this.level});

  final String channelTag;
  final double level;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Color fillColor = level > 0.85 ? scheme.error : scheme.primary;
    return Row(
      children: <Widget>[
        SizedBox(width: 20, child: Text(channelTag, style: Theme.of(context).textTheme.labelMedium)),
        const SizedBox(width: 8),
        Expanded(
          child: ClipRRect(
            borderRadius: BorderRadius.circular(6),
            child: Container(
              height: 12,
              color: scheme.surfaceContainerHighest,
              alignment: Alignment.centerLeft,
              child: FractionallySizedBox(
                widthFactor: level,
                child: Container(color: fillColor),
              ),
            ),
          ),
        ),
      ],
    );
  }
}
