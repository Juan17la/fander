// Find stories: search AO3 by words, fandom and tags without leaving the app.
// Port of crates/desktop/src/pages/find.rs; results download through Activity like Add story.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

const _ratings = [('Any', ''), ('General', '10'), ('Teen', '11'), ('Mature', '12'), ('Explicit', '13')];
const _sorts = [('Best match', '_score'), ('Kudos', 'kudos_count'), ('Updated', 'revised_at'), ('Words', 'word_count')];

class FindPage extends StatefulWidget {
  const FindPage({super.key});

  @override
  State<FindPage> createState() => _FindPageState();
}

class _FindPageState extends State<FindPage> {
  final _words = TextEditingController(), _fandom = TextEditingController(), _tags = TextEditingController();
  String _rating = '', _sort = '_score';
  bool _complete = false, _loading = false, _searched = false, _hasMore = false;
  final _results = <StoryPreview>[];
  int _total = 0, _page = 0;
  String? _error;
  final _scroll = ScrollController();

  @override
  void dispose() {
    _words.dispose();
    _fandom.dispose();
    _tags.dispose();
    _scroll.dispose();
    super.dispose();
  }

  Future<void> _find({bool more = false}) async {
    if (_loading) return;
    if (_words.text.trim().isEmpty && _fandom.text.trim().isEmpty && _tags.text.trim().isEmpty) return;
    FocusScope.of(context).unfocus();
    setState(() {
      if (!more) _results.clear();
      _loading = true;
      _searched = true;
      _error = null;
    });
    // The form fills a phone screen: the spinner is last on the page, so scroll to the end.
    if (!more) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (_scroll.hasClients) _scroll.animateTo(_scroll.position.maxScrollExtent, duration: const Duration(milliseconds: 300), curve: Curves.easeOut);
      });
    }
    final page = more ? _page + 1 : 1;
    try {
      final r = await searchAo3(
          words: _words.text, fandom: _fandom.text, tags: _tags.text, rating: _rating, completeOnly: _complete, sort: _sort, page: page);
      if (!mounted) return;
      setState(() {
        _page = page;
        _total = r.total;
        _hasMore = r.hasMore;
        _results.addAll(r.works);
      });
    } catch (e) {
      if (mounted) setState(() => _error = errorText(e));
    }
    if (mounted) setState(() => _loading = false);
  }

  /// Filters apply straight away once there is a search to redo.
  void _set(VoidCallback change) {
    setState(change);
    if (_searched) _find();
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    InputDecoration deco(String hint, [String? icon]) => InputDecoration(
          hintText: hint,
          prefixIcon: icon == null ? null : Padding(padding: const EdgeInsets.all(12), child: AppIcon(icon, size: 20, color: t.muted)),
        );
    Widget field(TextEditingController c, String hint, [String? icon]) => TextField(
          controller: c,
          enabled: !_loading,
          textInputAction: TextInputAction.search,
          onSubmitted: (_) => _find(),
          onTapOutside: (_) => FocusScope.of(context).unfocus(),
          decoration: deco(hint, icon),
        );
    Widget choices(List<(String, String)> items, String selected, ValueChanged<String> pick) => Wrap(spacing: 6, runSpacing: 6, children: [
          for (final (label, value) in items)
            ChoiceChip(label: Text(label), selected: selected == value, onSelected: _loading ? null : (_) => _set(() => pick(value))),
        ]);
    final app = AppScope.of(context);

    return ListView(
      controller: _scroll,
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      padding: const EdgeInsets.fromLTRB(20, 16, 20, 32),
      children: [
        const LargeTitle('Find stories'),
        const SizedBox(height: 4),
        Text('Search Archive of Our Own. For FanFiction.net and other sites, paste a link in Add story.', style: TextStyle(fontSize: 15, color: t.muted)),
        const SizedBox(height: 20),
        field(_words, 'Words, e.g. time travel kakashi', Ic.search),
        const SizedBox(height: 10),
        field(_fandom, 'Fandom, e.g. Naruto'),
        const SizedBox(height: 10),
        field(_tags, 'Tags, comma-separated'),
        const SizedBox(height: 14),
        Text('Rating', style: TextStyle(fontSize: 13, color: t.muted)),
        const SizedBox(height: 6),
        choices(_ratings, _rating, (v) => _rating = v),
        const SizedBox(height: 12),
        Text('Sort by', style: TextStyle(fontSize: 13, color: t.muted)),
        const SizedBox(height: 6),
        choices(_sorts, _sort, (v) => _sort = v),
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: const Text('Complete only'),
          value: _complete,
          onChanged: _loading ? null : (v) => _set(() => _complete = v),
        ),
        SizedBox(
          width: double.infinity,
          height: 48,
          child: FilledButton.icon(
            onPressed: _loading ? null : _find,
            icon: _loading
                ? SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted))
                : AppIcon(Ic.search, size: 20, color: t.onPrimary),
            label: Text(_loading ? 'Searching…' : 'Search'),
          ),
        ),
        const SizedBox(height: 20),
        if (_error case final msg?)
          Container(
            padding: const EdgeInsets.all(20),
            decoration: BoxDecoration(color: t.dangerContainer, borderRadius: BorderRadius.circular(20)),
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              AppIcon(Ic.warning, size: 22, color: t.onDangerContainer),
              const SizedBox(width: 14),
              Expanded(child: Text(msg, style: TextStyle(fontSize: 14, color: t.onDangerContainer))),
            ]),
          ),
        if (_results.isNotEmpty) Text('${compact(_total)} works on AO3 · showing ${_results.length}', style: TextStyle(fontSize: 14, color: t.muted)),
        for (final w in _results)
          _Result(
            info: w,
            busy: app.isDownloading(w.url),
            owned: app.books.any((b) => b.sourceUrl == w.url),
            onAdd: () => app.startDownload(w.url, w.title),
          ),
        if (_searched && !_loading && _error == null && _results.isEmpty)
          Padding(padding: const EdgeInsets.all(12), child: Text('No works match. Try fewer tags or other words.', style: TextStyle(color: t.muted))),
        if (_loading)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 16),
            child: Column(children: [
              const CircularProgressIndicator(),
              const SizedBox(height: 12),
              Text('AO3 is slow to search: this can take up to a minute.', textAlign: TextAlign.center, style: TextStyle(fontSize: 13, color: t.muted)),
            ]),
          ),
        if (_hasMore && !_loading && _results.isNotEmpty) Center(child: OutlinedButton(onPressed: () => _find(more: true), child: const Text('Load more'))),
      ],
    );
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
              Text('by ${info.author}', maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.muted)),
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
