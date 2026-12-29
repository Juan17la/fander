// Mirrors desktop library `matches`.
import 'package:fander/app_state.dart';
import 'package:fander/pages/library.dart';
import 'package:fander/update_check.dart';
import 'package:fander/src/rust/api/fander.dart';
import 'package:fander/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

BookEntry book({String title = 'T', List<String> tags = const [], List<String> fandoms = const []}) => BookEntry(
      id: 1, title: title, author: 'Less Wrong', site: 'fanfiction.net', fandoms: fandoms, tags: tags, summary: '', rating: '',
      status: '', chapters: 1, words: 1, sourceUrl: null, path: '', chapter: 0, block: 0, progress: 0, likes: 0, reads: 0, cover: '',
    );

void main() {
  test('search matches title, author, site, tags and fandoms', () {
    expect(bookMatches(book(), ''), isTrue);
    expect(bookMatches(book(title: 'Methods of Rationality'), 'rational'), isTrue);
    expect(bookMatches(book(), 'less'), isTrue);
    expect(bookMatches(book(), 'fanfiction'), isTrue);
    expect(bookMatches(book(tags: ['Harry/Hermione']), 'hermione'), isTrue);
    expect(bookMatches(book(fandoms: ['Harry Potter']), 'potter'), isTrue);
    expect(bookMatches(book(), 'naruto'), isFalse);
    expect(bookMatches(book(title: 'Methods of Rationality', fandoms: ['Harry Potter']), 'potter rational'), isTrue, reason: 'words in any order and field');
    expect(bookMatches(book(fandoms: ['Harry Potter']), 'potter naruto'), isFalse, reason: 'every word must match');
  });

  test('relationships are the leading tags; a trope with a slash is not one', () {
    expect(Fic.book(book(tags: ['A/B', 'C & D', 'Naruto', 'Action/Adventure'])).splitTags.$1, ['A/B', 'C & D']);
    expect(Fic.book(book(tags: ['A/B', 'Emotional Hurt/Comfort'])).splitTags.$1, ['A/B']);
    expect(Fic.book(book(tags: ['Hurt/Comfort', 'Fluff'])).splitTags.$1, isEmpty);
  });

  test('update messages and versions', () {
    expect(updateMessage('S', 10, 12), '"S": 2 new chapters.');
    expect(updateMessage('S', 10, 11), '"S": 1 new chapter.');
    expect(updateMessage('S', 10, 10), '"S" has no new chapters.');
    expect(updateMessage('S', null, 3), 'Updated "S".');
    expect(isNewer('0.10.0', '0.9.3'), isTrue);
    expect(isNewer('0.5.0', '0.5.0'), isFalse);
  });
}
