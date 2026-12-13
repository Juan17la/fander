// Find stories: search several fanfiction sites at once without leaving the app. Results from
// every site go into one mixed list as they arrive, each card saying where it came from.
// Port of crates/desktop/src/pages/find.rs; results download through Activity like Add story.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../share.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'details.dart';

const _ratings = [('Any', ''), ('General', 'General'), ('Teen', 'Teen'), ('Mature', 'Mature'), ('Explicit', 'Explicit')];
const _sorts = [('Best match', '_score'), ('Kudos', 'kudos_count'), ('Updated', 'revised_at'), ('Words', 'word_count')];
const _sitesSetting = 'search_sites';

/// Answers this quick are interleaved with each other; later ones go below what is being read.
const _settle = Duration(seconds: 3);

/// One site's part of the current search.
class _SiteResults {
  _SiteResults(this.site);
  final SiteInfo site;
  final works = <StoryPreview>[];
  int total = 0, page = 0;
  bool hasMore = false, loading = false;
  String? error;
}

class FindPage extends StatefulWidget {
  const FindPage({super.key});

  @override
  State<FindPage> createState() => _FindPageState();
}

class _FindPageState extends State<FindPage> {
  final _words = TextEditingController(), _fandom = TextEditingController(), _relationship = TextEditingController();
  final _characters = TextEditingController(), _tags = TextEditingController();
  late final _texts = [_words, _fandom, _relationship, _characters, _tags];
  String _rating = '', _sort = '_score';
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
    } else {
      _group = [];
      _merged.addAll([for (var i = start; i < end; i++) (r, i)]);
      _fixed = _merged.length;
    }
  }

  /// Before asking for more: what is shown stays put, the next answers mix below it.
  void _settleShown() {
    _fixed = _merged.length;
    _group = [];
    _started = DateTime.now();
  }
  final _resultsKey = GlobalKey();

  @override
  void initState() {
    super.initState();
    getSetting(key: _sitesSetting).then((saved) {
      final names = (saved ?? '').split(',').toSet().intersection(_chosen);
      if (mounted && names.isNotEmpty) setState(() => _chosen = names);
    });
  }

  @override
  void dispose() {
    for (final c in _texts) {
      c.dispose();
    }
    super.dispose();
  }

  void _say(String message) => ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));

  /// Starts a new search on every chosen site at once; `show` brings the results into view.
  void _find({bool show = true}) {
    if (_texts.every((c) => c.text.trim().isEmpty)) return _say('Type some words, a fandom, a relationship or a tag first.');
    FocusScope.of(context).unfocus();
    setState(() {
      _query = SearchQuery(
          words: _words.text, fandom: _fandom.text, relationship: _relationship.text, characters: _characters.text, tags: _tags.text,
          rating: _rating, completeOnly: _complete, sort: _sort);
      _results = [for (final s in _sites) if (_chosen.contains(s.name)) _SiteResults(s)];
      _merged = [];
      _settleShown();
    });
    for (final r in [..._results]) {
      _load(r);
    }
    if (!show) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final results = _resultsKey.currentContext;
      if (results == null || !results.mounted) return;
      Scrollable.ensureVisible(results, duration: AppScope.of(context).prefs.reduceMotion ? Duration.zero : const Duration(milliseconds: 300), curve: Curves.easeOut);
    });
  }

  /// The next page of one site (the first if it has none yet), for the current search.
  Future<void> _load(_SiteResults r) async {
    if (r.loading || !r.site.inApp) return;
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
        ..works.addAll(found.works);
      if (_results.contains(r)) _place(r, start, r.works.length);
    } catch (e) {
      r.error = errorText(e);
    }
    r.loading = false;
    if (!mounted) return;
    setState(() {
      if (page == 1 && _results.remove(r)) {
        final quick = DateTime.now().difference(_started) < _settle;
        int rank(_SiteResults r) => _sites.indexOf(r.site);
        final i = _results.indexWhere((o) => o.loading || !o.site.inApp || (quick && rank(o) > rank(r)));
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

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final loading = _results.any((r) => r.loading);
    Widget label(String text) => Padding(
        padding: const EdgeInsets.only(top: 14, bottom: 6), child: Text(text, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.muted)));
    Widget field(TextEditingController c, String hint, [String? icon]) => TextField(
          controller: c,
          textInputAction: TextInputAction.search,
          onSubmitted: (_) => _find(),
          onTapOutside: (_) => FocusScope.of(context).unfocus(),
          decoration: InputDecoration(
            hintText: hint,
            prefixIcon: icon == null ? null : Padding(padding: const EdgeInsets.all(12), child: AppIcon(icon, size: 20, color: t.muted)),
          ),
        );
    Widget choices(List<(String, String)> items, String selected, ValueChanged<String> pick) => Wrap(spacing: 6, runSpacing: 6, children: [
          for (final (label, value) in items) ChoiceChip(label: Text(label), selected: selected == value, onSelected: (_) => _set(() => pick(value))),
        ]);

    // Tablets: a readable column instead of edge-to-edge cards.
    final side = ((MediaQuery.sizeOf(context).width - 840) / 2).clamp(20.0, double.infinity);
    return ListView(
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      padding: EdgeInsets.fromLTRB(side, 16, side, 32),
      children: [
        const LargeTitle('Find stories'),
        const SizedBox(height: 4),
        Text('Search several fanfiction sites at once. Fill in as much or as little as you like.', style: TextStyle(fontSize: 15, color: t.muted)),
        const SizedBox(height: 20),
        field(_words, 'Words, e.g. time travel', Ic.search),
        label('Websites'),
        Wrap(spacing: 6, runSpacing: 6, children: [
          for (final s in _sites) FilterChip(label: Text(s.name), selected: _chosen.contains(s.name), onSelected: (on) => _toggleSite(s, on)),
        ]),
        label('Fandom'),
        field(_fandom, 'e.g. Naruto'),
        label('Relationship'),
        field(_relationship, 'e.g. Hatake Kakashi/Umino Iruka'),
        ExpansionTile(
          title: const Text('More filters'),
          subtitle: Text('Characters, tags, rating, order', style: TextStyle(fontSize: 13, color: t.muted)),
          tilePadding: EdgeInsets.zero,
          shape: const Border(),
          maintainState: true,
          expandedCrossAxisAlignment: CrossAxisAlignment.start,
          children: [
            label('Characters'),
            field(_characters, 'e.g. Hatake Kakashi, Tenten'),
            label('Tags'),
            field(_tags, 'e.g. Fluff, Slow Burn'),
            label('Rating'),
            choices(_ratings, _rating, (v) => _rating = v),
            label('Sort by'),
            choices(_sorts, _sort, (v) => _sort = v),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('Complete only'),
              value: _complete,
              onChanged: (v) => _set(() => _complete = v),
            ),
          ],
        ),
        const SizedBox(height: 8),
        SizedBox(
          width: double.infinity,
          height: 48,
          child: FilledButton.icon(
            onPressed: _find,
            icon: loading
                ? SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.onPrimary))
                : AppIcon(Ic.search, size: 20, color: t.onPrimary),
            label: Text(loading ? 'Searching…' : 'Search'),
          ),
        ),
        // One child, so it exists to scroll to as soon as a search starts.
        Column(key: _resultsKey, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (_results.length > 1)
            Padding(
              padding: const EdgeInsets.only(top: 20),
              child: Wrap(spacing: 6, runSpacing: 6, children: [
                ChoiceChip(label: const Text('All'), selected: _only == null, onSelected: (_) => setState(() => _only = null)),
                for (final r in _results)
                  if (r.site.inApp)
                    ChoiceChip(
                      label: Text(r.page > 0
                          ? '${r.site.name} · ${compact(r.total)}'
                          : r.loading
                              ? '${r.site.name} …'
                              : r.site.name),
                      selected: _only == r.site.name,
                      onSelected: (_) => setState(() => _only = r.site.name),
                    ),
              ]),
            ),
          ..._resultsList(),
        ]),
      ],
    );
  }

  /// Notes for sites that can't be searched here or failed, then the mixed results.
  List<Widget> _resultsList() {
    final t = Palette.of(context);
    bool mine(_SiteResults r) => _only == null || _only == r.site.name;
    final searched = _results.where((r) => mine(r) && r.site.inApp).toList();
    final loading = searched.any((r) => r.loading);
    final more = searched.where((r) => r.hasMore && r.error == null).toList();
    final shown = _merged.where((e) => mine(e.$1)).toList();
    return [
      for (final r in _results.where(mine))
        if (!r.site.inApp)
          Container(
            margin: const EdgeInsets.only(top: 12),
            padding: const EdgeInsets.all(20),
            decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(r.site.name, style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold, color: t.text)),
              const SizedBox(height: 4),
              Text(r.site.note, style: TextStyle(fontSize: 13, color: t.muted)),
              const SizedBox(height: 10),
              OutlinedButton.icon(onPressed: () => _open(r.site), icon: AppIcon(Ic.link, size: 18, color: t.primary), label: const Text('Search in browser')),
            ]),
          )
        else if (r.error case final msg?)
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
          child: StoryCard(
            fic: Fic.preview(r.works[i]),
            onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => ResultDetailsPage(result: r.works[i]))),
            footer: SizedBox(width: double.infinity, child: AddButton(result: r.works[i])),
          ),
        ),
      if (loading)
        const Padding(padding: EdgeInsets.symmetric(vertical: 20), child: Center(child: CircularProgressIndicator()))
      else if (shown.isEmpty && searched.isNotEmpty && searched.every((r) => r.error == null))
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
