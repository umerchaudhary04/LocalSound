import 'package:flutter/material.dart';

/// High-contrast WCAG-AA theme extension for non-blocking amber warnings and healthy status pills.
@immutable
final class LocalSoundStatusColors extends ThemeExtension<LocalSoundStatusColors> {
  const LocalSoundStatusColors({
    required this.amberContainer,
    required this.onAmberContainer,
    required this.amberBorder,
    required this.healthyContainer,
    required this.onHealthyContainer,
  });

  final Color amberContainer;
  final Color onAmberContainer;
  final Color amberBorder;
  final Color healthyContainer;
  final Color onHealthyContainer;

  static const LocalSoundStatusColors light = LocalSoundStatusColors(
    amberContainer: Color(0xFFFFF3CD),
    onAmberContainer: Color(0xFF4D3200),
    amberBorder: Color(0xFFC27B00),
    healthyContainer: Color(0xFFD9F3EE),
    onHealthyContainer: Color(0xFF00382F),
  );

  static const LocalSoundStatusColors dark = LocalSoundStatusColors(
    amberContainer: Color(0xFF3F2B00),
    onAmberContainer: Color(0xFFFFE08A),
    amberBorder: Color(0xFFFFB74D),
    healthyContainer: Color(0xFF0D3D35),
    onHealthyContainer: Color(0xFFA7F3E3),
  );

  @override
  LocalSoundStatusColors copyWith({
    Color? amberContainer,
    Color? onAmberContainer,
    Color? amberBorder,
    Color? healthyContainer,
    Color? onHealthyContainer,
  }) {
    return LocalSoundStatusColors(
      amberContainer: amberContainer ?? this.amberContainer,
      onAmberContainer: onAmberContainer ?? this.onAmberContainer,
      amberBorder: amberBorder ?? this.amberBorder,
      healthyContainer: healthyContainer ?? this.healthyContainer,
      onHealthyContainer: onHealthyContainer ?? this.onHealthyContainer,
    );
  }

  @override
  LocalSoundStatusColors lerp(ThemeExtension<LocalSoundStatusColors>? other, double t) {
    if (other is! LocalSoundStatusColors) {
      return this;
    }
    return LocalSoundStatusColors(
      amberContainer: Color.lerp(amberContainer, other.amberContainer, t) ?? amberContainer,
      onAmberContainer: Color.lerp(onAmberContainer, other.onAmberContainer, t) ?? onAmberContainer,
      amberBorder: Color.lerp(amberBorder, other.amberBorder, t) ?? amberBorder,
      healthyContainer: Color.lerp(healthyContainer, other.healthyContainer, t) ?? healthyContainer,
      onHealthyContainer: Color.lerp(onHealthyContainer, other.onHealthyContainer, t) ?? onHealthyContainer,
    );
  }
}

ThemeData buildLocalSoundTheme(Brightness brightness, {TargetPlatform? platformOverride}) {
  final bool isDark = brightness == Brightness.dark;
  final ColorScheme colorScheme = ColorScheme.fromSeed(seedColor: Colors.teal, brightness: brightness);
  return ThemeData(
    useMaterial3: true,
    brightness: brightness,
    colorScheme: colorScheme,
    platform: platformOverride,
    visualDensity: VisualDensity.standard,
    materialTapTargetSize: MaterialTapTargetSize.padded,
    filledButtonTheme: const FilledButtonThemeData(style: ButtonStyle(minimumSize: WidgetStatePropertyAll<Size>(Size(48, 48)))),
    outlinedButtonTheme: const OutlinedButtonThemeData(style: ButtonStyle(minimumSize: WidgetStatePropertyAll<Size>(Size(48, 48)))),
    textButtonTheme: const TextButtonThemeData(style: ButtonStyle(minimumSize: WidgetStatePropertyAll<Size>(Size(48, 48)))),
    cardTheme: CardThemeData(
      elevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(16),
        side: BorderSide(color: colorScheme.outlineVariant),
      ),
    ),
    extensions: <ThemeExtension<dynamic>>[isDark ? LocalSoundStatusColors.dark : LocalSoundStatusColors.light],
  );
}
