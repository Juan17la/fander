// Port of crates/desktop/src/theme.rs: the same settings keys (same library.db) and the same
// tonal-role math, so a seed gives identical colors on desktop and phone. Keep the two in step.

import 'dart:convert';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'src/rust/api/fander.dart' as rust;

enum AppTheme { system, light, dark }

enum PageTheme { auto, night, black, sepia, paper }

/// Scroll one chapter at a time, scroll straight through every chapter, turn pages, or two pages side by side.
enum ReadMode {
  scroll,
  continuous,
  pages,
  twoPages;

  bool get paged => this == pages || this == twoPages;
}

/// Reading fonts bundled with the app: (family, label).
const fonts = [
  ('PT Serif', 'PT Serif'),
  ('Crimson Text', 'Crimson'),
  ('Atkinson Hyperlegible', 'Atkinson'),
  ('Figtree', 'Figtree'),
];
const uiFont = 'Figtree';

/// Pastel seed colors (same list as desktop).
const swatches = [
  (0xA8A4FF, 'Periwinkle'),
  (0xC9A7F5, 'Lavender'),
  (0xF7A8C4, 'Blush'),
  (0xFFB59A, 'Peach'),
  (0xF5D98B, 'Butter'),
  (0xB6D99A, 'Pistachio'),
  (0x9FD9C2, 'Mint'),
  (0x9CCBF5, 'Sky'),
  (0xFF9E9E, 'Coral'),
  (0xC5C0D8, 'Mist'),
];

const defaultVoice = 3; // af_heart, as tts::DEFAULT_VOICE

class Prefs {
  String name = '';
  bool onboarded = false;
  AppTheme appTheme = AppTheme.system;
  int primary = 0xA8A4FF;
  int secondary = 0xF7A8C4;
  int font = 0;
  double fontSize = 20;
  double lineHeight = 1.65;
  double width = 720; // reading column cap; only narrower than a tablet or landscape phone
  PageTheme pageTheme = PageTheme.auto;
  ReadMode mode = ReadMode.scroll;
  bool readAloud = true; // off hides the player controls, voices and speed
  int voice = defaultVoice;
  double speed = 1.0;
  bool autoContinue = true;
  bool reduceMotion = false;
  List<String> languages = ['en']; // codes from rust.languages(); never empty
  int translateAhead = 3; // chapters translated in the background, one of aheadChoices

  String get fontFamily => fonts[font].$1;

  static const _keys = [
    'name', 'onboarded', 'app_theme', 'primary', 'secondary', 'font', 'font_size', 'line_height', 'width', //
    'page_theme', 'mode', 'read_aloud', 'voice', 'speed', 'auto_continue', 'reduce_motion', 'languages', 'translate_ahead',
  ];

  /// What the translating dialog offers for "translate ahead" (desktop `AHEAD_CHOICES`).
  static const aheadChoices = [(0, 'Off'), (1, 'Next'), (3, 'Next 3'), (10, 'Next 10')];

  static Future<Prefs> load() async {
    final v = <String, String?>{for (final k in _keys) k: await rust.getSetting(key: k)};
    double num(String k, double d) => double.tryParse(v[k] ?? '') ?? d;
    int hex(String k, int d) => int.tryParse(v[k] ?? '', radix: 16) ?? d;
    return Prefs()
      ..name = v['name'] ?? ''
      ..onboarded = v['onboarded'] != null
      ..appTheme = switch (v['app_theme']) {
        'light' => AppTheme.light,
        'dark' || 'black' => AppTheme.dark,
        _ => AppTheme.system,
      }
      ..primary = hex('primary', 0xA8A4FF)
      ..secondary = hex('secondary', 0xF7A8C4)
      ..font = num('font', 0).toInt().clamp(0, fonts.length - 1)
      ..fontSize = num('font_size', 20).clamp(14, 34)
      ..lineHeight = num('line_height', 1.65)
      ..width = num('width', 720)
      ..pageTheme = PageTheme.values.firstWhere((p) => p.name == v['page_theme'], orElse: () => PageTheme.auto)
      ..mode = ReadMode.values.firstWhere((m) => m.name == v['mode'], orElse: () => ReadMode.scroll)
      ..readAloud = v['read_aloud'] != '0'
      ..voice = num('voice', defaultVoice.toDouble()).toInt().clamp(0, 53)
      ..speed = num('speed', 1).clamp(0.5, 2.0)
      ..autoContinue = v['auto_continue'] != '0'
      ..reduceMotion = v['reduce_motion'] == '1'
      ..languages = _languages(v['languages'])
      ..translateAhead = aheadChoices.map((c) => c.$1).firstWhere((n) => '$n' == v['translate_ahead'], orElse: () => 3);
  }

  static List<String> _languages(String? saved) {
    final known = {for (final l in rust.languages()) l.code};
    final picked = (saved ?? '').split(',').where(known.contains).toList();
    return picked.isEmpty ? ['en'] : picked;
  }

  Future<void> save() async {
    String hex6(int c) => c.toRadixString(16).toUpperCase().padLeft(6, '0');
    final pairs = {
      'name': name,
      'app_theme': appTheme.name,
      'primary': hex6(primary),
      'secondary': hex6(secondary),
      'font': '$font',
      'font_size': '$fontSize',
      'line_height': '$lineHeight',
      'width': '$width',
      'page_theme': pageTheme.name,
      'mode': mode.name,
      'read_aloud': readAloud ? '1' : '0',
      'voice': '$voice',
      'speed': '$speed',
      'auto_continue': autoContinue ? '1' : '0',
      'reduce_motion': reduceMotion ? '1' : '0',
      'languages': languages.join(','),
      'translate_ahead': '$translateAhead',
      if (onboarded) 'onboarded': '1',
    };
    for (final e in pairs.entries) {
      await rust.setSetting(key: e.key, value: e.value);
    }
  }
}

// ---------- tonal roles ----------

/// Color roles for the whole UI, as on desktop. Read with `Palette.of(context)`.
@immutable
class Palette extends ThemeExtension<Palette> {
  const Palette({
    required this.dark,
    required this.bg,
    required this.surface,
    required this.surfaceHi,
    required this.surfaceTop,
    required this.border,
    required this.outline,
    required this.text,
    required this.muted,
    required this.subtle,
    required this.primary,
    required this.onPrimary,
    required this.primaryContainer,
    required this.onPrimaryContainer,
    required this.secondary,
    required this.secondaryContainer,
    required this.onSecondaryContainer,
    required this.tertiaryContainer,
    required this.onTertiaryContainer,
    required this.dangerContainer,
    required this.onDangerContainer,
    required this.danger,
    required this.successContainer,
    required this.onSuccessContainer,
    required this.warningContainer,
    required this.onWarningContainer,
    required this.pageBg,
    required this.pageText,
    required this.pageMuted,
    required this.pageDark,
    required this.reduceMotion,
  });

  final bool dark, pageDark, reduceMotion;
  final Color bg, surface, surfaceHi, surfaceTop, border, outline, text, muted, subtle;
  final Color primary, onPrimary, primaryContainer, onPrimaryContainer;
  final Color secondary, secondaryContainer, onSecondaryContainer;
  final Color tertiaryContainer, onTertiaryContainer, dangerContainer, onDangerContainer;

  /// Red text/icons on ordinary surfaces (errors); green (done) and amber (check this) containers.
  final Color danger, successContainer, onSuccessContainer, warningContainer, onWarningContainer;
  final Color pageBg, pageText, pageMuted;

  static Palette of(BuildContext context) => Theme.of(context).extension<Palette>()!;

  factory Palette.from(Prefs p, {required bool systemDark}) {
    final dark = switch (p.appTheme) {
      AppTheme.system => systemDark,
      AppTheme.dark => true,
      AppTheme.light => false,
    };
    final h = _hsl(p.primary).hue;
    // Neutrals carry a whisper of the primary hue.
    Color n(double l, double s) => _tone(h, s, l);
    final neutrals = dark
        ? [n(0.07, 0.18), n(0.105, 0.17), n(0.145, 0.15), n(0.185, 0.13), n(0.24, 0.11), n(0.47, 0.08), n(0.93, 0.18), n(0.76, 0.10), n(0.56, 0.07)]
        : [n(0.98, 0.55), n(0.95, 0.42), n(0.925, 0.34), n(0.90, 0.28), n(0.84, 0.18), n(0.52, 0.07), n(0.12, 0.2), n(0.35, 0.1), n(0.55, 0.07)];
    final pri = _family(p.primary, dark);
    final sec = _family(p.secondary, dark);
    final ter = _family(0x9FD9C2, dark); // fixed mint tertiary
    final dan = _family(0xE5484D, dark);
    final suc = _family(0x30A46C, dark);
    final war = _family(0xE09B13, dark);
    final page = switch ((p.pageTheme, dark)) {
      (PageTheme.auto, true) || (PageTheme.night, _) => (n(0.085, 0.10), n(0.86, 0.06), n(0.62, 0.05), true),
      (PageTheme.black, _) => (const Color(0xFF000000), const Color(0xFFD9D6D0), const Color(0xFF85858A), true),
      (PageTheme.sepia, _) => (const Color(0xFFF4ECD8), const Color(0xFF433422), const Color(0xFF8B7860), false),
      _ => (n(0.99, 0.2), n(0.14, 0.1), n(0.45, 0.05), false),
    };
    return Palette(
      dark: dark,
      bg: neutrals[0],
      surface: neutrals[1],
      surfaceHi: neutrals[2],
      surfaceTop: neutrals[3],
      border: neutrals[4],
      outline: neutrals[5],
      text: neutrals[6],
      muted: neutrals[7],
      subtle: neutrals[8],
      primary: pri.$1,
      onPrimary: pri.$2,
      primaryContainer: pri.$3,
      onPrimaryContainer: pri.$4,
      secondary: sec.$1,
      secondaryContainer: sec.$3,
      onSecondaryContainer: sec.$4,
      tertiaryContainer: ter.$3,
      onTertiaryContainer: ter.$4,
      dangerContainer: dan.$3,
      onDangerContainer: dan.$4,
      danger: dan.$1,
      successContainer: suc.$3,
      onSuccessContainer: suc.$4,
      warningContainer: war.$3,
      onWarningContainer: war.$4,
      pageBg: page.$1,
      pageText: page.$2,
      pageMuted: page.$3,
      pageDark: page.$4,
      reduceMotion: p.reduceMotion,
    );
  }

  ThemeData toThemeData() {
    final scheme = ColorScheme(
      brightness: dark ? Brightness.dark : Brightness.light,
      primary: primary,
      onPrimary: onPrimary,
      primaryContainer: primaryContainer,
      onPrimaryContainer: onPrimaryContainer,
      secondary: secondary,
      onSecondary: bg,
      secondaryContainer: secondaryContainer,
      onSecondaryContainer: onSecondaryContainer,
      tertiaryContainer: tertiaryContainer,
      onTertiaryContainer: onTertiaryContainer,
      error: onDangerContainer,
      onError: dangerContainer,
      errorContainer: dangerContainer,
      onErrorContainer: onDangerContainer,
      surface: bg,
      onSurface: text,
      onSurfaceVariant: muted,
      surfaceContainerLow: surface,
      surfaceContainer: surface,
      surfaceContainerHigh: surfaceHi,
      surfaceContainerHighest: surfaceTop,
      outline: outline,
      outlineVariant: border,
    );
    const pill = StadiumBorder();
    const label = TextStyle(fontFamily: uiFont, fontSize: 14, fontWeight: FontWeight.w600);
    final buttonSize = WidgetStatePropertyAll(const Size(0, 40));
    return ThemeData(
      colorScheme: scheme,
      fontFamily: uiFont,
      scaffoldBackgroundColor: bg,
      extensions: [this],
      pageTransitionsTheme: reduceMotion
          ? const PageTransitionsTheme(builders: {TargetPlatform.android: _NoTransition()})
          : null,
      filledButtonTheme: FilledButtonThemeData(
        style: ButtonStyle(shape: const WidgetStatePropertyAll(pill), textStyle: const WidgetStatePropertyAll(label), minimumSize: buttonSize),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: ButtonStyle(
          shape: const WidgetStatePropertyAll(pill),
          textStyle: const WidgetStatePropertyAll(label),
          minimumSize: buttonSize,
          side: WidgetStatePropertyAll(BorderSide(color: outline)),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: ButtonStyle(shape: const WidgetStatePropertyAll(pill), textStyle: const WidgetStatePropertyAll(label)),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: surfaceHi,
        hintStyle: TextStyle(color: subtle),
        border: const OutlineInputBorder(borderRadius: BorderRadius.all(Radius.circular(999)), borderSide: BorderSide.none),
        contentPadding: const EdgeInsets.symmetric(horizontal: 20, vertical: 14),
      ),
      // Phones are narrow: tighter segments so labels like "Comfortable" stay on one line.
      segmentedButtonTheme: SegmentedButtonThemeData(
        style: ButtonStyle(
          padding: const WidgetStatePropertyAll(EdgeInsets.symmetric(horizontal: 8)),
          textStyle: WidgetStatePropertyAll(label.copyWith(fontSize: 13)),
          visualDensity: VisualDensity.compact,
        ),
      ),
      navigationBarTheme: NavigationBarThemeData(
        backgroundColor: surface,
        indicatorColor: secondaryContainer,
        labelTextStyle: WidgetStatePropertyAll(label.copyWith(fontSize: 12, color: text)),
      ),
      navigationRailTheme: NavigationRailThemeData(
        backgroundColor: surface,
        indicatorColor: secondaryContainer,
        selectedLabelTextStyle: label.copyWith(fontSize: 12, color: text),
        unselectedLabelTextStyle: label.copyWith(fontSize: 12, color: muted),
      ),
      cardTheme: CardThemeData(color: surface, elevation: 0, shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(20))),
      dividerTheme: DividerThemeData(color: border, space: 1),
      bottomSheetTheme: BottomSheetThemeData(
        backgroundColor: surfaceHi,
        shape: const RoundedRectangleBorder(borderRadius: BorderRadius.vertical(top: Radius.circular(28))),
      ),
      snackBarTheme: SnackBarThemeData(
        backgroundColor: text,
        contentTextStyle: TextStyle(fontFamily: uiFont, color: bg),
        behavior: SnackBarBehavior.floating,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      ),
    );
  }

  /// The same palette re-based on the reading page colors, for controls drawn over the page
  /// (port of desktop `Theme::for_page`).
  Palette forPage() {
    Color mix(double f) => Color.lerp(pageBg, pageText, f)!;
    return Palette(
      dark: pageDark,
      bg: pageBg,
      surface: mix(0.06),
      surfaceHi: mix(0.10),
      surfaceTop: mix(0.14),
      border: mix(0.14),
      outline: mix(0.4),
      text: pageText,
      muted: pageMuted,
      subtle: mix(0.35),
      primary: primary,
      onPrimary: onPrimary,
      primaryContainer: primaryContainer,
      onPrimaryContainer: onPrimaryContainer,
      secondary: secondary,
      secondaryContainer: secondaryContainer,
      onSecondaryContainer: onSecondaryContainer,
      tertiaryContainer: tertiaryContainer,
      onTertiaryContainer: onTertiaryContainer,
      dangerContainer: dangerContainer,
      onDangerContainer: onDangerContainer,
      danger: danger,
      successContainer: successContainer,
      onSuccessContainer: onSuccessContainer,
      warningContainer: warningContainer,
      onWarningContainer: onWarningContainer,
      pageBg: pageBg,
      pageText: pageText,
      pageMuted: pageMuted,
      pageDark: pageDark,
      reduceMotion: reduceMotion,
    );
  }

  @override
  Palette copyWith() => this;

  @override
  Palette lerp(Palette? other, double t) => t < 0.5 ? this : (other ?? this);
}

class _NoTransition extends PageTransitionsBuilder {
  const _NoTransition();
  @override
  Widget buildTransitions<T>(PageRoute<T> route, BuildContext context, Animation<double> a, Animation<double> b, Widget child) => child;
}

HSLColor _hsl(int rgb) => HSLColor.fromColor(Color(0xFF000000 | rgb));

/// Hue in degrees (0..360); s and l clamped like the Rust `tone`.
Color _tone(double hue, double s, double l) => HSLColor.fromAHSL(1, hue % 360, s.clamp(0, 1), l.clamp(0, 1)).toColor();

/// Tonal family from a seed: (accent, onAccent, container, onContainer).
(Color, Color, Color, Color) _family(int seed, bool dark) {
  final c = _hsl(seed);
  final h = c.hue, s = c.saturation.clamp(0.35, 0.85);
  if (dark) {
    return (_tone(h, s, 0.80), _tone(h, s * 0.6, 0.18), _tone(h, s * 0.35, 0.28), _tone(h, s, 0.90));
  }
  // Bright hues (yellows, greens) can't carry white text; pick the readable on-color.
  final accent = _tone(h, s * 0.55, 0.46);
  final white = _tone(h, 0.2, 0.99), deep = _tone(h, s * 0.6, 0.10);
  final on = contrast(white, accent) >= contrast(deep, accent) ? white : deep;
  return (accent, on, _tone(h, s, 0.90), _tone(h, s * 0.6, 0.20));
}

/// WCAG contrast ratio.
double contrast(Color a, Color b) {
  double lum(Color c) {
    double f(double v) => v <= 0.03928 ? v / 12.92 : math.pow((v + 0.055) / 1.055, 2.4).toDouble();
    return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b);
  }

  final x = lum(a), y = lum(b);
  return (math.max(x, y) + 0.05) / (math.min(x, y) + 0.05);
}

/// FNV-1a, the same number as desktop `seed_hash` for the same string.
int seedHash(String seed) {
  var h = 2166136261;
  for (final b in utf8.encode(seed)) {
    h = ((h ^ b) * 16777619) & 0xFFFFFFFF;
  }
  return h;
}

/// Hue (0..1) for an AO3 rating, or a Wattpad "Mature" flag; null when unrated or unknown.
double? ratingHue(String rating) => switch (rating.split(',').first.trim()) {
      'General Audiences' || 'General' => 0.36,
      'Teen And Up Audiences' || 'Teen' => 0.12,
      'Mature' => 0.07,
      'Explicit' => 0.985,
      _ => null,
    };

/// Deterministic two-tone cover colors for a title (FNV-1a, same as desktop): (light, deep).
(Color, Color) coverColors(String seed) {
  final h = seedHash(seed);
  final hue = (h % 360) / 360;
  final hue2 = (hue + 0.06 + ((h >> 9) % 8) / 100) % 1;
  return (_tone(hue * 360, 0.62, 0.80), _tone(hue2 * 360, 0.38, 0.30));
}

/// Parses "#RRGGBB" / "RRGGBB".
int? parseHex(String s) {
  s = s.trim().replaceFirst('#', '');
  return s.length == 6 ? int.tryParse(s, radix: 16) : null;
}
