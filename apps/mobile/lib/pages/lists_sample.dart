// Debug builds only: invented AO3 lists, so the logged-in Lists screens can be seen without an AO3
// account. Run with `flutter run --dart-define=FANDER_SAMPLE_AO3=true`; it pretends to be logged in
// as "sample_reader". Release builds leave it out (`sampleAo3` is false there, so this is dropped).
// Only links and names with "sample_" in them are invented; everything else still asks AO3.

import 'package:flutter/foundation.dart';

import '../src/rust/api/fander.dart';
import 'lists.dart';

const sampleAo3 = kDebugMode && bool.fromEnvironment('FANDER_SAMPLE_AO3');
const sampleUser = 'sample_reader';
const _home = 'https://archiveofourown.org/users/$sampleUser';

StoryPreview _work(int i, {bool? later, bool? subscribed}) => StoryPreview(
      url: 'https://archiveofourown.org/works/sample_$i',
      site: ao3Site,
      title: const ['The Long Way Round', 'Paper Lanterns', 'Salt and Static', 'A Map of Small Hours', 'Second Spring'][i % 5],
      author: 'sample_author${i % 3 + 1}',
      summary: 'An invented story for trying out the Lists screens. Nothing here is real.',
      fandoms: const ['Sample Fandom'],
      tags: const ['Found Family', 'Slow Burn'],
      rating: const ['General Audiences', 'Teen And Up Audiences', 'Mature'][i % 3],
      words: 1200 + i * 3100,
      chapters: '${i % 7 + 1}/${i % 7 + 1}',
      status: i.isEven ? 'Complete' : 'In progress',
      likes: 40 + i * 13,
      reads: 900 + i * 210,
      updated: '2026-1${i % 3}-0${i % 9 + 1}',
      facts: ['${40 + i * 13} kudos', '${900 + i * 210} hits'],
      cover: '',
      language: 'English',
      warnings: const ['No Archive Warnings Apply'],
      category: 'Gen',
      comments: i,
      bookmarks: i * 2,
      markedForLater: later,
      subscribed: subscribed,
    );

ListResults _page(String name, int from, int count, {int total = 0, bool hasMore = false, bool? later, bool? subscribed}) => ListResults(
      name: name,
      owner: sampleUser,
      works: [for (var i = from; i < from + count; i++) _work(i, later: later, subscribed: subscribed)],
      total: total,
      hasMore: hasMore,
    );

ListHit _hit(String kind, String name, int works, {String owner = sampleUser}) => ListHit(
      url: kind == 'Author' ? 'https://archiveofourown.org/users/$name/works' : 'https://archiveofourown.org/${kind == 'Series' ? 'series' : 'collections'}/sample_${name.hashCode.abs()}',
      site: ao3Site,
      kind: kind,
      name: name,
      owner: owner,
      works: works,
    );

class SampleListsApi extends ListsApi {
  static const _wait = Duration(milliseconds: 600);

  @override
  List<ListLink> myLists() => const [
        ListLink(url: '$_home/bookmarks', site: ao3Site, kind: 'Bookmarks'),
        ListLink(url: '$_home/readings?show=to-read', site: ao3Site, kind: 'Marked for later'),
        ListLink(url: '$_home/readings', site: ao3Site, kind: 'History'),
        ListLink(url: '$_home/subscriptions', site: ao3Site, kind: 'Subscriptions'),
      ];

  @override
  Future<ListResults> listWorks(String url, int page) async {
    if (!url.contains('sample_')) return super.listWorks(url, page);
    await Future.delayed(_wait);
    // Bookmarks: two pages and no total, as AO3 gives none for the user's own lists. History is
    // empty, to show the hint about AO3's history setting.
    if (url.endsWith('/bookmarks')) return page == 1 ? _page('Bookmarks', 0, 20, hasMore: true) : _page('Bookmarks', 20, 5);
    if (url.contains('show=to-read')) return _page('Marked for later', 30, 3, later: true);
    if (url.endsWith('/readings')) return _page('History', 0, 0);
    if (url.endsWith('/subscriptions')) return _page('Subscriptions', 40, 4, subscribed: true);
    return _page('Sample list', 50, 6, total: 6);
  }

  @override
  Future<ListHits> userLists(String user, UserListKind kind, int page) async {
    if (!user.contains('sample_')) return super.userLists(user, kind, page);
    await Future.delayed(_wait);
    return ListHits(lists: switch (kind) {
      UserListKind.series => [_hit('Series', 'Lantern Nights', 3), _hit('Series', 'Small Hours', 5)],
      UserListKind.collections => [_hit('Collection', 'Sample Winter Exchange', 42)],
      UserListKind.subscribedSeries => [_hit('Series', 'Salt and Static Verse', 0, owner: 'sample_author2')],
      UserListKind.subscribedAuthors => [for (final a in ['sample_author1', 'sample_author3']) _hit('Author', a, 0, owner: a)],
    });
  }

  @override
  Future<AuthorProfile> profile(String author) async {
    if (!author.contains('sample_')) return super.profile(author);
    await Future.delayed(_wait);
    return AuthorProfile(
      user: author,
      title: '',
      bio: author == sampleUser
          ? 'Reading everything, writing sometimes.'
          : 'I write long, slow stories about people finding their way home.\n\nUpdates most weekends. '
              'Comments make my day, and I answer every one of them, even if it takes a while.\n\n'
              'Requests are closed for now. Thank you for reading, and for all the kudos!',
      subscribed: author == sampleUser ? null : false, // AO3 shows no Subscribe on your own profile
      worksUrl: 'https://archiveofourown.org/users/$author/works',
      bookmarksUrl: 'https://archiveofourown.org/users/$author/bookmarks',
    );
  }

  @override
  Future<SearchResults> authorWorks(String site, String author, int page) async {
    if (!author.contains('sample_')) return super.authorWorks(site, author, page);
    await Future.delayed(_wait);
    return SearchResults(works: [for (var i = 60; i < 65; i++) _work(i)], total: 5, hasMore: false, hidden: 0);
  }

  @override
  Future<List<ListHit>> authorLists(String site, String author) async =>
      author.contains('sample_') ? [_hit('Series', 'Lantern Nights', 3, owner: author)] : super.authorLists(site, author);

  @override
  Future<bool> markForLater(String url, bool later) async => url.contains('sample_') ? Future.delayed(_wait, () => true) : super.markForLater(url, later);

  @override
  Future<bool> subscribe(String url, bool on) async => url.contains('sample_') ? Future.delayed(_wait, () => true) : super.subscribe(url, on);
}
