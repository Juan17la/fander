// An author's page: everything one AO3 or Wattpad writer has posted, newest first, as search
// result cards. Opened from the author's name on a result card or a story's details page.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'details.dart';
import 'list.dart';

/// Only AO3 and Wattpad list a writer's works; anonymous works have no one to list.
bool hasAuthorPage(String site, String author) =>
    (site == 'Archive of Our Own' || site == 'Wattpad') && author.trim().isNotEmpty && author.trim() != 'Anonymous';

/// Opens the author's page; with several authors ("A, B"), asks whose first.
void openAuthor(BuildContext context, String site, String authors) {
  final names = authors.split(', ').where((n) => hasAuthorPage(site, n)).toList();
  void go(String name) => Navigator.push(context, MaterialPageRoute(builder: (_) => AuthorPage(site: site, author: name)));
  if (names.length == 1) return go(names.first);
  if (names.isEmpty) return;
  final t = Palette.of(context);
  showModalBottomSheet<void>(
    context: context,
    showDragHandle: true,
    builder: (sheet) => SafeArea(
      child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
          child: Text('Whose works?', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text)),
        ),
        for (final name in names)
          ListTile(
            contentPadding: const EdgeInsets.symmetric(horizontal: 24),
            leading: _Avatar(name, radius: 18),
            title: Text(name),
            trailing: AppIcon(Ic.caretRight, size: 18, color: t.muted),
            onTap: () {
              Navigator.pop(sheet);
              go(name);
            },
          ),
        const SizedBox(height: 8),
      ]),
    ),
  );
}

class _Avatar extends StatelessWidget {
  const _Avatar(this.name, {required this.radius});
  final String name;
  final double radius;

  @override
  Widget build(BuildContext context) {
    final (light, deep) = coverColors(name);
    return CircleAvatar(
      radius: radius,
      backgroundColor: light,
      child: Text(name.characters.first.toUpperCase(), style: TextStyle(fontSize: radius * 0.8, fontWeight: FontWeight.bold, color: deep)),
    );
  }
}

class AuthorPage extends StatefulWidget {
  const AuthorPage({super.key, required this.site, required this.author});
  final String site, author;

  @override
  State<AuthorPage> createState() => _AuthorPageState();
}

class _AuthorPageState extends State<AuthorPage> {
  final _works = <StoryPreview>[];
  int _total = 0, _page = 0;
  bool _hasMore = false, _loading = false;
  String? _error;

  /// The writer's series (AO3) or reading lists (Wattpad); null while asked.
  List<ListHit>? _lists;

  @override
  void initState() {
    super.initState();
    _load();
    authorLists(site: widget.site, author: widget.author).then(
      (l) => mounted ? setState(() => _lists = l) : null,
      onError: (_) => mounted ? setState(() => _lists = const []) : null, // the works still show
    );
  }

  /// The next page of works.
  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final found = await authorWorks(site: widget.site, author: widget.author, page: _page + 1);
      _page++;
      _works.addAll(found.works);
      _total = found.total;
      _hasMore = found.hasMore;
    } catch (e) {
      _error = errorText(e);
    }
    if (mounted) setState(() => _loading = false);
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final wattpad = widget.site == 'Wattpad';
    final noun = wattpad ? (_total == 1 ? 'story' : 'stories') : (_total == 1 ? 'work' : 'works');
    final side = ((MediaQuery.sizeOf(context).width - 840) / 2).clamp(20.0, double.infinity);
    return Scaffold(
      appBar: AppBar(leading: IconButton(tooltip: 'Back', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.arrowLeft, color: t.text))),
      body: ListView(
        padding: EdgeInsets.fromLTRB(side, 0, side, 32),
        children: [
          Row(children: [
            _Avatar(widget.author, radius: 32),
            const SizedBox(width: 16),
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(widget.author, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 26, fontWeight: FontWeight.bold, height: 1.15, color: t.text)),
                const SizedBox(height: 4),
                Text(_page == 0 ? shortSite(widget.site) : '${shortSite(widget.site)} · ${compact(_total)} $noun', style: TextStyle(fontSize: 14, color: t.muted)),
              ]),
            ),
          ]),
          if (!wattpad && !AppScope.of(context).ao3)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: Text('Logged out of AO3: it hides some works from guests.', style: TextStyle(fontSize: 13, color: t.muted)),
            ),
          if (_lists case final lists? when lists.isNotEmpty) ...[
            SectionHeading(wattpad ? 'Reading lists' : 'Series'),
            for (final l in lists) Padding(padding: const EdgeInsets.only(bottom: 8), child: ListHitCard(hit: l)),
            SectionHeading(wattpad ? 'Stories' : 'Works'),
          ] else
            const SizedBox(height: 8),
          for (final w in _works)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: ResultCard(
                result: w,
                onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => ResultDetailsPage(result: w))),
                footer: SizedBox(width: double.infinity, child: AddButton(result: w)),
              ),
            ),
          if (_error case final msg?)
            Container(
              margin: const EdgeInsets.only(top: 12),
              padding: const EdgeInsets.all(20),
              decoration: BoxDecoration(color: t.dangerContainer, borderRadius: BorderRadius.circular(20)),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(msg, style: TextStyle(fontSize: 14, color: t.onDangerContainer)),
                const SizedBox(height: 10),
                FilledButton.tonal(onPressed: _load, child: const Text('Try again')),
              ]),
            )
          else if (_loading)
            const Padding(padding: EdgeInsets.symmetric(vertical: 24), child: Center(child: CircularProgressIndicator()))
          else if (_works.isEmpty)
            Padding(
              padding: const EdgeInsets.only(top: 16),
              child: Text('No ${wattpad ? 'stories' : 'works'} to show.', style: TextStyle(fontSize: 14, color: t.muted)),
            )
          else if (_hasMore)
            Padding(padding: const EdgeInsets.only(top: 12), child: OutlinedButton(onPressed: _load, child: const Text('Load more'))),
        ],
      ),
    );
  }
}
