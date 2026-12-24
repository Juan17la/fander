// A list's page: an AO3 collection, series, bookmarks or one of the user's own AO3 lists, or a
// Wattpad reading list. Its works as result cards, and "Download all as a group": one story at a
// time, with a pause between them, into a library group named after the list (see AppState.downloadList).

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../share.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'author.dart';
import 'details.dart';
import 'lists.dart';

/// A list found by a search or on an author page; opens its page.
class ListHitCard extends StatelessWidget {
  const ListHitCard({super.key, required this.hit});
  final ListHit hit;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final h = hit;
    final noun = h.site == 'Wattpad' ? (h.works == 1 ? 'story' : 'stories') : (h.works == 1 ? 'work' : 'works');
    final author = h.kind == 'Author'; // a subscribed author: opens their page
    return Material(
      color: t.surface,
      borderRadius: BorderRadius.circular(20),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: () => author ? openAuthor(context, h.site, h.name) : openList(context, h.url, h.kind, h.site, name: h.name, owner: h.owner),
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Row(children: [
            Container(
              width: 48,
              height: 48,
              decoration: BoxDecoration(color: t.secondaryContainer, borderRadius: BorderRadius.circular(14)),
              child: Center(child: AppIcon(author ? Ic.user : Ic.folder, size: 24, color: t.onSecondaryContainer)),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(h.name, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontFamily: 'PT Serif', fontSize: 17, fontWeight: FontWeight.bold, height: 1.2, color: t.text)),
                const SizedBox(height: 2),
                Text([h.kind, shortSite(h.site), if (h.owner.isNotEmpty && h.owner != h.name) 'by ${h.owner}'].join(' · '), maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.muted)),
              ]),
            ),
            // Subscriptions come without a count.
            if (h.works > 0) ...[
              const SizedBox(width: 8),
              Text('${compact(h.works)} $noun', style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.text)),
            ],
          ]),
        ),
      ),
    );
  }
}

/// [personal]: one of the user's own AO3 lists, asked fresh each time, so it offers Refresh.
void openList(BuildContext context, String url, String kind, String site, {String name = '', String owner = '', bool personal = false}) =>
    Navigator.push(context, MaterialPageRoute(builder: (_) => ListPage(url: url, kind: kind, site: site, name: name, owner: owner, personal: personal)));

class ListPage extends StatefulWidget {
  const ListPage({super.key, required this.url, required this.kind, required this.site, this.name = '', this.owner = '', this.personal = false});
  final String url, kind, site, name, owner;
  final bool personal;

  @override
  State<ListPage> createState() => _ListPageState();
}

class _ListPageState extends State<ListPage> {
  late String _name = widget.name;
  late String _owner = widget.owner; // a collection's page doesn't name its owner; the search did
  final _works = <StoryPreview>[];
  int _total = 0, _page = 0;
  bool _hasMore = false, _loading = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load({bool refresh = false}) async {
    setState(() {
      _loading = true;
      _error = null;
      if (refresh) {
        _works.clear();
        _page = _total = 0;
        _hasMore = false;
      }
    });
    try {
      final found = await listsApi.listWorks(widget.url, _page + 1);
      _page++;
      _works.addAll(found.works);
      _total = found.total;
      _hasMore = found.hasMore;
      if (found.name.isNotEmpty) _name = found.name;
      if (found.owner.isNotEmpty) _owner = found.owner;
    } catch (e) {
      _error = errorText(e);
    }
    if (mounted) setState(() => _loading = false);
  }

  bool get _wattpad => widget.site == 'Wattpad';

  /// More than 15 stories, or a count the site doesn't give: say first how long it takes and why, then start.
  Future<void> _downloadAll() async {
    final app = AppScope.of(context);
    final n = _total > 0 ? _total : (_hasMore ? null : _works.length);
    if (downloadAllPrompt(n, wattpad: _wattpad) case (final title, final text)) {
      final ok = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(title),
          content: Text(text),
          actions: [
            TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancel')),
            FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Download all')),
          ],
        ),
      );
      if (ok != true) return;
    }
    app.downloadList(widget.url, _name.isEmpty ? widget.kind : _name, widget.site, n ?? 0);
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final count = listCount(_total, _works.length, hasMore: _hasMore, wattpad: _wattpad);
    final job = app.listJob?.url == widget.url ? app.listJob : null;
    final running = job != null && !job.finished;
    final busyElsewhere = app.listJob != null && !app.listJob!.finished && !running;
    final group = app.groups.where((g) => g.sourceUrl == widget.url).firstOrNull;
    final side = ((MediaQuery.sizeOf(context).width - 840) / 2).clamp(20.0, double.infinity);
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(tooltip: 'Back', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.arrowLeft, color: t.text)),
        actions: [
          if (widget.personal) IconButton(tooltip: 'Refresh', onPressed: _loading ? null : () => _load(refresh: true), icon: AppIcon(Ic.refresh, color: t.text)),
          IconButton(tooltip: 'Open in browser', onPressed: () => openInBrowser(widget.url), icon: AppIcon(Ic.link, color: t.text)),
        ],
      ),
      body: ListView(
        padding: EdgeInsets.fromLTRB(side, 0, side, 32),
        children: [
          Wrap(spacing: 6, children: [
            StatusBadge(widget.kind, container: t.secondaryContainer, on: t.onSecondaryContainer),
            StatusBadge(shortSite(widget.site), container: t.primaryContainer, on: t.onPrimaryContainer),
          ]),
          const SizedBox(height: 10),
          Text(_name.isEmpty ? widget.kind : _name, style: TextStyle(fontFamily: 'PT Serif', fontSize: 26, fontWeight: FontWeight.bold, height: 1.15, color: t.text)),
          const SizedBox(height: 4),
          Row(children: [
            if (_owner.isNotEmpty)
              Flexible(
                child: hasAuthorPage(widget.site, _owner.split(', ').first)
                    ? InkWell(
                        borderRadius: BorderRadius.circular(8),
                        onTap: () => openAuthor(context, widget.site, _owner),
                        child: Padding(
                          padding: const EdgeInsets.symmetric(vertical: 4),
                          child: Text('by $_owner', overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600, color: t.primary)),
                        ),
                      )
                    : Text('by $_owner', overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14, color: t.muted)),
              ),
            if (_owner.isNotEmpty && count != null) Text('  ·  ', style: TextStyle(color: t.muted)),
            if (count != null) Text(count, style: TextStyle(fontSize: 14, color: t.muted)),
          ]),
          const SizedBox(height: 16),
          if (running)
            Container(
              padding: const EdgeInsets.all(16),
              decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
              child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                Row(children: [
                  Expanded(
                    child: Text(
                      job.stopping ? 'Stopping after this story…' : 'Downloading ${job.progress}${job.failed > 0 ? ' · ${job.failed} failed' : ''}',
                      style: TextStyle(fontWeight: FontWeight.w600, color: t.text),
                    ),
                  ),
                  TextButton(onPressed: job.stopping ? null : app.stopList, child: const Text('Stop')),
                ]),
                const SizedBox(height: 8),
                ClipRRect(
                  borderRadius: BorderRadius.circular(3),
                  child: LinearProgressIndicator(value: job.total == 0 ? null : job.done / job.total, minHeight: 6, color: t.primary, backgroundColor: t.surfaceHi),
                ),
                const SizedBox(height: 8),
                Text('One at a time, with a pause between stories. Keep Fander open.', style: TextStyle(fontSize: 13, color: t.muted)),
              ]),
            )
          else
            SizedBox(
              height: 48,
              child: FilledButton.icon(
                onPressed: busyElsewhere || (_page == 0 && _loading) || (_page > 0 && _works.isEmpty) ? null : _downloadAll,
                icon: AppIcon(Ic.download, size: 20),
                label: Text(group == null ? 'Download all as a group' : 'Download the rest into "${group.name}"', overflow: TextOverflow.ellipsis),
              ),
            ),
          if (busyElsewhere)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text('Another list is downloading ("${app.listJob!.name}"). One at a time keeps the sites happy.', style: TextStyle(fontSize: 13, color: t.muted)),
            )
          else if (!running && group != null)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text('Stories you already have are only added to the group, not downloaded again.', style: TextStyle(fontSize: 13, color: t.muted)),
            ),
          if (!_wattpad && !app.ao3)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: Text('Logged out of AO3: it hides some works from guests.', style: TextStyle(fontSize: 13, color: t.muted)),
            ),
          const SizedBox(height: 4),
          for (final w in _works)
            Padding(
              padding: const EdgeInsets.only(top: 12),
              child: ResultCard(
                result: w,
                onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => ResultDetailsPage(result: w))),
                onAuthor: hasAuthorPage(w.site, w.author) ? () => openAuthor(context, w.site, w.author) : null,
                footer: SizedBox(width: double.infinity, child: AddButton(result: w)),
              ),
            ),
          if (_error case final msg?)
            LoadError(msg, onRetry: _load)
          else if (_loading)
            const Padding(padding: EdgeInsets.symmetric(vertical: 24), child: Center(child: CircularProgressIndicator()))
          else if (_works.isEmpty)
            Padding(
              padding: const EdgeInsets.only(top: 16),
              child: Text(emptyListText(widget.kind, _total), style: TextStyle(fontSize: 14, color: t.muted)),
            )
          else if (_hasMore)
            Padding(padding: const EdgeInsets.only(top: 12), child: OutlinedButton(onPressed: _load, child: const Text('Load more'))),
        ],
      ),
    );
  }
}
