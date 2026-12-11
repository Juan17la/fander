// Find stories: search several fanfiction sites at once without leaving the app. Each site shows
// its results as soon as it answers. Port of crates/desktop/src/pages/find.rs; results download
// through Activity like Add story.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../share.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

const _ratings = [('Any', ''), ('General', 'General'), ('Teen', 'Teen'), ('Mature', 'Mature'), ('Explicit', 'Explicit')];
const _sorts = [('Best match', '_score'), ('Kudos', 'kudos_count'), ('Updated', 'revised_at'), ('Words', 'word_count')];
const _sitesSetting = 'search_sites';

/// Results per site while several sites are shown together.
const _preview = 5;

/// Answers this quick are listed in the sites' usual order; later ones go below what is being read.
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

  /// Show every result of one site; null shows the first few of each.
  String? _only;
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
      _started = DateTime.now();
      _results = [for (final s in _sites) if (_chosen.contains(s.name)) _SiteResults(s)];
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
      r
        ..page = page
        ..total = found.total
        ..hasMore = found.hasMore
        ..works.addAll(found.works);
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

    return ListView(
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      padding: const EdgeInsets.fromLTRB(20, 16, 20, 32),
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
          for (final r in _results)
            if (_only == null || _only == r.site.name) ..._section(r, _only != null || _results.length == 1),
        ]),
      ],
    );
  }

  /// One site's part of the results: the first few, or all of them when it is shown alone.
  List<Widget> _section(_SiteResults r, bool all) {
    final t = Palette.of(context);
    final app = AppScope.of(context);
    final site = r.site;
    final note = Text(site.note, style: TextStyle(fontSize: 13, color: t.muted));
    if (!site.inApp) {
      return [
        SectionHeading(site.name),
        note,
        const SizedBox(height: 10),
        OutlinedButton.icon(onPressed: () => _open(site), icon: AppIcon(Ic.link, size: 18, color: t.primary), label: const Text('Search in browser')),
      ];
    }
    return [
      Row(children: [
        Expanded(child: SectionHeading(r.page > 0 ? '${site.name} · ${compact(r.total)}' : site.name)),
        // SectionHeading pads 24 above, 12 below: line up with its text.
        Padding(padding: const EdgeInsets.only(top: 12), child: TextButton(onPressed: () => _open(site), child: const Text('Open in browser'))),
      ]),
      note,
      for (final w in all ? r.works : r.works.take(_preview))
        _Result(
          info: w,
          busy: app.isDownloading(w.url),
          owned: app.books.any((b) => b.sourceUrl == w.url),
          onAdd: () => app.startDownload(w.url, w.title),
        ),
      if (r.loading)
        const Padding(padding: EdgeInsets.symmetric(vertical: 20), child: Center(child: CircularProgressIndicator()))
      else if (r.error case final msg?)
        Container(
          margin: const EdgeInsets.only(top: 12),
          padding: const EdgeInsets.all(20),
          decoration: BoxDecoration(color: t.dangerContainer, borderRadius: BorderRadius.circular(20)),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              AppIcon(Ic.warning, size: 22, color: t.onDangerContainer),
              const SizedBox(width: 14),
              Expanded(child: Text(msg, style: TextStyle(fontSize: 14, color: t.onDangerContainer))),
            ]),
            const SizedBox(height: 10),
            FilledButton.tonal(onPressed: () => _load(r), child: const Text('Try again')),
          ]),
        )
      else if (r.works.isEmpty && !r.hasMore)
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Text('No works match here. Try fewer filters or other words.', style: TextStyle(fontSize: 14, color: t.muted)),
        )
      else if (!all && (r.works.length > _preview || r.hasMore))
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: FilledButton.tonal(onPressed: () => setState(() => _only = site.name), child: Text('See all from ${site.name}')),
        )
      else if (r.hasMore)
        Padding(padding: const EdgeInsets.only(top: 12), child: OutlinedButton(onPressed: () => _load(r), child: const Text('Load more'))),
    ];
  }
}

class _Result extends StatelessWidget {
  const _Result({required this.info, required this.busy, required this.owned, required this.onAdd});
  final StoryPreview info;
  final bool busy, owned;
  final VoidCallback onAdd;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Container(
      margin: const EdgeInsets.only(top: 12),
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Cover(title: info.title, author: info.author, label: info.fandoms.isNotEmpty ? info.fandoms.first : info.site, width: 56),
          const SizedBox(width: 14),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(info.title, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontFamily: 'PT Serif', fontSize: 18, fontWeight: FontWeight.bold, height: 1.2, color: t.text)),
              const SizedBox(height: 2),
              Text(info.fandoms.isEmpty ? 'by ${info.author}' : 'by ${info.author} · ${info.fandoms.join(', ')}', maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.muted)),
              const SizedBox(height: 6),
              Wrap(spacing: 6, runSpacing: 6, crossAxisAlignment: WrapCrossAlignment.center, children: [
                if (info.rating.isNotEmpty) TagChip(info.rating),
                if (info.status == 'Complete')
                  StatusBadge('Complete', container: t.tertiaryContainer, on: t.onTertiaryContainer)
                else if (info.status.isNotEmpty)
                  StatusBadge('In progress', container: t.secondaryContainer, on: t.onSecondaryContainer),
                Text('${compact(info.words)} words · ${info.chapters} ch.', style: TextStyle(fontSize: 12, color: t.muted)),
              ]),
            ]),
          ),
        ]),
        if (info.summary.isNotEmpty) ...[
          const SizedBox(height: 10),
          Text(info.summary.replaceAll('\n\n', ' '), maxLines: 4, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14, height: 1.5, color: t.muted)),
        ],
        if (info.tags.isNotEmpty) ...[
          const SizedBox(height: 10),
          Wrap(spacing: 4, runSpacing: 4, children: [for (final tag in info.tags.take(6)) TagChip(tag)]),
        ],
        const SizedBox(height: 12),
        SizedBox(
          width: double.infinity,
          child: owned
              ? OutlinedButton.icon(onPressed: null, icon: AppIcon(Ic.check, size: 18, color: t.muted), label: const Text('In library'))
              : FilledButton.icon(
                  onPressed: busy ? null : onAdd,
                  icon: busy
                      ? SizedBox.square(dimension: 16, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted))
                      : AppIcon(Ic.download, size: 18, color: t.onPrimary),
                  label: Text(busy ? 'Downloading…' : 'Add to library'),
                ),
        ),
      ]),
    );
  }
}
