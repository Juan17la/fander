// The Lists tab, a group's page, the list page's unknown totals and the AO3 story actions, with a
// stand-in for the Rust bridge (it can't run in widget tests).
import 'dart:async';
import 'dart:typed_data';

import 'package:fander/app_state.dart';
import 'package:fander/main.dart';
import 'package:fander/pages/ao3_account.dart';
import 'package:fander/pages/author.dart';
import 'package:fander/pages/details.dart';
import 'package:fander/pages/library.dart';
import 'package:fander/pages/list.dart';
import 'package:fander/pages/lists.dart';
import 'package:fander/pages/reader_sheets.dart';
import 'package:fander/src/rust/api/fander.dart';
import 'package:fander/src/rust/frb_generated.dart';
import 'package:fander/theme.dart';
import 'package:fander/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

const _home = 'https://archiveofourown.org/users/tester';

StoryPreview work(int i) => StoryPreview(
      url: 'https://archiveofourown.org/works/sample_$i', // "sample_": the details page asks no comments
      site: ao3Site, title: 'Story $i', author: 'someone', summary: '', fandoms: const [], tags: const [], rating: '',
      words: 1000, chapters: '1/1', status: 'Complete', likes: 0, reads: 0, updated: '', facts: const [], cover: '',
      language: '', warnings: const [], category: '', comments: 0, bookmarks: 0,
    );

BookEntry book(int id) => BookEntry(
      id: id, title: 'Book $id', author: 'A', site: 'fanfiction.net', fandoms: const [], tags: const [], summary: '', rating: '',
      status: '', chapters: 1, words: 1, sourceUrl: null, path: '', chapter: 0, block: 0, progress: 0, likes: 0, reads: 0, cover: '',
    );

class FakeApi extends ListsApi {
  FakeApi({this.works = const [], this.total = 0, this.hasMore = false, this.error});
  final List<StoryPreview> works;
  final int total;
  final bool hasMore;
  final String? error;
  Completer<bool>? marking;

  @override
  List<ListLink> myLists() => const [
        ListLink(url: '$_home/bookmarks', site: ao3Site, kind: 'Bookmarks'),
        ListLink(url: '$_home/readings?show=to-read', site: ao3Site, kind: 'Marked for later'),
        ListLink(url: '$_home/readings', site: ao3Site, kind: 'History'),
        ListLink(url: '$_home/subscriptions', site: ao3Site, kind: 'Subscriptions'),
      ];

  @override
  Future<ListResults> listWorks(String url, int page) async {
    if (error != null) throw error!;
    return ListResults(name: '', owner: '', works: works, total: total, hasMore: hasMore);
  }

  @override
  Future<bool> markForLater(String url, bool later) => (marking = Completer<bool>()).future;

  @override
  Future<AuthorProfile> profile(String author) async =>
      AuthorProfile(user: author, title: '', bio: '', subscribed: false, worksUrl: '$_home/works', bookmarksUrl: '$_home/bookmarks');

  @override
  Future<SearchResults> authorWorks(String site, String author, int page) async => const SearchResults(works: [], total: 0, hasMore: false, hidden: 0);

  @override
  Future<List<ListHit>> authorLists(String site, String author) async => const [];
}

/// Covers ask core for their drawing; everything else here goes through [FakeApi].
class _Bridge implements RustLibApi {
  @override
  CoverArtView crateApiFanderCoverArt({required String fandom, required String title}) => const CoverArtView(svg: '', hue: 200, shade: 0);

  @override
  Future<void> crateApiFanderLogOutAo3() async {}

  @override
  Future<void> crateApiFanderSetSetting({required String key, required String value}) async {}

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

AppState state({List<BookEntry> books = const [], List<GroupEntry> groups = const []}) => AppState(Prefs()..readAloud = false, books, groups);

Future<void> pump(WidgetTester tester, AppState s, Widget page) => tester.pumpWidget(AppScope(
      state: s,
      child: MaterialApp(theme: Palette.from(s.prefs, systemDark: false).toThemeData(), home: Scaffold(body: page)),
    ));

/// A 360 px wide phone with larger text.
void smallPhone(WidgetTester tester) {
  tester.view.physicalSize = const Size(1080, 2340);
  tester.view.devicePixelRatio = 3;
  tester.platformDispatcher.textScaleFactorTestValue = 1.3;
  addTearDown(tester.view.reset);
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
}

void main() {
  setUpAll(() => RustLib.initMock(api: _Bridge()));
  tearDown(() => listsApi = const ListsApi());

  test('list counts never say 0 when AO3 gives no total', () {
    expect(listCount(1234, 20, hasMore: true), '1.2k works');
    expect(listCount(0, 20, hasMore: true), isNull, reason: 'more to load, total unknown');
    expect(listCount(0, 5, hasMore: false), '5 works', reason: 'all loaded: that is the count');
    expect(listCount(0, 0, hasMore: false), isNull);
    expect(listCount(1, 1, hasMore: false, wattpad: true), '1 story');
  });

  test('Download all asks first for long or uncounted lists', () {
    expect(downloadAllPrompt(10, wattpad: false), isNull);
    final (title, text) = downloadAllPrompt(40, wattpad: false)!;
    expect(title, 'Download all 40 stories?');
    expect(text, contains('4 minutes'));
    final (unknown, why) = downloadAllPrompt(null, wattpad: false)!;
    expect(unknown, 'Download the whole list?');
    expect(why, contains("AO3 doesn't say how many"));
    expect((ListDownload('u', 'n', 0)..done = 3).progress, '3 so far');
    expect((ListDownload('u', 'n', 40)..done = 3).progress, '3 of 40');
  });

  test('log-in errors and empty lists', () {
    expect(needsLogIn('Your AO3 log-in has expired. Log in again in Settings.'), isTrue);
    expect(needsLogIn('Log in to AO3 in Settings first.'), isTrue);
    expect(needsLogIn('AO3 is busy. Try again in a minute.'), isFalse);
    expect(emptyListText('History', 0), contains('history is turned on'));
    expect(emptyListText('Marked for later', 0), contains('history is turned on'));
    expect(emptyListText('Collection', 5), contains('hidden from guests'));
    expect(emptyListText('Series', 0), 'Nothing in this list yet.');
  });

  testWidgets('five tabs fit a 360 px phone with larger text', (tester) async {
    smallPhone(tester);
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        bottomNavigationBar: NavigationBar(destinations: [
          for (final (icon, selected, label) in shellTabs) NavigationDestination(icon: AppIcon(icon), selectedIcon: AppIcon(selected), label: label),
        ]),
      ),
    ));
    expect(find.text('Lists'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('Your AO3: a log-in card, then the lists as soon as logged in', (tester) async {
    smallPhone(tester);
    listsApi = FakeApi();
    final s = state();
    await pump(tester, s, ListsPage(onSearchCollections: () {}));
    expect(find.text('Log in to AO3 to see your bookmarks, history and subscriptions here.'), findsOneWidget);
    expect(find.text('Log in'), findsOneWidget);
    expect(find.text('Bookmarks'), findsNothing);
    expect(find.text('Groups are your own shelves. Put a story in as many as you like.'), findsOneWidget);
    expect(find.text('Search AO3 collections'), findsOneWidget);

    s.setAo3(true, 'tester');
    await tester.pump();
    for (final row in ['Bookmarks', 'Marked for later', 'History', 'Subscriptions', 'Collections', 'Series', 'Your profile']) {
      expect(find.text(row), findsOneWidget, reason: row);
    }
    expect(find.text('Log in'), findsNothing);

    s.setAo3(false);
    await tester.pump();
    expect(find.text('Bookmarks'), findsNothing);
    expect(find.text('Log in'), findsOneWidget);
  });

  testWidgets('the Library filters its stories, and shows and clears what is on', (tester) async {
    tester.view.physicalSize = const Size(800, 2400); // the whole sheet at once
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    BookEntry b(int id, String title, List<String> fandoms, double progress) => BookEntry(
          id: id, title: title, author: 'A', site: ao3Site, fandoms: fandoms, tags: const [], summary: '', rating: 'Mature',
          status: 'Complete', chapters: 1, words: id, sourceUrl: null, path: '', chapter: 0, block: 0, progress: progress, likes: 0, reads: 0, cover: '',
        );
    final s = state(books: [b(1, 'One', ['Naruto (Anime & Manga)'], 0), b(2, 'Two', ['Naruto'], 1), b(3, 'Three', ['Bleach'], 0)]);
    await pump(tester, s, const LibraryPage());
    await tester.tap(find.byTooltip('Filters'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Longest'));
    await tester.tap(find.text('Not started · 2'));
    await tester.pump();
    expect(find.text('Show 2 stories'), findsOneWidget);
    await tester.tap(find.text('Naruto · 2'));
    await tester.pump();
    await tester.tap(find.text('Show 1 story'));
    await tester.pumpAndSettle();
    expect(s.librarySort, 'longest');
    expect(find.text('1 found'), findsOneWidget);
    expect(find.text('Two'), findsNothing);

    await tester.tap(find.byTooltip('Remove Naruto'));
    await tester.pump();
    expect(find.text('2 found'), findsOneWidget);
    await tester.tap(find.text('Clear all'));
    await tester.pump();
    expect(find.text('All stories'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('a group opens with its stories, and Back returns to Lists', (tester) async {
    final s = state(
      books: [book(1), book(2), book(3)],
      groups: [GroupEntry(id: 7, name: 'Comfort reads', books: Int32List.fromList([1, 3]))],
    );
    await pump(tester, s, ListsPage(onSearchCollections: () {}));
    expect(find.text('2 stories'), findsOneWidget);
    expect(find.byTooltip('Options for Comfort reads'), findsOneWidget);

    await tester.tap(find.text('Comfort reads'));
    await tester.pumpAndSettle();
    expect(find.text('Your groups'), findsNothing);
    expect(find.text('Comfort reads'), findsOneWidget); // the page title
    expect(find.text('Book 1'), findsWidgets); // on the cover and under it
    expect(find.text('Book 2'), findsNothing);
    expect(find.byTooltip('Add stories'), findsOneWidget);
    expect(find.byTooltip('Select stories'), findsOneWidget);

    await tester.binding.handlePopRoute(); // system Back
    await tester.pumpAndSettle();
    expect(find.text('Your groups'), findsOneWidget);
  });

  testWidgets('the Library shows every story and no group chips', (tester) async {
    final s = state(books: [book(1), book(2)], groups: [GroupEntry(id: 7, name: 'Comfort reads', books: Int32List.fromList([1]))]);
    await pump(tester, s, LibraryPage(onAddStory: () {}));
    expect(find.text('Book 1'), findsWidgets);
    expect(find.text('Book 2'), findsWidgets);
    expect(find.byType(ChoiceChip), findsNothing);
    expect(find.text('Comfort reads'), findsNothing);
  });

  testWidgets('a personal list with no total: no count, honest Download all, Refresh', (tester) async {
    listsApi = FakeApi(works: [for (var i = 0; i < 20; i++) work(i)], hasMore: true);
    await pump(tester, state(), const ListPage(url: '$_home/bookmarks', kind: 'Bookmarks', site: ao3Site, name: 'Bookmarks', personal: true));
    await tester.pumpAndSettle();
    expect(find.textContaining(RegExp(r'\d works')), findsNothing);
    expect(find.byTooltip('Refresh'), findsOneWidget);
    expect(find.byTooltip('Open in browser'), findsOneWidget);

    await tester.tap(find.text('Download all as a group'));
    await tester.pumpAndSettle();
    expect(find.text('Download the whole list?'), findsOneWidget);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
  });

  testWidgets('an expired log-in offers Log in; an empty History explains why', (tester) async {
    listsApi = FakeApi(error: 'Your AO3 log-in has expired. Log in again in Settings.');
    await pump(tester, state(), const ListPage(url: '$_home/subscriptions', kind: 'Subscriptions', site: ao3Site, personal: true));
    await tester.pumpAndSettle();
    expect(find.text('Log in'), findsOneWidget);
    expect(find.text('Try again'), findsOneWidget);

    listsApi = FakeApi();
    await pump(tester, state(), const ListPage(key: ValueKey('history'), url: '$_home/readings', kind: 'History', site: ao3Site, personal: true));
    await tester.pumpAndSettle();
    expect(find.textContaining('history is turned on'), findsOneWidget);
  });

  testWidgets('Mark for later: logged out says so; logged in is busy, then undoable', (tester) async {
    final api = listsApi = FakeApi();
    final s = state();
    await pump(tester, s, ResultDetailsPage(result: work(1)));
    await tester.tap(find.text('Mark for later'));
    await tester.pump();
    expect(find.text('Log in to AO3 in Settings to mark stories for later.'), findsOneWidget);

    s.setAo3(true, 'tester');
    await tester.pump();
    await tester.tap(find.text('Mark for later'));
    await tester.pump();
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    api.marking!.complete(true);
    await tester.pump();
    expect(find.text('Marked for later'), findsOneWidget);

    await tester.tap(find.text('Marked for later'));
    await tester.pump();
    api.marking!.complete(true);
    await tester.pump();
    expect(find.text('Mark for later'), findsOneWidget);
    markedLater.clear();
  });

  testWidgets('logging out, or pasting a session, forgets what the last account did', (tester) async {
    listsApi = FakeApi();
    final s = state()..setAo3(true, 'tester');
    final url = work(1).url;
    markedLater[url] = true;
    subscribedTo[url] = true;
    kudosLeft.add(url);
    bookmarked.add(url);
    await pump(tester, s, const Ao3AccountPage());
    await tester.tap(find.text('Log out'));
    await tester.pumpAndSettle();
    expect([markedLater, subscribedTo, kudosLeft, bookmarked].every((m) => (m as dynamic).isEmpty), isTrue);
    await pump(tester, s, ResultDetailsPage(result: work(1)));
    expect(find.text('Mark for later'), findsOneWidget);

    markedLater[url] = true;
    tester.view.physicalSize = const Size(1080, 4800); // the whole log-in page, pasted session included
    addTearDown(tester.view.reset);
    await pump(tester, s, const Ao3AccountPage(key: ValueKey('again')));
    await tester.tap(find.text('Trouble logging in?'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField).last, 'abc');
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();
    expect(markedLater, isEmpty);
    expect((s.ao3, s.ao3User), (true, ''));
  });

  testWidgets('a session pasted by hand can mark for later and subscribe', (tester) async {
    forgetAo3Session();
    final api = listsApi = FakeApi();
    final s = state()..setAo3(true); // no user name
    await pump(tester, s, ResultDetailsPage(result: work(1)));
    await tester.tap(find.text('Mark for later'));
    await tester.pump();
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    api.marking!.complete(true);
    await tester.pump();
    expect(find.text('Marked for later'), findsOneWidget);
    markedLater.clear();

    await pump(tester, s, const AuthorPage(site: ao3Site, author: 'someone'));
    await tester.pumpAndSettle();
    expect(find.text('Subscribe'), findsOneWidget);
  });

  testWidgets('no Subscribe on your own profile', (tester) async {
    listsApi = FakeApi();
    await pump(tester, state()..setAo3(true, 'tester'), const AuthorPage(site: ao3Site, author: 'tester'));
    await tester.pumpAndSettle();
    expect(find.text('Bookmarks'), findsOneWidget);
    expect(find.text('Subscribe'), findsNothing);
  });
}
