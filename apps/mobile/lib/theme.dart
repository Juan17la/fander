// Port of crates/desktop/src/theme.rs: the same settings keys (same library.db) and the same
// tonal-role math, so a seed gives identical colors on desktop and phone. Keep the two in step.

import 'dart:convert';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'src/rust/api/fander.dart' as rust;

enum AppTheme { system, light, dark }

/// The visual style of the whole interface (desktop `Look`): label and its own primary and secondary colors.
enum Look {
  material('Material', 0xA8A4FF, 0xF7A8C4),
  apple('Apple', 0x007AFF, 0x007AFF),
  samsung('Samsung', 0x0381FE, 0x387AFF),
  minimal('Minimal', 0x1A1A1A, 0x1A1A1A),
  brutalist('Brutalist', 0x2B3BFF, 0xFFD60A),
  romantic('Romantic', 0xD94F7A, 0xE8B4A0);

  const Look(this.label, this.primary, this.secondary);
  final String label;
  final int primary, secondary;

  /// The colors this look offers; its own two are among them.
  List<(int, String)> get swatches => switch (this) {
      Look.material => _pastels,
      Look.apple => const [(0x007AFF, 'Blue'), (0x5856D6, 'Indigo'), (0xAF52DE, 'Purple'), (0xFF2D55, 'Pink'), (0xFF3B30, 'Red'), (0xFF9500, 'Orange'), (0xFFCC00, 'Yellow'), (0x34C759, 'Green'), (0x30B0C7, 'Teal'), (0x8E8E93, 'Graphite')],
      Look.samsung => const [(0x0381FE, 'Blue'), (0x387AFF, 'Cobalt'), (0x6C5CE7, 'Violet'), (0xB15CD6, 'Orchid'), (0xE5548B, 'Pink'), (0xF0563D, 'Coral'), (0xF59B23, 'Amber'), (0x3DB46D, 'Green'), (0x17A9A6, 'Teal'), (0x6B7A90, 'Slate')],
      Look.minimal => const [(0x1A1A1A, 'Ink'), (0x5B6472, 'Slate'), (0x4A5D7E, 'Navy'), (0x3E7180, 'Petrol'), (0x3F6B5C, 'Pine'), (0x6E7350, 'Olive'), (0x8A6A4A, 'Clay'), (0x9A5B4F, 'Brick'), (0x8A4B64, 'Plum'), (0x6A5A8C, 'Iris')],
      Look.brutalist => const [(0x2B3BFF, 'Blue'), (0xFFD60A, 'Yellow'), (0xFF3B1F, 'Red'), (0xFF6AC1, 'Pink'), (0x00C853, 'Green'), (0xFF8A00, 'Orange'), (0x8F3BFF, 'Violet'), (0x00C2FF, 'Cyan'), (0xC6FF00, 'Lime'), (0x111111, 'Black')],
      Look.romantic => const [(0xD94F7A, 'Rose'), (0xE8B4A0, 'Rose gold'), (0xC2185B, 'Raspberry'), (0xE88FA8, 'Blush'), (0xB565A7, 'Orchid'), (0x9B6FC0, 'Wisteria'), (0xC98A3D, 'Antique gold'), (0xD9735B, 'Apricot'), (0x8FA67A, 'Sage'), (0x6F8FBF, 'Dusk')],
    };

  /// Where this look's color is stored: Material's under the plain name, as before there were looks.
  String colorKey(String name) => this == material ? name : '${name}_${this.name}';
}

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

/// Pastel seed colors (same list as desktop).
const _pastels = [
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
  Look look = Look.material;
  AppTheme appTheme = AppTheme.system;
  int primary = 0xA8A4FF; // the current look's colors
  int secondary = 0xF7A8C4;

  /// (primary, secondary) last used in each look; the current look's are the two above.
  final _lookColors = {for (final l in Look.values) l: (l.primary, l.secondary)};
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

  (int, int) colorsOf(Look l) => l == look ? (primary, secondary) : _lookColors[l]!;

  /// Switches to [l] and the colors last picked in it, keeping the current look's for later.
  void setLook(Look l) {
    _lookColors[look] = (primary, secondary);
    final (p, s) = _lookColors[l]!;
    look = l;
    primary = p;
    secondary = s;
  }

  String get fontFamily => fonts[font].$1;

  static const _keys = [
    'name', 'onboarded', 'look', 'app_theme', 'font', 'font_size', 'line_height', 'width', //
    'page_theme', 'mode', 'read_aloud', 'voice', 'speed', 'auto_continue', 'reduce_motion', 'languages', 'translate_ahead',
  ];

  /// What the translating dialog offers for "translate ahead" (desktop `AHEAD_CHOICES`).
  static const aheadChoices = [(0, 'Off'), (1, 'Next'), (3, 'Next 3'), (10, 'Next 10')];

  static Future<Prefs> load() async {
    final v = <String, String?>{
      for (final k in [..._keys, for (final l in Look.values) ...[l.colorKey('primary'), l.colorKey('secondary')]]) k: await rust.getSetting(key: k),
    };
    double num(String k, double d) => double.tryParse(v[k] ?? '') ?? d;
    int hex(String k, int d) => int.tryParse(v[k] ?? '', radix: 16) ?? d;
    final look = Look.values.firstWhere((l) => l.name == v['look'], orElse: () => Look.material);
    final prefs = Prefs();
    for (final l in Look.values) {
      prefs._lookColors[l] = (hex(l.colorKey('primary'), l.primary), hex(l.colorKey('secondary'), l.secondary));
    }
    final (primary, secondary) = prefs._lookColors[look]!;
    return prefs
      ..name = v['name'] ?? ''
      ..onboarded = v['onboarded'] != null
      ..look = look
      ..appTheme = switch (v['app_theme']) {
        'light' => AppTheme.light,
        'dark' || 'black' => AppTheme.dark,
        _ => AppTheme.system,
      }
      ..primary = primary
      ..secondary = secondary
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
    _lookColors[look] = (primary, secondary);
    final pairs = {
      for (final MapEntry(key: l, value: (p, s)) in _lookColors.entries) ...{l.colorKey('primary'): hex6(p), l.colorKey('secondary'): hex6(s)},
      'name': name,
      'look': look.name,
      'app_theme': appTheme.name,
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
    required this.look,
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

  final Look look;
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
    final look = p.look;
    final h = _hsl(p.primary).hue;
    // How much of the primary hue the neutrals carry: a whisper, more in Romantic, none in the plain looks.
    final tint = switch (look) {
      Look.material => 1.0,
      Look.romantic => 1.6,
      _ => 0.0,
    };
    Color n(double l, double s) => _tone(h, s * tint, l);
    List<Color> hex(List<int> c) => [for (final v in c) Color(0xFF000000 | v)];
    final neutrals = switch ((look, dark)) {
      (Look.material, true) => [n(0.07, 0.18), n(0.105, 0.17), n(0.145, 0.15), n(0.185, 0.13), n(0.24, 0.11), n(0.47, 0.08), n(0.93, 0.18), n(0.76, 0.10), n(0.56, 0.07)],
      (Look.material, false) => [n(0.98, 0.55), n(0.95, 0.42), n(0.925, 0.34), n(0.90, 0.28), n(0.84, 0.18), n(0.52, 0.07), n(0.12, 0.2), n(0.35, 0.1), n(0.55, 0.07)],
      (Look.apple, true) => hex([0x000000, 0x1C1C1E, 0x2C2C2E, 0x3A3A3C, 0x38383A, 0x7C7C80, 0xF5F5F7, 0xAEAEB2, 0x8E8E93]),
      (Look.apple, false) => hex([0xF2F2F7, 0xFFFFFF, 0xE9E9EF, 0xDCDCE2, 0xDEDEE3, 0x8E8E93, 0x1C1C1E, 0x5F5F66, 0x8A8A8F]),
      (Look.samsung, true) => hex([0x000000, 0x17171A, 0x252529, 0x34343A, 0x2E2E33, 0x77777D, 0xFAFAFA, 0xB0B0B6, 0x85858B]),
      (Look.samsung, false) => hex([0xF1F1F3, 0xFCFCFD, 0xEBEBEF, 0xDFDFE4, 0xE3E3E7, 0x8B8B90, 0x101012, 0x5C5C61, 0x8C8C91]),
      (Look.minimal, true) => hex([0x0C0C0C, 0x0C0C0C, 0x1A1A1A, 0x262626, 0x2A2A2A, 0x707070, 0xF2F2F2, 0xA6A6A6, 0x757575]),
      (Look.minimal, false) => hex([0xFFFFFF, 0xFFFFFF, 0xF4F4F4, 0xEAEAEA, 0xE4E4E4, 0x8F8F8F, 0x111111, 0x5C5C5C, 0x8C8C8C]),
      (Look.brutalist, true) => hex([0x0A0A0A, 0x161616, 0x262626, 0x3A3A3A, 0xF2F2F2, 0xF2F2F2, 0xFFFFFF, 0xC4C4C4, 0x8C8C8C]),
      (Look.brutalist, false) => hex([0xEFEFEF, 0xFFFFFF, 0xE4E4E4, 0xD0D0D0, 0x111111, 0x111111, 0x000000, 0x3D3D3D, 0x6B6B6B]),
      (Look.romantic, true) => [n(0.075, 0.24), n(0.115, 0.21), n(0.155, 0.19), n(0.20, 0.16), n(0.27, 0.15), n(0.50, 0.10), n(0.93, 0.19), n(0.77, 0.12), n(0.57, 0.09)],
      (Look.romantic, false) => [n(0.955, 0.40), n(0.99, 0.44), n(0.925, 0.31), n(0.89, 0.26), n(0.86, 0.26), n(0.55, 0.12), n(0.15, 0.22), n(0.34, 0.12), n(0.52, 0.09)],
    };
    final surface = neutrals[1], surfaceHi = neutrals[2], text = neutrals[6];
    // Accent families: soft tonal pairs, or each look's own way with a full-strength color.
    (Color, Color, Color, Color) family(int hex) {
      final seed = Color(0xFF000000 | hex);
      switch (look) {
        case Look.material:
          return _family(hex, dark);
        case Look.romantic:
          final accent = _legible(seed, surfaceHi);
          final (_, _, container, on) = _family(hex, dark);
          return (accent, inkOn(accent), container, on);
        case Look.brutalist when _hsl(hex).saturation < 0.08: // black turns white in dark mode, like the outlines
          return (text, inkOn(text), text, inkOn(text));
        case Look.brutalist:
          final accent = _legible(seed, surfaceHi);
          return (accent, inkOn(accent), seed, inkOn(seed));
        case Look.apple || Look.samsung || Look.minimal:
          // A grey seed means "no color": the text's own black or white.
          final accent = _hsl(hex).saturation < 0.08 ? text : _legible(seed, surfaceHi);
          final container = Color.lerp(surface, accent, dark ? 0.22 : 0.12)!;
          return (accent, inkOn(accent), container, _legible(accent, container));
      }
    }

    final pri = family(p.primary);
    final sec = family(p.secondary);
    final ter = family(0x9FD9C2); // fixed mint tertiary
    final dan = family(0xE5484D);
    final suc = family(0x30A46C);
    final war = family(0xE09B13);
    final page = switch ((p.pageTheme, dark)) {
      (PageTheme.auto, true) || (PageTheme.night, _) => (n(0.085, 0.10), n(0.86, 0.06), n(0.62, 0.05), true),
      (PageTheme.black, _) => (const Color(0xFF000000), const Color(0xFFD9D6D0), const Color(0xFF85858A), true),
      (PageTheme.sepia, _) => (const Color(0xFFF4ECD8), const Color(0xFF433422), const Color(0xFF8B7860), false),
      _ => (n(0.99, 0.2), n(0.14, 0.1), n(0.45, 0.05), false),
    };
    return Palette(
      look: look,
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
      // The highlighted sentence uses it over the page, so in Brutalist it stays the pure color.
      secondary: look == Look.brutalist ? Color(0xFF000000 | p.secondary) : sec.$1,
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

  /// Corner radius of a container that is [r] in Material.
  double r(double r) => switch (look) {
        Look.material => r,
        Look.apple => r * 0.75,
        Look.samsung => r * (r >= 16 ? 1.3 : 1),
        Look.minimal => math.min(r * 0.4, 8),
        Look.brutalist => 0,
        Look.romantic => r * 1.2,
      };

  /// Corner radius of controls: buttons, chips, text fields, navigation.
  double get ctl => switch (look) {
        Look.material || Look.samsung || Look.romantic => 999,
        Look.apple => 10,
        Look.minimal => 6,
        Look.brutalist => 0,
      };

  String get uiFont => switch (look) {
        Look.apple => 'Inter',
        Look.brutalist => 'Space Grotesk',
        _ => 'Figtree',
      };

  /// Page titles and section headings.
  String get headFont => look == Look.romantic ? 'Crimson Text' : uiFont;

  TextStyle get sectionStyle => TextStyle(fontFamily: headFont, fontSize: look == Look.romantic ? 22 : 18, fontWeight: FontWeight.bold, color: text);

  /// Story titles.
  String get titleFont => switch (look) {
        Look.minimal || Look.brutalist => uiFont,
        Look.romantic => 'Crimson Text',
        _ => 'PT Serif',
      };

  /// A card's border at rest.
  BorderSide get edge => switch (look) {
        Look.material || Look.samsung => BorderSide.none,
        Look.brutalist => BorderSide(color: outline, width: 2),
        _ => BorderSide(color: border),
      };

  /// Brutalist outlines every filled block; the other looks leave it alone.
  Border? get outlined => look == Look.brutalist ? Border.fromBorderSide(edge) : null;

  /// A card: surface, corners, edge and depth of the look. [side] replaces the edge (a selected card).
  BoxDecoration card({BorderSide? side}) => BoxDecoration(
        color: surface,
        borderRadius: BorderRadius.circular(r(20)),
        border: Border.fromBorderSide(side ?? edge),
        boxShadow: switch (look) {
          Look.brutalist => [BoxShadow(color: outline, offset: const Offset(4, 4))],
          Look.romantic => [BoxShadow(color: primary.withValues(alpha: dark ? 0.10 : 0.14), offset: const Offset(0, 6), blurRadius: 18, spreadRadius: -4)],
          _ => null,
        },
      );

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
    final pill = RoundedRectangleBorder(borderRadius: BorderRadius.circular(ctl));
    // Apple and Samsung: a raised segment on a grey track, plain switches.
    final track = look == Look.apple || look == Look.samsung;
    final plainSwitch = track || look == Look.minimal || look == Look.brutalist;
    final brutal = look == Look.brutalist;
    final panelSide = brutal ? edge : BorderSide.none;
    final label = TextStyle(fontFamily: uiFont, fontSize: 14, fontWeight: FontWeight.w600);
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
        style: ButtonStyle(shape: WidgetStatePropertyAll(pill),
          textStyle: WidgetStatePropertyAll(label),
          minimumSize: buttonSize,
          side: brutal ? WidgetStatePropertyAll(edge) : null,
        ),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: ButtonStyle(
          shape: WidgetStatePropertyAll(pill),
          textStyle: WidgetStatePropertyAll(label),
          minimumSize: buttonSize,
          side: WidgetStatePropertyAll(BorderSide(color: outline)),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: ButtonStyle(shape: WidgetStatePropertyAll(pill), textStyle: WidgetStatePropertyAll(label)),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: surfaceHi,
        hintStyle: TextStyle(color: subtle),
        border: OutlineInputBorder(borderRadius: BorderRadius.circular(ctl), borderSide: BorderSide.none),
        enabledBorder: brutal ? OutlineInputBorder(borderRadius: BorderRadius.zero, borderSide: edge) : null,
        contentPadding: const EdgeInsets.symmetric(horizontal: 20, vertical: 14),
      ),
      // Phones are narrow: tighter segments so labels like "Comfortable" stay on one line.
      segmentedButtonTheme: SegmentedButtonThemeData(
        style: ButtonStyle(
          padding: const WidgetStatePropertyAll(EdgeInsets.symmetric(horizontal: 8)),
          textStyle: WidgetStatePropertyAll(label.copyWith(fontSize: 13)),
          visualDensity: VisualDensity.compact,
          shape: WidgetStatePropertyAll(pill),
          side: brutal ? WidgetStatePropertyAll(edge) : (track ? const WidgetStatePropertyAll(BorderSide.none) : null),
          foregroundColor: track ? WidgetStatePropertyAll(text) : null,
          backgroundColor: track
              ? WidgetStateProperty.resolveWith((s) => !s.contains(WidgetState.selected) ? text.withValues(alpha: 0.08) : (dark ? text.withValues(alpha: 0.28) : const Color(0xFFFFFFFF)))
              : null,
        ),
      ),
      navigationBarTheme: NavigationBarThemeData(
        backgroundColor: surface,
        // iOS and Minimal mark the tab with the icon alone.
        indicatorColor: look == Look.apple || look == Look.minimal ? Colors.transparent : secondaryContainer,
        indicatorShape: look == Look.material ? null : pill,
        labelTextStyle: WidgetStatePropertyAll(label.copyWith(fontSize: 12, color: text)),
      ),
      navigationRailTheme: NavigationRailThemeData(
        backgroundColor: surface,
        // iOS and Minimal mark the tab with the icon alone.
        indicatorColor: look == Look.apple || look == Look.minimal ? Colors.transparent : secondaryContainer,
        indicatorShape: look == Look.material ? null : pill,
        selectedLabelTextStyle: label.copyWith(fontSize: 12, color: text),
        unselectedLabelTextStyle: label.copyWith(fontSize: 12, color: muted),
      ),
      cardTheme: CardThemeData(color: surface, elevation: 0, shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(r(20)), side: edge)),
      iconButtonTheme: look == Look.material ? null : IconButtonThemeData(style: ButtonStyle(shape: WidgetStatePropertyAll(pill))),
      switchTheme: plainSwitch
          ? SwitchThemeData(
              // An invisible icon keeps the thumb its full size when off.
              thumbIcon: const WidgetStatePropertyAll(Icon(Icons.circle, color: Colors.transparent)),
              thumbColor: WidgetStateProperty.resolveWith((s) => s.contains(WidgetState.selected) ? onPrimary : (brutal ? outline : const Color(0xFFFFFFFF))),
              trackColor: WidgetStateProperty.resolveWith((s) => s.contains(WidgetState.selected) ? primary : (brutal ? surface : outline.withValues(alpha: 0.6))),
              trackOutlineColor: WidgetStatePropertyAll(brutal ? outline : Colors.transparent),
            )
          : null,
      chipTheme: look == Look.material ? null : ChipThemeData(shape: pill, side: brutal ? edge : null),
      floatingActionButtonTheme: look == Look.material
          ? null
          : FloatingActionButtonThemeData(shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(r(16)), side: panelSide)),
      dialogTheme: look == Look.material ? null : DialogThemeData(shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(r(28)), side: panelSide)),
      popupMenuTheme: look == Look.material ? null : PopupMenuThemeData(shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(r(12)), side: panelSide)),
      dividerTheme: DividerThemeData(color: border, space: 1),
      bottomSheetTheme: BottomSheetThemeData(
        backgroundColor: surfaceHi,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.vertical(top: Radius.circular(r(28))), side: panelSide),
      ),
      snackBarTheme: SnackBarThemeData(
        backgroundColor: text,
        contentTextStyle: TextStyle(fontFamily: uiFont, color: bg),
        behavior: SnackBarBehavior.floating,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(r(12)), side: panelSide),
      ),
    );
  }

  /// The same palette re-based on the reading page colors, for controls drawn over the page
  /// (port of desktop `Theme::for_page`).
  Palette forPage() {
    Color mix(double f) => Color.lerp(pageBg, pageText, f)!;
    return Palette(
      look: look,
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

/// [seed] made darker (on light) or lighter (on dark) until it reads as text on [bg].
Color _legible(Color seed, Color bg) {
  final step = contrast(bg, const Color(0xFF000000)) > contrast(bg, const Color(0xFFFFFFFF)) ? -0.01 : 0.01;
  final c = HSLColor.fromColor(seed);
  var l = c.lightness;
  while (contrast(c.withLightness(l).toColor(), bg) < 4.6 && l > 0 && l < 1) {
    l = (l + step).clamp(0, 1);
  }
  return c.withLightness(l).toColor();
}

/// Black or white, whichever reads better on [bg].
Color inkOn(Color bg) => contrast(const Color(0xFFFFFFFF), bg) >= 4.5 ? const Color(0xFFFFFFFF) : const Color(0xFF000000);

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
