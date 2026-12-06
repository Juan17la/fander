// Mirrors merges_styles_and_mark in crates/desktop/src/widgets.rs.
import 'package:fander/pages/reader.dart';
import 'package:fander/src/rust/api/fander.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  test('runs split at style and highlight boundaries', () {
    final b = BlockView(
      kind: BlockKind.para,
      text: '0123456789',
      styles: [StyledSpan(span: Span(start: 2, end: 6), bold: false, italic: true)],
      sentences: const [],
    );
    final r = runs(b, Span(start: 4, end: 10), const Color(0xFFFF0000));
    expect(r.map((s) => s.text), ['01', '23', '45', '6789']);
    expect(r[0].style!.fontStyle, isNull);
    expect([r[1].style!.fontStyle, r[1].style!.backgroundColor], [FontStyle.italic, isNull]);
    expect([r[2].style!.fontStyle, r[2].style!.backgroundColor], [FontStyle.italic, isNotNull]);
    expect([r[3].style!.fontStyle, r[3].style!.backgroundColor], [isNull, isNotNull]);
    expect(runs(BlockView(kind: BlockKind.para, text: '', styles: const [], sentences: const []), null, const Color(0x00000000)), isEmpty);
  });
}
