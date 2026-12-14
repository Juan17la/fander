import 'package:fander/pages/reader.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('lineCut moves a page edge up to a line boundary', (tester) async {
    final key = GlobalKey();
    // 20 px lines (size 10 × height 2); the paragraph starts 50 px down.
    await tester.pumpWidget(Directionality(
      textDirection: TextDirection.ltr,
      child: Align(
        alignment: Alignment.topLeft,
        child: SizedBox(
          key: key,
          width: 100,
          height: 400,
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            const SizedBox(height: 50),
            Text('word ' * 20, style: const TextStyle(fontSize: 10, height: 2)),
          ]),
        ),
      ),
    ));
    final box = key.currentContext!.findRenderObject() as RenderBox;
    expect(lineCut(box, 95, [5]), 90); // mid second line: cut above it
    expect(lineCut(box, 110, [5]), 110); // exactly on a boundary: kept
    expect(lineCut(box, 20, [5]), 20); // above the text: unchanged
  });
}
