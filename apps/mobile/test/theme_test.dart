// Mirrors roles_keep_contrast / hex_parsing in crates/desktop/src/theme.rs.
import 'package:fander/theme.dart';
import 'package:fander/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  test("every color a look offers keeps readable text on its roles, both themes", () {
    for (final look in Look.values) {
      for (final (hex, _) in look.swatches) {
        for (final pref in [AppTheme.dark, AppTheme.light]) {
          final p = Prefs()
            ..look = look
            ..primary = hex
            ..secondary = hex
            ..appTheme = pref;
          final t = Palette.from(p, systemDark: false);
          final at = '${look.name} ${hex.toRadixString(16)} ${pref.name}';
          expect(contrast(t.text, t.bg), greaterThanOrEqualTo(7), reason: '$at text');
          expect(contrast(t.muted, t.surface), greaterThanOrEqualTo(4.5), reason: '$at muted');
          expect(contrast(t.onPrimary, t.primary), greaterThanOrEqualTo(4.5), reason: '$at onPrimary');
          expect(contrast(t.onPrimaryContainer, t.primaryContainer), greaterThanOrEqualTo(4.5), reason: '$at primary container');
          expect(contrast(t.onSecondaryContainer, t.secondaryContainer), greaterThanOrEqualTo(4.5), reason: '$at secondary container');
          expect(contrast(t.onDangerContainer, t.dangerContainer), greaterThanOrEqualTo(4.5), reason: '$at danger container');
          expect(contrast(t.pageText, t.pageBg), greaterThanOrEqualTo(7), reason: '$at page');
        }
      }
    }
  });

  test('each look offers its own colors and keeps the ones picked in it', () {
    for (final l in Look.values) {
      expect(l.swatches.map((s) => s.$1), containsAll({l.primary, l.secondary}), reason: l.name);
    }
    final p = Prefs()
      ..primary = 0xF5D98B
      ..setLook(Look.brutalist);
    expect((p.primary, p.secondary), (0x2B3BFF, 0xFFD60A));
    p
      ..primary = 0xFF3B1F
      ..setLook(Look.brutalist); // picking it again changes nothing
    expect(p.primary, 0xFF3B1F);
    p.setLook(Look.material);
    expect((p.primary, p.secondary), (0xF5D98B, 0xF7A8C4));
    expect(p.colorsOf(Look.brutalist), (0xFF3B1F, 0xFFD60A));
  });

  testWidgets('the style picker fits a narrow phone and every look builds', (tester) async {
    tester.view.physicalSize = const Size(340, 900);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    for (final look in Look.values) {
      Look? picked;
      final p = Prefs()..setLook(look);
      await tester.pumpWidget(MaterialApp(
        theme: Palette.from(p, systemDark: false).toThemeData(),
        home: Scaffold(
          body: SingleChildScrollView(
            child: Column(children: [
              LookPicker(prefs: p, onPick: (l) => picked = l),
              Switch(value: false, onChanged: (_) {}),
              FilledButton(onPressed: () {}, child: const Text('Go')),
              const TextField(),
            ]),
          ),
        ),
      ));
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull, reason: look.name);
      await tester.tap(find.text('Brutalist'));
      expect(picked, Look.brutalist);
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
