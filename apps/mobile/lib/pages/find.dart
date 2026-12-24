// Find stories: search AO3 and Wattpad at once without leaving the app, or paste (or share) a
// story's link to add it (link_lookup.dart). Results from every site go into one mixed list as
// they arrive, each card saying where it came from; they download through Activity.
// Port of crates/desktop/src/pages/find.rs.

import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../share.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'author.dart';
import 'details.dart';
import 'list.dart';
import 'link_lookup.dart';
import 'ao3_account.dart';

const _ratings = [('Any', ''), ('General', 'General'), ('Teen', 'Teen'), ('Mature', 'Mature'), ('Explicit', 'Explicit')];
final _sorts = searchSorts();
final _languages = [('Any', ''), ...searchLanguages()];
final _lengths = searchLengths();
final _crossovers = searchCrossovers();
const _hideAuthorsSetting = 'search_hide_authors', _hideWordsSetting = 'search_hide_words';
const _sitesSetting = 'search_sites';

/// Answers this quick are interleaved with each other; later ones go below what is being read.
const _settle = Duration(seconds: 3);

/// Pause in typing before asking AO3.
const _typingPause = Duration(milliseconds: 350);

/// A tag box: the user types, AO3 suggests its own tag names, picked ones become chips. Only
/// picked names go into a search, since AO3 matches tag names exactly.
class _TagBox {
  _TagBox(this.kind, this.label, this.hint);
  final String kind, label, hint;
  final text = TextEditingController();
  final picked = <String>[];
  var suggestions = <String>[];

  /// Waiting for AO3's answer to what is typed.
  bool busy = false;

  /// AO3 didn't answer: what is typed may then be added as it is.
  String? failed;
  Timer? wait;
}

/// One site's part of the current search.
class _SiteResults {
  _SiteResults(this.site);
  final SiteInfo site;
  final works = <StoryPreview>[];
  int total = 0, page = 0;

  /// Works the user's own filters hid, over all loaded pages.
  int hidden = 0;
  bool hasMore = false, loading = false;
  String? error;
}

class FindPage extends StatefulWidget {
  const FindPage({super.key});

  @override
  State<FindPage> createState() => FindPageState();
}

class FindPageState extends State<FindPage> {
  final _words = TextEditingController();

  /// Fandom, relationship, characters, tags.
  final _boxes = [
    _TagBox('fandom', 'Fandom', 'Type to pick, e.g. Naruto'),
    _TagBox('relationship', 'Relationship', 'Type to pick, e.g. Kakashi/Iruka'),
    _TagBox('character', 'Characters', 'Type to pick, e.g. Tenten'),
    _TagBox('freeform', 'Tags', 'Type to pick, e.g. Slow Burn'),
    _TagBox('any', 'Leave out', 'Tags to leave out, e.g. Major Character Death'),
  ];
  String _rating = '', _sort = '_score';

  /// A code of `searchLanguages`, a range of `searchLengths`, a value of `searchCrossovers`.
  String _language = '', _length = '', _crossover = '';

  /// Authors and summary words to hide, comma-separated (remembered between runs).
  final _hideAuthors = TextEditingController(), _hideWords = TextEditingController();
  bool _complete = false;
  final _sites = searchSites();

  /// Names of the websites to search (remembered between runs).
  late Set<String> _chosen = {for (final s in _sites) s.name};

  /// The search the results belong to; null before the first one.
  SearchQuery? _query;

  DateTime _started = DateTime.now();

  /// One per searched site, the ones still searching last. A new search replaces the list, so
  /// late answers to the old one land nowhere.
  var _results = <_SiteResults>[];

  /// Show only one site's results; null shows them all, mixed.
  String? _only;

  /// The mixed list in display order. Up to `_fixed` it no longer moves; after it, the pages
  /// answering within [_settle] of the last request, interleaved.
  var _merged = <(_SiteResults, int)>[];
  var _fixed = 0;
  var _group = <(_SiteResults, int, int)>[];

  /// Puts a site's newly arrived works (`start` to `end` of its list) into the mixed list.
  void _place(_SiteResults r, int start, int end) {
    if (DateTime.now().difference(_started) < _settle) {
      // Round-robin, so each site's best matches come first and the sites mix.
      _group.add((r, start, end));
      _merged = _merged.sublist(0, _fixed);
      final longest = _group.map((g) => g.$3 - g.$2).fold(0, (a, b) => a > b ? a : b);
      for (var i = 0; i < longest; i++) {
        for (final (s, a, b) in _group) {
          if (a + i < b) _merged.add((s, a + i));
        }
      }
      start = _fixed;
    } else {
      _group = [];
      final from = _merged.length;
      _merged.addAll([for (var i = start; i < end; i++) (r, i)]);
      _fixed = _merged.length;
      start = from;
    }
    // Sorted by a number: the new answers among themselves (only AO3 sorts on its side, in
    // orders a blurb can't redo, so AO3 alone keeps its own).
    if (_query?.sort case final sort? when _results.length > 1 && _sortKey(r.works[0], sort) != null) {
      final tail = _merged.sublist(start)..sort((a, b) => _sortKey(b.$1.works[b.$2], sort)!.compareTo(_sortKey(a.$1.works[a.$2], sort)!));
      _merged.replaceRange(start, _merged.length, tail);
    }
  }

  /// Mirrors `StoryInfo::sort_key` in core: where `sort` puts a work, highest first; null for best match.
  static int? _sortKey(StoryPreview w, String sort) => switch (sort) {
        'kudos_count' => w.likes,
        'hits' => w.reads,
        'word_count' => w.words,
        'revised_at' => int.tryParse(w.updated.replaceAll('-', '')) ?? 0,
        _ => null,
      };

  /// Before asking for more: what is shown stays put, the next answers mix below it.
  void _settleShown() {
    _fixed = _merged.length;
    _group = [];
    _started = DateTime.now();
  }
  final _resultsKey = GlobalKey();
  final _scroll = ScrollController();

  /// Bumped on every setState, so the open filter sheet follows the page (suggestions, picks).
  final _changed = ValueNotifier(0);

  @override
  void setState(VoidCallback fn) {
    super.setState(fn);
    _changed.value++;
  }

  @override
  void initState() {
    super.initState();
    getSetting(key: _sitesSetting).then((saved) {
      final names = (saved ?? '').split(',').toSet().intersection(_chosen);
      if (mounted && names.isNotEmpty) setState(() => _chosen = names);
    });
    // The Filters count and chips follow these boxes as they're typed in.
    for (final c in [_hideAuthors, _hideWords]) {
      c.addListener(() => setState(() {}));
    }
    getSetting(key: _hideAuthorsSetting).then((v) => _hideAuthors.text = v ?? '');
    getSetting(key: _hideWordsSetting).then((v) => _hideWords.text = v ?? '');
  }

  @override
  void dispose() {
    _words.dispose();
    _hideAuthors.dispose();
    _hideWords.dispose();
    _scroll.dispose();
    _changed.dispose();
    _lFandom.wait?.cancel();
    _lFandom.text.dispose();
    for (final b in _boxes) {
      b.wait?.cancel();
      b.text.dispose();
    }
    super.dispose();
  }

  void _say(String message) => ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));

  /// Suggestions for what is typed in `b`: earlier answers at once, AO3's own once the typing pauses.
  void _ask(_TagBox b) {
    final term = b.text.text;
    final fandoms = _boxes[0].picked.join(', ');
    b.wait?.cancel();
    setState(() {
      b.suggestions = knownTags(kind: b.kind, term: term, fandoms: fandoms);
      b.failed = null;
      b.busy = term.trim().length >= 2;
    });
    if (!b.busy) return;
    b.wait = Timer(_typingPause, () async {
      try {
        final names = await suggestTags(kind: b.kind, term: term, fandoms: fandoms);
        if (mounted && b.text.text == term) setState(() => b.suggestions = names);
      } catch (e) {
        if (mounted && b.text.text == term) setState(() => b.failed = errorText(e));
      } finally {
        if (mounted && b.text.text == term) setState(() => b.busy = false);
      }
    });
  }

  void _pick(_TagBox b, String name) {
    b.wait?.cancel();
    setState(() {
      if (!b.picked.contains(name)) b.picked.add(name);
      b.text.clear();
      b
        ..suggestions = []
        ..busy = false
        ..failed = null;
    });
    if (b == _boxes[0]) _loadPopular();
    if (_boxes.contains(b) && _query != null) _find(show: false);
  }

  void _unpick(_TagBox b, String name) {
    if (!_boxes.contains(b)) return setState(() => b.picked.remove(name));
    _set(() => b.picked.remove(name));
    if (b == _boxes[0]) _loadPopular();
  }

  /// The picked fandoms (as searched) and their most-used tags; null inside while AO3 is asked.
  (String, FandomTags?)? _popular;

  /// The picked fandoms' most-used relationships, characters and tags, offered under their boxes.
  Future<void> _loadPopular() async {
    final fandoms = _boxes[0].picked.join(', ');
    if (fandoms.isEmpty) return setState(() => _popular = null);
    if (_popular?.$1 == fandoms) return;
    setState(() => _popular = (fandoms, null));
    FandomTags? found;
    try {
      found = await popularTags(fandoms: fandoms);
    } catch (_) {
      // Nothing to offer if AO3 didn't answer; the boxes still work.
    }
    if (mounted && _popular?.$1 == fandoms) setState(() => _popular = found == null ? null : (fandoms, found));
  }

  /// Turns what is typed in `b` into a chip: the suggestion it names (with `first`, the first
  /// one), or the text itself when AO3 can't be asked. Returns what to do instead, if it can't.
  String? _takeTyped(_TagBox b, {bool first = false}) {
    final typed = b.text.text.trim();
    if (typed.isEmpty) return null;
    final same = b.suggestions.where((n) => n.toLowerCase() == typed.toLowerCase()).followedBy(first ? b.suggestions.take(1) : []);
    if (same.isNotEmpty) {
      _pick(b, same.first);
    } else if (b.failed != null) {
      _pick(b, typed);
    } else if (b.busy) {
      return 'Waiting for AO3\'s suggestions for "$typed".';
    } else {
      return '${b.label}: pick one of the suggestions, or clear "$typed".';
    }
    return null;
  }

  /// Starts a new search on every chosen site at once; `show` brings the results into view.
  void _find({bool show = true}) {
    // A collection, series, bookmarks or reading list link opens the list.
    if (asList(text: _words.text) case final l?) {
      FocusScope.of(context).unfocus();
      return openList(context, l.url, l.kind, l.site);
    }
    if (_lists) {
      _findLists();
      return;
    }
    if (asLink(text: _words.text) case final url?) {
      FocusScope.of(context).unfocus();
      _lookUp(url);
      return _showResults();
    }
    for (final b in _boxes) {
      if (_takeTyped(b) case final msg?) return _say(msg);
    }
    if (_words.text.trim().isEmpty && _boxes.every((b) => b.picked.isEmpty)) return _say('Type some words, or pick a fandom, a relationship or a tag first.');
    FocusScope.of(context).unfocus();
    String picked(int i) => _boxes[i].picked.join(', ');
    setState(() {
      _link = null;
      _query = SearchQuery(
          words: _words.text, fandom: picked(0), relationship: picked(1), characters: picked(2), tags: picked(3),
          rating: _rating, complete: _complete ? 'T' : '', sort: _sort,
          exclude: picked(4), language: _language, length: _length, crossover: _crossover, hideAuthors: _hideAuthors.text, hideWords: _hideWords.text,
          title: '', creators: '', singleChapter: false, warnings: const [], categories: const [], sortDirection: '',
          hits: '', kudos: '', comments: '', bookmarks: '', updated: '');
      setSetting(key: _hideAuthorsSetting, value: _hideAuthors.text);
      setSetting(key: _hideWordsSetting, value: _hideWords.text);
      _results = [for (final s in _sites) if (_chosen.contains(s.name)) _SiteResults(s)];
      _merged = [];
      _settleShown();
    });
    for (final r in [..._results]) {
      _load(r);
    }
    if (show) _showResults();
  }

  /// Brings the results (or a link's preview) into view.
  void _showResults() => WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        final duration = AppScope.of(context).prefs.reduceMotion ? Duration.zero : const Duration(milliseconds: 300);
        final results = _resultsKey.currentContext;
        if (results != null && results.mounted) {
          Scrollable.ensureVisible(results, duration: duration, curve: Curves.easeOut);
        } else if (_scroll.hasClients) {
          // Not built yet (the list builds only what is near the screen, e.g. with More filters open): it is last, so go to the end.
          _scroll.animateTo(_scroll.position.maxScrollExtent, duration: duration, curve: Curves.easeOut);
        }
      });

  /// A pasted or shared link being looked up; null while searching.
  LinkState? _link;

  Future<void> _lookUp(String url) async {
    if (_link is LinkLoading) return;
    setState(() => _link = LinkLoading());
    try {
      final found = await lookUp(url: url);
      if (mounted) setState(() => _link = LinkFound(found, found.preview()));
    } catch (e) {
      if (mounted) setState(() => _link = LinkFailed(errorText(e)));
    }
  }

  /// A link shared from another app: fill it in and look it up right away.
  void lookUpShared(String url) {
    _words.text = url;
    _find();
  }

  /// Lists' "Search AO3 collections": the form in its Lists mode.
  void showLists() => setState(() => _lists = true);

  /// Back to searching: the link leaves the box, earlier results show again.
  void _clearLink() => setState(() {
        _link = null;
        _words.clear();
      });

  Future<void> _paste() async {
    final text = (await Clipboard.getData(Clipboard.kTextPlain))?.text?.trim();
    if (text == null || text.isEmpty) return;
    _words.text = text;
    _find();
  }

  /// The next page of one site (the first if it has none yet), for the current search.
  Future<void> _load(_SiteResults r) async {
    if (r.loading) return;
    setState(() {
      r.loading = true;
      r.error = null;
    });
    final page = r.page + 1;
    try {
      final found = await searchSite(site: r.site.name, query: _query!, page: page);
      final start = r.works.length;
      r
        ..page = page
        ..total = found.total
        ..hasMore = found.hasMore
        ..hidden += found.hidden
        ..works.addAll(found.works);
      if (_results.contains(r) && r.works.length > start) _place(r, start, r.works.length);
    } catch (e) {
      r.error = errorText(e);
    }
    r.loading = false;
    if (!mounted) return;
    setState(() {
      if (page == 1 && _results.remove(r)) {
        final quick = DateTime.now().difference(_started) < _settle;
        int rank(_SiteResults r) => _sites.indexOf(r.site);
        final i = _results.indexWhere((o) => o.loading || (quick && rank(o) > rank(r)));
        _results.insert(i < 0 ? _results.length : i, r);
      }
    });
  }

  void _toggleSite(SiteInfo site, bool on) {
    if (!on && _chosen.length == 1) return _say('Keep at least one website.');
    setState(() {
      if (on) {
        _chosen.add(site.name);
      } else {
        _chosen.remove(site.name);
        _results.removeWhere((r) => r.site.name == site.name);
        bool other((_SiteResults, int) e) => e.$1.site.name != site.name;
        _fixed = _merged.take(_fixed).where(other).length;
        _merged.retainWhere(other);
        _group.removeWhere((g) => g.$1.site.name == site.name);
        if (_only == site.name) _only = null;
      }
    });
    setSetting(key: _sitesSetting, value: _chosen.join(','));
    if (on && _query != null) {
      final r = _SiteResults(site);
      setState(() => _results.add(r));
      _load(r);
    }
  }

  /// Lists mode: AO3 collections matching the words (Wattpad has no list search).
  bool _lists = false;
  var _hits = <ListHit>[];
  bool _searchedLists = false, _hitLoading = false;
  int? _hitNext; // the AO3 page Load more goes on from
  String? _hitError;

  /// Lists filters: sort, fandom, challenge type, open or closed, one or several fandoms.
  String _lSort = '', _lChallenge = '', _lClosed = '', _lMulti = '';
  // Picked from AO3's own tag names, like the story filters: AO3 matches them exactly.
  final _lFandom = _TagBox('fandom', 'Fandom', 'Type to pick, e.g. Naruto');
  static final _lSorts = collectionSorts();
  static final _lChallenges = collectionChallenges();

  int get _listFilters => [_lFandom.picked.join(', '), _lChallenge, _lClosed, _lMulti].where((v) => v.isNotEmpty).length;

  /// A search gathers about 20 collections (asking AO3 a few pages, a second apart, when empty
  /// ones thin a page out), so Load more can take a few seconds.
  Future<void> _findLists({bool more = false}) async {
    final words = _words.text.trim();
    if (words.isEmpty && _lFandom.picked.isEmpty) return _say('Type part of a collection name or pick a fandom, or paste a list link.');
    FocusScope.of(context).unfocus();
    setState(() {
      if (!more) {
        _hits = [];
        _hitNext = 1;
      }
      _hitLoading = true;
      _hitError = null;
    });
    if (!more) _showResults();
    try {
      final q = CollectionQuery(words: words, fandom: _lFandom.picked.join(', '), sort: _lSort, challenge: _lChallenge, closed: _lClosed, multifandom: _lMulti);
      final found = await searchCollections(query: q, page: _hitNext ?? 1);
      _hits = [..._hits, ...found.lists];
      _hitNext = found.nextPage;
      _searchedLists = true;
    } catch (e) {
      _hitError = errorText(e);
    }
    if (mounted) setState(() => _hitLoading = false);
  }

  /// Lists filters, applied by Search.
  void _openListFilters() => showModalBottomSheet<void>(
        context: context,
        isScrollControlled: true,
        showDragHandle: true,
        backgroundColor: Palette.of(context).surface,
        // Follows the page's state (suggestions, picks) and scrolls above the keyboard.
        builder: (sheet) => ValueListenableBuilder(valueListenable: _changed, builder: (sheet, _, _) {
          final t = Palette.of(sheet);
          Widget row(String title, List<(String, String)> items, String on, ValueChanged<String> pick) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Padding(padding: const EdgeInsets.only(top: 14, bottom: 6), child: Text(title, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.muted))),
                Wrap(spacing: 6, runSpacing: 6, children: [
                  for (final (label, value) in items) ChoiceChip(label: Text(label), selected: on == value, onSelected: (_) => setState(() => pick(value))),
                ]),
              ]);
          return Padding(
            padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(sheet).bottom),
            child: SafeArea(
              child: SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(20, 0, 20, 16),
                keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
                child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                Text('Collection filters', style: TextStyle(fontSize: 22, fontWeight: FontWeight.bold, color: t.text)),
                Padding(padding: const EdgeInsets.only(top: 14, bottom: 6), child: Text('Fandom', style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.muted))),
                _tagBox(_lFandom),
                row('Type', _lChallenges, _lChallenge, (v) => _lChallenge = v),
                row('Taking new works', const [('Any', ''), ('Open', 'false'), ('Closed', 'true')], _lClosed, (v) => _lClosed = v),
                row('Fandoms', const [('Any', ''), ('One fandom', 'false'), ('Several', 'true')], _lMulti, (v) => _lMulti = v),
                const SizedBox(height: 20),
                SizedBox(
                  height: 48,
                  child: FilledButton.icon(
                    onPressed: () {
                      Navigator.pop(sheet);
                      _findLists();
                    },
                    icon: AppIcon(Ic.search, size: 20, color: t.onPrimary),
                    label: const Text('Search'),
                  ),
                ),
              ]),
              ),
            ),
          );
        }),
      );

  /// Filters apply straight away once there is a search to redo.
  void _set(VoidCallback change) {
    setState(change);
    if (_query != null) _find(show: false);
  }

  Future<void> _open(SiteInfo site) async {
    try {
      await openInBrowser(searchUrl(site: site.name, query: _query!));
    } on PlatformException catch (e) {
      if (mounted) _say(e.message ?? 'Could not open the browser.');
    }
  }

  Widget _label(String text) => Padding(
      padding: const EdgeInsets.only(top: 14, bottom: 6), child: Text(text, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: Palette.of(context).muted)));

  Widget _field(TextEditingController c, String hint, [String? icon, Widget? suffix]) => TextField(
        controller: c,
        textInputAction: TextInputAction.search,
        onSubmitted: (_) => _find(),
        onTapOutside: (_) => FocusScope.of(context).unfocus(),
        decoration: InputDecoration(
          hintText: hint,
          prefixIcon: icon == null ? null : Padding(padding: const EdgeInsets.all(12), child: AppIcon(icon, size: 20, color: Palette.of(context).muted)),
          suffixIcon: suffix,
        ),
      );

  /// Picked tags as removable chips, the box, and what AO3 suggests for what is typed.
  /// Filters, in the tertiary tone so it stands apart from the site chips; shows how many are on.
  Widget _filtersChip(int on, VoidCallback open) {
    final t = Palette.of(context);
    return ActionChip(
      avatar: AppIcon(Ic.funnel, size: 18, color: t.onTertiaryContainer),
      label: Text(on == 0 ? 'Filters' : 'Filters · $on'),
      backgroundColor: t.tertiaryContainer,
      side: BorderSide.none,
      labelStyle: TextStyle(color: t.onTertiaryContainer, fontWeight: FontWeight.w700),
      onPressed: open,
    );
  }

  Widget _tagBox(_TagBox b) {
    final t = Palette.of(context);
    final typed = b.text.text.trim();
    final status = b.busy
        ? 'Asking AO3…'
        : b.failed != null
            ? '${b.failed} Tap to try again, or press Done to use "$typed" as typed.'
            : b.suggestions.isEmpty
                ? 'AO3 has no tag like that. Try fewer letters or another spelling.'
                : null;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (b.picked.isNotEmpty)
        Padding(
          padding: const EdgeInsets.only(bottom: 8),
          child: Wrap(spacing: 6, runSpacing: 6, children: [
            for (final name in b.picked) InputChip(label: Text(name), onDeleted: () => _unpick(b, name), deleteButtonTooltipMessage: 'Remove $name'),
          ]),
        ),
      TextField(
        controller: b.text,
        textInputAction: TextInputAction.done,
        onChanged: (_) => _ask(b),
        // Scrolls the box up far enough that the suggestions below it clear the keyboard.
        scrollPadding: const EdgeInsets.fromLTRB(20, 20, 20, 320),
        onSubmitted: (_) {
          if (b.text.text.trim().isEmpty) return;
          if (_takeTyped(b, first: true) case final msg?) _say(msg);
        },
        onTapOutside: (_) => FocusScope.of(context).unfocus(),
        decoration: InputDecoration(
          hintText: b.hint,
          suffixIcon: b.busy ? const Padding(padding: EdgeInsets.all(14), child: SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2))) : null,
        ),
      ),
      if (typed.length >= 2)
        Container(
          margin: const EdgeInsets.only(top: 6),
          padding: const EdgeInsets.symmetric(vertical: 4),
          decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(16), border: Border.all(color: t.outline)),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            for (final name in b.suggestions.take(8)) ListTile(dense: true, title: Text(name), onTap: () => _pick(b, name)),
            // AO3's list can leave out a real tag even when typed exactly ("Naruto"), so offer the text itself last.
            if (!b.busy && !b.suggestions.any((n) => n.toLowerCase() == typed.toLowerCase()))
              ListTile(dense: true, title: Text('Use "$typed" as typed', style: TextStyle(color: t.muted)), onTap: () => _pick(b, typed)),
            if (status != null)
              InkWell(
                onTap: b.failed == null ? null : () => _ask(b),
                child: Padding(padding: const EdgeInsets.fromLTRB(16, 10, 16, 10), child: Text(status, style: TextStyle(fontSize: 13, color: t.muted))),
              ),
          ]),
        ),
      // Under relationships, characters and tags: what the picked fandoms use most.
      if (_popular case (final fandoms, final found) when _boxes.indexOf(b) >= 1 && _boxes.indexOf(b) <= 3 && typed.isEmpty) ...[
        const SizedBox(height: 8),
        if (found == null)
          Row(children: [
            const SizedBox.square(dimension: 14, child: CircularProgressIndicator(strokeWidth: 2)),
            const SizedBox(width: 8),
            Text('Asking AO3 what is popular…', style: TextStyle(fontSize: 13, color: t.muted)),
          ])
        else ...[
          Text('Popular in ${fandoms.split(', ').first.split(' - ').first}', style: TextStyle(fontSize: 13, color: t.muted)),
          const SizedBox(height: 6),
          // One row to swipe: long ship names would stack eight lines deep on a phone.
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(children: [
              for (final (name, n) in [found.relationships, found.characters, found.freeforms][_boxes.indexOf(b) - 1].where((e) => !b.picked.contains(e.$1)).take(8))
                Padding(padding: const EdgeInsets.only(right: 6), child: ActionChip(label: Text('$name · ${compact(n)}'), onPressed: () => _pick(b, name))),
            ]),
          ),
        ],
      ],
    ]);
  }

  Widget _choices(List<(String, String)> items, String selected, ValueChanged<String> pick) => Wrap(spacing: 6, runSpacing: 6, children: [
        for (final (label, value) in items) ChoiceChip(label: Text(label), selected: selected == value, onSelected: (_) => _set(() => pick(value))),
      ]);

  static String _named(List<(String, String)> items, String value) => items.firstWhere((e) => e.$2 == value, orElse: () => (value, value)).$1;

  /// Every filter that is on, as (chip text, how to turn it off): shown under the Filters button.
  List<(String, VoidCallback)> get _active => [
        for (final (i, b) in _boxes.indexed)
          for (final name in b.picked) (i == 4 ? 'Without $name' : name, () => _unpick(b, name)),
        if (_rating.isNotEmpty) (_named(_ratings, _rating), () => _set(() => _rating = '')),
        if (_sort != '_score') ('Sort: ${_named(_sorts, _sort)}', () => _set(() => _sort = '_score')),
        if (_complete) ('Complete only', () => _set(() => _complete = false)),
        if (_language.isNotEmpty) (_named(_languages, _language), () => _set(() => _language = '')),
        if (_length.isNotEmpty) (_named(_lengths, _length), () => _set(() => _length = '')),
        if (_crossover.isNotEmpty) ('Crossovers: ${_named(_crossovers, _crossover).toLowerCase()}', () => _set(() => _crossover = '')),
        if (_hideAuthors.text.trim().isNotEmpty) ('Hiding authors: ${_hideAuthors.text.trim()}', () => _clearHidden(_hideAuthors, _hideAuthorsSetting)),
        if (_hideWords.text.trim().isNotEmpty) ('Hiding words: ${_hideWords.text.trim()}', () => _clearHidden(_hideWords, _hideWordsSetting)),
      ];

  void _clearHidden(TextEditingController c, String setting) {
    _set(c.clear);
    setSetting(key: setting, value: '');
  }

  /// All the filters, grouped, in a tall sheet that ends in Search. Same controls as before; they
  /// still apply at once when there is a search to redo.
  void _openFilters() => showModalBottomSheet<void>(
        context: context,
        isScrollControlled: true,
        showDragHandle: true,
        useSafeArea: true,
        // Settings' card color: the boxes (surface-hi) disappear on the default sheet color.
        backgroundColor: Palette.of(context).surface,
        builder: (sheet) => Padding(
          padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(sheet).bottom),
          child: DraggableScrollableSheet(
            expand: false,
            initialChildSize: 0.9,
            maxChildSize: 0.95,
            builder: (_, controller) => ListenableBuilder(
              listenable: _changed,
              builder: (_, _) {
                final t = Palette.of(context);
                Widget group(String title, List<Widget> children) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                      Padding(
                        padding: const EdgeInsets.only(top: 20),
                        child: Text(title, style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold, color: t.text)),
                      ),
                      ...children,
                    ]);
                Widget note(String text) => Padding(padding: const EdgeInsets.only(top: 6), child: Text(text, style: TextStyle(fontSize: 13, color: t.muted)));
                return Column(children: [
                  Expanded(
                    child: ListView(
                      controller: controller,
                      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
                      padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
                      children: [
                        Text('Filters', style: TextStyle(fontSize: 22, fontWeight: FontWeight.bold, color: t.text)),
                        group('What to find', [
                          _label('Fandom'),
                          _tagBox(_boxes[0]),
                          _label('Relationship'),
                          _tagBox(_boxes[1]),
                          _label('Characters'),
                          _tagBox(_boxes[2]),
                          _label('Tags'),
                          _tagBox(_boxes[3]),
                        ]),
                        group('Narrow down', [
                          _label('Rating'),
                          _choices(_ratings, _rating, (v) => _rating = v),
                          _label('Sort by'),
                          _choices(_sorts, _sort, (v) => _sort = v),
                          if (_sort != '_score' && _chosen.contains('Wattpad')) note("Wattpad can't sort, so its results are sorted among those loaded."),
                          SwitchListTile(
                            contentPadding: EdgeInsets.zero,
                            title: const Text('Complete only'),
                            value: _complete,
                            onChanged: (v) => _set(() => _complete = v),
                          ),
                          _label('Language'),
                          _choices(_languages, _language, (v) => _language = v),
                          if (_language.isEmpty && _chosen.contains('Wattpad')) note('Wattpad shows English stories unless you pick a language.'),
                          _label('Length'),
                          _choices(_lengths, _length, (v) => _length = v),
                          if (_chosen.contains('Archive of Our Own')) ...[
                            _label('Crossovers (AO3 only)'),
                            _choices(_crossovers, _crossover, (v) => _crossover = v),
                          ],
                        ]),
                        group('Hide', [
                          _label('Leave out these tags'),
                          _tagBox(_boxes[4]),
                          _label('Hide authors'),
                          _field(_hideAuthors, 'e.g. name1, name2'),
                          _label('Hide stories with these words'),
                          _field(_hideWords, 'e.g. mpreg, reader'),
                        ]),
                      ],
                    ),
                  ),
                  SafeArea(
                    top: false,
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(20, 8, 20, 12),
                      child: SizedBox(
                        width: double.infinity,
                        height: 48,
                        child: FilledButton.icon(
                          onPressed: () {
                            Navigator.pop(sheet);
                            _find();
                          },
                          icon: AppIcon(Ic.search, size: 20, color: t.onPrimary),
                          label: const Text('Search'),
                        ),
                      ),
                    ),
                  ),
                ]);
              },
            ),
          ),
        ),
      );

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final loading = _results.any((r) => r.loading);
    final active = _active;

    // Tablets: a readable column instead of edge-to-edge cards.
    final side = ((MediaQuery.sizeOf(context).width - 840) / 2).clamp(20.0, double.infinity);
    return BackToTop(controller: _scroll, child: ListView(
      controller: _scroll,
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      padding: EdgeInsets.fromLTRB(side, 16, side, 32),
      children: [
        const LargeTitle('Find stories'),
        const SizedBox(height: 4),
        Text('Search AO3 and Wattpad, or paste a link to any story.', style: TextStyle(fontSize: 15, color: t.muted)),
        const SizedBox(height: 16),
        SegmentedButton<bool>(
          showSelectedIcon: false,
          segments: const [ButtonSegment(value: false, label: Text('Stories')), ButtonSegment(value: true, label: Text('Lists'))],
          selected: {_lists},
          onSelectionChanged: (v) => setState(() => _lists = v.first),
        ),
        const SizedBox(height: 12),
        _field(_words, _lists ? 'Collection name, or paste a list link' : 'Search, or paste a link', Ic.search,
            IconButton(onPressed: _link is LinkLoading ? null : _paste, tooltip: 'Paste', icon: AppIcon(Ic.clipboard, size: 20, color: t.muted))),
        if (_lists) ...[
          const SizedBox(height: 12),
          // Sort always in view (Most works first puts the big collections on top); the rest in a sheet.
          SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(children: [
              Padding(padding: const EdgeInsets.only(right: 6), child: _filtersChip(_listFilters, _openListFilters)),
              for (final (label, value) in _lSorts)
                Padding(
                  padding: const EdgeInsets.only(right: 6),
                  child: ChoiceChip(
                    label: Text(label),
                    selected: (_lSort.isEmpty ? 'works_count' : _lSort) == value,
                    onSelected: (_) {
                      setState(() => _lSort = value);
                      if (_searchedLists) _findLists();
                    },
                  ),
                ),
            ]),
          ),
          Padding(
            padding: const EdgeInsets.only(top: 10),
            child: Text(
              'Finds AO3 collections. For a series, bookmarks or a Wattpad reading list, paste its link.',
              style: TextStyle(fontSize: 13, color: t.muted),
            ),
          ),
        ],
        if (!_lists) ...[
        const SizedBox(height: 12),
        // Filters first, then the websites, on one line: the whole search at a glance.
        Wrap(spacing: 6, runSpacing: 6, crossAxisAlignment: WrapCrossAlignment.center, children: [
          _filtersChip(active.length, _openFilters),
          for (final s in _sites) FilterChip(label: Text(shortSite(s.name)), selected: _chosen.contains(s.name), onSelected: (on) => _toggleSite(s, on)),
        ]),
        if (_chosen.contains('Archive of Our Own') && !AppScope.of(context).ao3)
          Row(children: [
            Expanded(child: Text('Logged out of AO3: it hides some works from guests.', style: TextStyle(fontSize: 13, color: t.muted))),
            TextButton(
              onPressed: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const Ao3AccountPage())),
              child: const Text('Log in'),
            ),
          ]),
        // What is on, each removable without opening the sheet.
        if (active.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 10),
            child: Wrap(spacing: 6, runSpacing: 6, children: [
              for (final (text, off) in active)
                InputChip(
                  label: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 240), child: Text(text, overflow: TextOverflow.ellipsis)),
                  onDeleted: off,
                  deleteButtonTooltipMessage: 'Remove $text',
                ),
            ]),
          ),
        ],
        const SizedBox(height: 16),
        SizedBox(
          width: double.infinity,
          height: 48,
          child: FilledButton.icon(
            onPressed: _find,
            icon: (_lists ? _hitLoading : loading)
                ? SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.onPrimary))
                : AppIcon(Ic.search, size: 20, color: t.onPrimary),
            label: Text((_lists ? _hitLoading : loading) ? 'Searching…' : 'Search'),
          ),
        ),
        // One child, so it exists to scroll to as soon as a search starts.
        Column(key: _resultsKey, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          // A link's preview takes the results' place until it is added or cleared.
          if (_lists) ...[
            for (final h in _hits) Padding(padding: const EdgeInsets.only(top: 12), child: ListHitCard(hit: h)),
            if (_hitError case final msg?)
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Text(msg, style: TextStyle(fontSize: 14, color: t.onDangerContainer)),
              )
            else if (_hitLoading)
              const Padding(padding: EdgeInsets.symmetric(vertical: 20), child: Center(child: CircularProgressIndicator()))
            else if (_searchedLists && _hits.isEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Text('No AO3 collections with works match. Try fewer or other words.', style: TextStyle(fontSize: 14, color: t.muted)),
              )
            else if (_hitNext != null && _searchedLists)
              Padding(padding: const EdgeInsets.only(top: 12), child: OutlinedButton(onPressed: () => _findLists(more: true), child: const Text('Load more'))),
          ] else if (_link case final link?)
            Padding(padding: const EdgeInsets.only(top: 20), child: LinkLookupView(state: link, onClear: _clearLink))
          else ...[
            if (_results.length > 1)
            Padding(
              padding: const EdgeInsets.only(top: 20),
              child: Wrap(spacing: 6, runSpacing: 6, children: [
                ChoiceChip(label: const Text('All'), selected: _only == null, onSelected: (_) => setState(() => _only = null)),
                for (final r in _results)
                    ChoiceChip(
                      label: Text(r.page > 0
                          ? '${shortSite(r.site.name)} · ${compact(r.total)}'
                          : r.loading
                              ? '${shortSite(r.site.name)} …'
                              : shortSite(r.site.name)),
                      selected: _only == r.site.name,
                      onSelected: (_) => setState(() => _only = r.site.name),
                    ),
              ]),
            ),
            ..._resultsList(),
          ],
        ]),
      ],
    ));
  }

  /// Sites that failed, then the mixed results.
  List<Widget> _resultsList() {
    final t = Palette.of(context);
    bool mine(_SiteResults r) => _only == null || _only == r.site.name;
    final searched = _results.where(mine).toList();
    final loading = searched.any((r) => r.loading);
    final more = searched.where((r) => r.hasMore && r.error == null).toList();
    final shown = _merged.where((e) => mine(e.$1)).toList();
    return [
      for (final r in _results.where(mine))
        if (r.error case final msg?)
          Container(
            margin: const EdgeInsets.only(top: 12),
            padding: const EdgeInsets.all(20),
            decoration: BoxDecoration(color: t.dangerContainer, borderRadius: BorderRadius.circular(20)),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                AppIcon(Ic.warning, size: 22, color: t.onDangerContainer),
                const SizedBox(width: 14),
                Expanded(child: Text('${r.site.name}: $msg', style: TextStyle(fontSize: 14, color: t.onDangerContainer))),
              ]),
              const SizedBox(height: 10),
              FilledButton.tonal(onPressed: () => _load(r), child: const Text('Try again')),
            ]),
          ),
      if (_only case final only? when searched.isNotEmpty)
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton(onPressed: () => _open(searched.first.site), child: Text('Open $only in browser')),
        ),
      for (final (r, i) in shown)
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: ResultCard(
            result: r.works[i],
            onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => ResultDetailsPage(result: r.works[i]))),
            onAuthor: hasAuthorPage(r.works[i].site, r.works[i].author) ? () => openAuthor(context, r.works[i].site, r.works[i].author) : null,
            footer: SizedBox(width: double.infinity, child: AddButton(result: r.works[i])),
          ),
        ),
      if (searched.fold(0, (n, r) => n + r.hidden) case final hidden when hidden > 0)
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Text('$hidden hidden by your filters (left-out tags, length, rating or hidden authors and words).', style: TextStyle(fontSize: 13, color: t.muted)),
        ),
      if (loading)
        const Padding(padding: EdgeInsets.symmetric(vertical: 20), child: Center(child: CircularProgressIndicator()))
      // With everything on a page hidden by the user's filters there can still be more to load.
      else if (shown.isEmpty && more.isEmpty && searched.isNotEmpty && searched.every((r) => r.error == null))
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Text('No works match. Try fewer filters or other words.', style: TextStyle(fontSize: 14, color: t.muted)),
        )
      else if (more.isNotEmpty)
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: OutlinedButton(
            onPressed: () {
              _settleShown();
              for (final r in more) {
                _load(r);
              }
            },
            child: const Text('Load more'),
          ),
        ),
    ];
  }
}
