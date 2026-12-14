// Mirrors desktop library `matches`.
import 'package:fander/pages/library.dart';
import 'package:fander/src/rust/api/fander.dart';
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
}
