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

  test('filters and order', () {
    BookEntry b(int id, String title, String status, List<String> fandoms, int words, double progress) => BookEntry(
          id: id, title: title, author: '', site: '', fandoms: fandoms, tags: const [], summary: '', rating: '', status: status,
          chapters: 1, words: words, sourceUrl: null, path: '', chapter: 0, block: 0, progress: progress, likes: 0, reads: 0, cover: '',
        );
    final books = [
      b(1, 'beta', 'Complete', ['Naruto (Anime & Manga)', 'Bleach'], 10, 0.5),
      b(2, 'Alpha', 'In progress', ['Naruto'], 30, 1),
      b(3, 'Gamma', '', ['Bleach'], 20, 0),
    ];
    List<int> show(Set<(Facet, String)> picked, [String sort = '']) {
      final out = books.where((b) => shelfKeeps(picked, b)).toList();
      sortShelf(out, sort);
      return [for (final b in out) b.id];
    }

    expect(show({}), [1, 2, 3]);
    expect(show({(Facet.fandom, 'Naruto')}), [1, 2], reason: "one fandom under two sites' names");
    expect(show({(Facet.reading, 'Reading'), (Facet.reading, 'Finished')}), [1, 2], reason: 'any of one kind');
    expect(show({(Facet.fandom, 'Bleach'), (Facet.status, 'Complete')}), [1], reason: 'all kinds');
    expect(show({}, 'title'), [2, 1, 3], reason: "case doesn't matter");
    expect(show({}, 'longest'), [2, 3, 1]);
    expect(Facet.fandom.choices(books), [('Bleach', 2), ('Naruto', 2)]);
    expect([for (final c in Facet.reading.choices(books)) c.$1], ['Not started', 'Reading', 'Finished']);
    // As core's `fandom_name`.
    for (final (tag, name) in [
      ('ハイスクール DxD - 石踏 一榮 | High School DxD - Ishibumi Ichiei', 'High School DxD'),
      ('Fate/stay night & Related Fandoms', 'Fate/stay night & Related Fandoms'),
      ('(untitled)', '(untitled)'),
    ]) {
      expect(fandomName(tag), name);
    }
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
