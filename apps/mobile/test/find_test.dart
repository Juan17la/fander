// The Find page's filters against a stand-in for the Rust bridge, which can't run in widget tests.
// The stand-in mirrors `Search::for_sites`, `is_empty`, `number_range` and `date_range` closely
// enough for the page; core's own tests cover the real ones.
import 'package:fander/app_state.dart';
import 'package:fander/pages/find.dart';
import 'package:fander/src/rust/api/fander.dart';
import 'package:fander/src/rust/frb_generated.dart';
import 'package:fander/theme.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

const ao3 = 'Archive of Our Own';

class FakeApi implements RustLibApi {
  final settings = <String, String?>{};
  final searched = <(String, SearchQuery)>[];
  final failing = <String>{};

  @override
  dynamic noSuchMethod(Invocation i) => throw UnimplementedError('${i.memberName}');

  @override
  List<SiteInfo> crateApiFanderSearchSites() => const [SiteInfo(name: ao3), SiteInfo(name: 'Wattpad')];
  @override
  List<(String, String)> crateApiFanderSearchSorts() => const [('Best match', '_score'), ('Popular', 'kudos_count')];
  @override
  List<(String, String)> crateApiFanderSearchAo3Sorts() => const [('Best match', '_score'), ('Title', 'title_to_sort_on'), ('Kudos', 'kudos_count')];
  @override
  List<(String, String)> crateApiFanderSearchSortDirections() => const [('Descending', 'desc'), ('Ascending', 'asc')];
  @override
  List<(String, String)> crateApiFanderSearchWarnings() => const [('Chose not to warn', '14'), ('No warnings apply', '16')];
  @override
  List<(String, String)> crateApiFanderSearchCategories() => const [('F/F', '116'), ('M/M', '23')];
  @override
  List<(String, String)> crateApiFanderSearchCompletion() => const [('Any', ''), ('Complete', 'T'), ('In progress', 'F')];
  @override
  List<(String, String)> crateApiFanderSearchLanguages() => const [('English', 'en'), ('Español', 'es')];
  @override
  List<(String, String)> crateApiFanderSearchAo3Languages() => const [('English', 'en'), ('Español', 'es'), ('Latina', 'la')];
  @override
  List<(String, String)> crateApiFanderSearchLengths() => const [('Any', ''), ('Under 10k', '<10000')];
  @override
  List<(String, String)> crateApiFanderSearchCrossovers() => const [('Include', ''), ('Leave out', 'F'), ('Only', 'T')];
  @override
  String? crateApiFanderNumberRange({required String text}) {
    final t = text.replaceAll(RegExp(r'[\s,]'), '');
    return t.isEmpty || RegExp(r'^([<>]?\d+|\d+\+|\d+-\d+)$').hasMatch(t) ? t : null;
  }

  @override
  String? crateApiFanderDateRange({required String text}) => text.trim().isEmpty || RegExp(r'^[<>]?\s*\d+\s*(hour|day|week|month|year)s?(\s*ago)?$').hasMatch(text.trim()) ? text.trim() : null;
  @override
  SearchQuery crateApiFanderSearchForSites({required SearchQuery query, required List<String> sites}) {
    final q = query;
    if (sites.every((s) => s == ao3)) return q;
    return SearchQuery(
      words: q.words,
      title: '',
      creators: '',
      fandom: q.fandom,
      relationship: q.relationship,
      characters: q.characters,
      tags: q.tags,
      rating: q.rating == 'Not Rated' ? '' : q.rating,
      complete: q.complete,
      singleChapter: false,
      warnings: const [],
      categories: const [],
      sort: crateApiFanderSearchSorts().any((s) => s.$2 == q.sort) ? q.sort : '',
      sortDirection: '',
      exclude: q.exclude,
      language: crateApiFanderSearchLanguages().any((l) => l.$2 == q.language) ? q.language : '',
      length: q.length,
      crossover: '',
      hideAuthors: q.hideAuthors,
      hideWords: q.hideWords,
      hits: '',
      kudos: '',
      comments: '',
      bookmarks: '',
      updated: '',
    );
  }

  @override
  bool crateApiFanderSearchIsEmpty({required SearchQuery query}) {
    final q = query;
    return [
          q.words,
          q.title,
          q.creators,
          q.fandom,
          q.relationship,
          q.characters,
          q.tags,
          q.rating,
          q.complete,
          q.exclude,
          q.language,
          q.length,
          q.hits,
          q.kudos,
          q.comments,
          q.bookmarks,
          q.updated,
          q.crossover,
        ].every((f) => f.trim().isEmpty) &&
        !q.singleChapter &&
        q.warnings.isEmpty &&
        q.categories.isEmpty;
  }

  @override
  Future<String?> crateApiFanderGetSetting({required String key}) async => settings[key];
  @override
  Future<void> crateApiFanderSetSetting({required String key, required String value}) async => settings[key] = value;
  @override
  String? crateApiFanderAsLink({required String text}) => null;
  @override
  ListLink? crateApiFanderAsList({required String text}) => null;
  @override
  Future<SearchResults> crateApiFanderSearchSite({required String site, required SearchQuery query, required int page}) async {
    searched.add((site, query));
    if (failing.contains(site)) throw '$site is down.';
    return const SearchResults(works: [], total: 0, hasMore: false, hidden: 0);
  }
}

final api = FakeApi();

void main() {
  setUpAll(() => RustLib.initMock(api: api));
  setUp(() {
    api.settings.clear();
    api.searched.clear();
    api.failing.clear();
  });

  Future<void> pumpFind(WidgetTester tester, {String? sites, Size size = const Size(800, 3000), double scale = 1}) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    api.settings['search_sites'] = sites;
    final state = AppState(Prefs(), [], []);
    await tester.pumpWidget(const SizedBox()); // a fresh page, reading the setting again
    await tester.pumpWidget(
      AppScope(
        state: state,
        child: MaterialApp(
          theme: Palette.from(state.prefs, systemDark: false).toThemeData(),
          builder: (c, child) => MediaQuery(
            data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)),
            child: child!,
          ),
          home: const Scaffold(body: FindPage()),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }

  Finder sheetList() => find.descendant(of: find.byType(BottomSheet), matching: find.byType(Scrollable)).first;

  Future<void> openFilters(WidgetTester tester) async {
    await tester.tap(find.byType(ActionChip).first);
    await tester.pumpAndSettle();
  }

  /// Scrolls the sheet to `f` and taps it.
  Future<void> tapInSheet(WidgetTester tester, Finder f) async {
    await tester.scrollUntilVisible(f, 200, scrollable: sheetList());
    await tester.ensureVisible(f);
    await tester.pumpAndSettle();
    await tester.tap(f);
    await tester.pumpAndSettle();
  }

  Future<void> typeKudos(WidgetTester tester, String text) async {
    await tapInSheet(tester, find.text('Popularity'));
    final box = find.widgetWithText(TextField, 'e.g. 1000+ or 100-500').first;
    await tester.scrollUntilVisible(box, 200, scrollable: sheetList());
    await tester.enterText(box, text);
    await tester.pumpAndSettle();
  }

  Future<void> searchFromSheet(WidgetTester tester) async {
    await tester.tap(find.descendant(of: find.byType(BottomSheet), matching: find.widgetWithText(FilledButton, 'Search')));
    await tester.pumpAndSettle();
  }

  bool siteOn(WidgetTester tester, String name) => tester.widget<FilterChip>(find.widgetWithText(FilterChip, name)).selected;

  test('AO3 alone unless the user saved a choice', () {
    const offered = [ao3, 'Wattpad'];
    expect(chosenSites(null, offered), {ao3});
    expect(chosenSites('', offered), {ao3});
    expect(chosenSites('Wattpad', offered), {'Wattpad'});
    expect(chosenSites('$ao3,Wattpad', offered), {ao3, 'Wattpad'});
    expect(chosenSites('Gone', offered), {ao3}, reason: 'a site no longer offered');
  });

  testWidgets('AO3 alone shows every filter; with Wattpad, the shared ones and a way back', (tester) async {
    await pumpFind(tester);
    expect([siteOn(tester, 'AO3'), siteOn(tester, 'Wattpad')], [true, false]);
    await openFilters(tester);
    expect(find.text('Search only AO3 to use all of its filters.'), findsNothing);
    for (final label in ['Title', 'Author', 'Not Rated', 'Warnings', 'Category', 'Crossovers', 'One chapter only', 'Updated', 'Popularity', 'Direction']) {
      await tester.scrollUntilVisible(find.text(label).first, 200, scrollable: sheetList());
      expect(find.text(label), findsWidgets, reason: label);
    }

    await pumpFind(tester, sites: '$ao3,Wattpad');
    expect([siteOn(tester, 'AO3'), siteOn(tester, 'Wattpad')], [true, true], reason: 'saved sites respected');
    await openFilters(tester);
    expect(find.text('Search only AO3 to use all of its filters.'), findsOneWidget);
    await tester.scrollUntilVisible(find.text('Hide authors'), 200, scrollable: sheetList());
    for (final label in ['Title', 'Not Rated', 'Warnings', 'Category', 'Crossovers', 'One chapter only', 'Popularity', 'Direction']) {
      expect(find.text(label), findsNothing, reason: label);
    }
    await tester.scrollUntilVisible(find.text('Only AO3'), -300, scrollable: sheetList());
    await tester.tap(find.text('Only AO3'));
    await tester.pumpAndSettle();
    expect(find.text('Warnings'), findsOneWidget);
    expect(api.settings['search_sites'], ao3);
  });

  testWidgets('AO3-only filters are kept but not sent while Wattpad is on', (tester) async {
    await pumpFind(tester);
    await tester.enterText(find.byType(TextField).first, 'magic');
    await openFilters(tester);
    await tapInSheet(tester, find.widgetWithText(FilterChip, 'M/M'));
    await typeKudos(tester, '1000+');
    await searchFromSheet(tester);
    expect(api.searched.single.$1, ao3);
    expect(
      [api.searched.single.$2.kudos, api.searched.single.$2.categories],
      [
        '1000+',
        ['23'],
      ],
    );
    expect(find.widgetWithText(InputChip, 'Kudos 1000+'), findsOneWidget);
    expect(find.widgetWithText(InputChip, 'M/M'), findsOneWidget);
    expect(find.text('Filters · 2'), findsOneWidget);

    api.searched.clear();
    await tester.tap(find.widgetWithText(FilterChip, 'Wattpad'));
    await tester.pumpAndSettle();
    expect(api.searched.map((s) => s.$1).toSet(), {ao3, 'Wattpad'}, reason: 'turning a site on searches again');
    for (final (_, q) in api.searched) {
      expect([q.words, q.kudos, q.categories], ['magic', '', isEmpty]);
    }
    expect(find.byType(InputChip), findsNothing);
    expect(find.text('Filters'), findsOneWidget);

    api.searched.clear();
    await tester.tap(find.widgetWithText(FilterChip, 'Wattpad'));
    await tester.pumpAndSettle();
    expect(api.searched.single.$2.kudos, '1000+', reason: 'back when AO3 is alone again');
    expect(find.widgetWithText(InputChip, 'Kudos 1000+'), findsOneWidget);
  });

  testWidgets('Clear all empties the filters, not the search words', (tester) async {
    await pumpFind(tester);
    await tester.enterText(find.byType(TextField).first, 'magic');
    await openFilters(tester);
    await tapInSheet(tester, find.widgetWithText(ChoiceChip, 'Teen'));
    await tapInSheet(tester, find.widgetWithText(FilterChip, 'No warnings apply'));
    await typeKudos(tester, '50-500');
    await searchFromSheet(tester);
    expect(find.widgetWithText(InputChip, 'No warnings apply'), findsOneWidget);
    expect(find.byType(InputChip), findsNWidgets(3));

    api.searched.clear();
    await tester.tap(find.text('Clear all'));
    await tester.pumpAndSettle();
    expect(find.byType(InputChip), findsNothing);
    expect(tester.widget<TextField>(find.byType(TextField).first).controller!.text, 'magic');
    final q = api.searched.last.$2;
    expect([q.words, q.rating, q.kudos, q.warnings], ['magic', '', '', isEmpty]);
  });

  testWidgets('a range that cannot be read blocks the search with a message', (tester) async {
    await pumpFind(tester);
    await tester.enterText(find.byType(TextField).first, 'magic');
    await openFilters(tester);
    await typeKudos(tester, 'lots');
    expect(find.text('Use a number or a range, like 1000-5000, >1000 or 1000+.'), findsOneWidget, reason: 'under the box');
    expect(find.text('Kudos: Use a number or a range, like 1000-5000, >1000 or 1000+.'), findsOneWidget, reason: 'by the Search button');
    final search = find.descendant(of: find.byType(BottomSheet), matching: find.widgetWithText(FilledButton, 'Search'));
    expect(tester.widget<FilledButton>(search).onPressed, isNull);

    await tester.tapAt(const Offset(400, 20)); // above the sheet
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Search'));
    await tester.pump();
    expect(find.text('Kudos: Use a number or a range, like 1000-5000, >1000 or 1000+.'), findsOneWidget);
    expect(api.searched, isEmpty);
  });

  testWidgets('a search by filters alone runs; nothing at all asks for words', (tester) async {
    await pumpFind(tester);
    await tester.tap(find.widgetWithText(FilledButton, 'Search'));
    await tester.pump();
    expect(find.text('Type some words, or pick a fandom, a tag or another filter first.'), findsOneWidget);
    expect(api.searched, isEmpty);

    await openFilters(tester);
    await tapInSheet(tester, find.widgetWithText(ChoiceChip, 'Complete'));
    await searchFromSheet(tester);
    expect(api.searched.single.$2.complete, 'T');
  });

  testWidgets('the sheet fits a 360 px phone with large text', (tester) async {
    await pumpFind(tester, size: const Size(360, 740), scale: 1.5);
    await openFilters(tester);
    await tapInSheet(tester, find.text('Popularity'));
    await tester.scrollUntilVisible(find.text('Hide stories with these words'), 300, scrollable: sheetList());
    expect(tester.takeException(), isNull);
  });

  testWidgets('turning a site off takes its results away, even when the search cannot be redone', (tester) async {
    api.failing.add('Wattpad');
    await pumpFind(tester, sites: '$ao3,Wattpad');
    await tester.enterText(find.byType(TextField).first, 'magic');
    await tester.tap(find.widgetWithText(FilledButton, 'Search'));
    await tester.pumpAndSettle();
    expect(find.text('Wattpad: Wattpad is down.'), findsOneWidget);

    await tester.enterText(find.byType(TextField).first, ''); // nothing left to search again with
    await tester.tap(find.widgetWithText(FilterChip, 'Wattpad'));
    await tester.pumpAndSettle();
    expect(find.text('Wattpad: Wattpad is down.'), findsNothing);
  });
}
