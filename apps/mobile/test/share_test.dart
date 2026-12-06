import 'package:fander/share.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('finds the link in shared text', () {
    expect(firstUrl('https://archiveofourown.org/works/16549325'), 'https://archiveofourown.org/works/16549325');
    expect(firstUrl('The Tale of the Musketeer - Chapter 1\nhttps://archiveofourown.org/works/16549325/chapters/1'),
        'https://archiveofourown.org/works/16549325/chapters/1');
    expect(firstUrl('Read this: https://www.fanfiction.net/s/5782108/1/ !'), 'https://www.fanfiction.net/s/5782108/1/');
    expect(firstUrl('no link here'), isNull);
    expect(firstUrl(null), isNull);
  });
}
