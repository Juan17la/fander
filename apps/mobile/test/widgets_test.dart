import 'package:fander/pages/author.dart';
import 'package:fander/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('result card labels: short site and rating names, readable dates', () {
    expect(shortSite('Archive of Our Own'), 'AO3');
    expect(shortSite('Wattpad'), 'Wattpad');
    expect(shortRating('Teen And Up Audiences'), 'Teen');
    expect(shortRating('Explicit'), 'Explicit');
    expect(dayLabel('2016-03-16'), '16 Mar 2016');
    expect(dayLabel('2024-12-01'), '1 Dec 2024');
    expect(dayLabel('sometime'), 'sometime');
  });

  test('only AO3 and Wattpad writers with a name get an author page', () {
    expect(hasAuthorPage('Archive of Our Own', 'Stand_of_Fish'), isTrue);
    expect(hasAuthorPage('Wattpad', 'Mendokusai_xxx'), isTrue);
    expect(hasAuthorPage('Archive of Our Own', 'Anonymous'), isFalse);
    expect(hasAuthorPage('fanfiction.net', 'someone'), isFalse);
    expect(hasAuthorPage('Wattpad', ''), isFalse);
  });
}
