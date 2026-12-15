// Mirrors roles_keep_contrast / hex_parsing in crates/desktop/src/theme.rs.
import 'package:fander/theme.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  test('every swatch keeps readable text on its roles, both themes', () {
    for (final (hex, name) in swatches) {
      for (final pref in [AppTheme.dark, AppTheme.light]) {
        final p = Prefs()
          ..primary = hex
          ..secondary = hex
          ..appTheme = pref;
        final t = Palette.from(p, systemDark: false);
        final at = '$name ${pref.name}';
        expect(contrast(t.text, t.bg), greaterThanOrEqualTo(7), reason: '$at text');
        expect(contrast(t.muted, t.surface), greaterThanOrEqualTo(4.5), reason: '$at muted');
        expect(contrast(t.onPrimary, t.primary), greaterThanOrEqualTo(4.5), reason: '$at onPrimary');
        expect(contrast(t.onPrimaryContainer, t.primaryContainer), greaterThanOrEqualTo(4.5), reason: '$at primary container');
        expect(contrast(t.onSecondaryContainer, t.secondaryContainer), greaterThanOrEqualTo(4.5), reason: '$at secondary container');
        expect(contrast(t.pageText, t.pageBg), greaterThanOrEqualTo(7), reason: '$at page');
      }
    }
  });

  test('hex parsing and stable covers', () {
    expect(parseHex('#5e5ce6'), 0x5E5CE6);
    expect(parseHex('12345'), isNull);
    expect(parseHex('zzzzzz'), isNull);
    expect(coverColors('abc'), coverColors('abc'));
  });
  test('book covers: same hash as desktop', () {
    expect(seedHash('abc'), 0x1A47E90B); // FNV-1a, as desktop seed_hash
    expect(ratingHue('Explicit'), 0.985);
    expect(ratingHue('Not Rated'), isNull);
  });
  test('default seeds resolve to the colors in DESIGN.md (parity with desktop)', () {
    String hex(Color c) => c.toARGB32().toRadixString(16).substring(2).toUpperCase();
    final light = Palette.from(Prefs()..appTheme = AppTheme.light, systemDark: false);
    final dark = Palette.from(Prefs()..appTheme = AppTheme.dark, systemDark: false);
    expect([hex(light.primary), hex(light.bg), hex(light.secondaryContainer), hex(light.text)], ['433EAC', 'F7F7FD', 'FBD0DF', '191825']);
    expect([hex(dark.primary), hex(dark.bg), hex(dark.surfaceHi), hex(dark.secondary)], ['A4A1F7', '0F0F15', '201F2B', 'F6A2C0']);
  });
}
