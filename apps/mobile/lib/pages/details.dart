// About a story, full page: cover, stats, the full summary, relationships and every tag.
// Library books add read / update / delete; search results add "Add to library". AO3 stories also
// offer Mark for later and Subscribe.
// Port of crates/desktop/src/pages/details.rs.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../share.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'author.dart';
import 'groups.dart';
import 'library.dart';
import 'lists.dart';
import 'reader.dart';
import 'reader_sheets.dart';

/// A library book's page.
class DetailsPage extends StatelessWidget {
  const DetailsPage({super.key, required this.id});
  final int id;

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final b = app.books.where((b) => b.id == id).firstOrNull;
    final url = b?.sourceUrl;
    final updating = url != null && app.isDownloading(url);
    return _Scaffold(
      child: b == null // deleted from elsewhere: nothing to show
          ? const SizedBox.shrink()
          : _FicDetails(
              fic: Fic.book(b),
              actions: [
                SizedBox(
                  width: double.infinity,
                  height: 48,
                  child: FilledButton.icon(
                    onPressed: () => Navigator.push(context, MaterialPageRoute(builder: (_) => ReaderPage(entry: b))),
                    icon: AppIcon(Ic.play, size: 20, color: t.onPrimary),
                    label: Text(b.progress > 0 ? 'Resume' : 'Start reading'),
                  ),
                ),
                const SizedBox(height: 12),
                // The other actions: one even row, the same shape each, Delete last.
                Row(children: [
                  _Action(
                    icon: Ic.folder,
                    label: app.groups.any((g) => g.books.contains(b.id)) ? 'Groups' : 'Add to group',
                    onTap: () => pickGroups(context, [b.id]),
                  ),
                  if (url != null) ...[
                    const SizedBox(width: 8),
                    _Action(icon: Ic.refresh, label: updating ? 'Updating…' : 'Update', busy: updating, onTap: updating ? null : () => app.startDownload(url, b.title)),
                  ],
                  const SizedBox(width: 8),
                  _Action(
                    icon: Ic.trash,
                    label: 'Delete',
                    danger: true,
                    onTap: () async {
                      if (await confirmDelete(context, [b]) && context.mounted) Navigator.pop(context);
                    },
                  ),
                ]),
                if (url != null && isAo3(url)) ...[const SizedBox(height: 8), _Ao3Actions(url: url)],
                // Which groups it is in.
                if (app.groups.any((g) => g.books.contains(b.id))) ...[
                  const SizedBox(height: 12),
                  Wrap(spacing: 6, runSpacing: 6, crossAxisAlignment: WrapCrossAlignment.center, children: [
                    Text('In', style: TextStyle(fontSize: 13, color: t.muted)),
                    for (final g in app.groups.where((g) => g.books.contains(b.id))) TagChip(g.name, strong: true),
                  ]),
                ],
              ],
            ),
    );
  }
}

/// A search result's page.
class ResultDetailsPage extends StatelessWidget {
  const ResultDetailsPage({super.key, required this.result});
  final StoryPreview result;

  @override
  Widget build(BuildContext context) {
    final w = result;
    return _Scaffold(
      child: _FicDetails(fic: Fic.preview(w), actions: [
        SizedBox(width: double.infinity, height: 48, child: AddButton(result: w)),
        const SizedBox(height: 12),
        Row(children: [_Action(icon: Ic.link, label: 'Open in browser', onTap: () => openInBrowser(w.url))]),
        if (isAo3(w.url)) ...[const SizedBox(height: 8), _Ao3Actions(url: w.url, later: w.markedForLater, subscribed: w.subscribed)],
      ]),
    );
  }
}

/// Add to library / Downloading… / In library, for a search result.
class AddButton extends StatelessWidget {
  const AddButton({super.key, required this.result});
  final StoryPreview result;

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final busy = app.isDownloading(result.url);
    if (app.books.any((b) => b.sourceUrl == result.url)) {
      return OutlinedButton.icon(onPressed: null, icon: AppIcon(Ic.check, size: 18, color: t.muted), label: const Text('In library'));
    }
    return FilledButton.icon(
      onPressed: busy ? null : () => app.startDownload(result.url, result.title),
      icon: busy
          ? SizedBox.square(dimension: 16, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted))
          : AppIcon(Ic.download, size: 18, color: t.onPrimary),
      label: Text(busy ? 'Downloading…' : 'Add to library'),
    );
  }
}

bool isAo3(String url) => url.startsWith('https://archiveofourown.org/');

/// AO3 works marked for later or subscribed to this session (source link -> on), over what the
/// page a story came from said.
final markedLater = <String, bool>{}, subscribedTo = <String, bool>{};

/// Forgets what the last AO3 account did this session, so a new log-in (or none) doesn't show it.
void forgetAo3Session() {
  markedLater.clear();
  subscribedTo.clear();
  kudosLeft.clear();
  bookmarked.clear();
}

/// Mark for later and Subscribe for an AO3 work: a second tap undoes it, busy while AO3 answers.
class _Ao3Actions extends StatefulWidget {
  const _Ao3Actions({required this.url, this.later, this.subscribed});
  final String url;

  /// From core when the page the story came from showed it.
  final bool? later, subscribed;

  @override
  State<_Ao3Actions> createState() => _Ao3ActionsState();
}

class _Ao3ActionsState extends State<_Ao3Actions> {
  bool _laterBusy = false, _subBusy = false;

  bool get _later => markedLater[widget.url] ?? widget.later ?? false;
  bool get _sub => subscribedTo[widget.url] ?? widget.subscribed ?? false;

  Future<void> _markForLater() async {
    setState(() => _laterBusy = true);
    final now = await ao3Toggle(
      context,
      on: !_later,
      send: (on) => listsApi.markForLater(widget.url, on),
      loggedOut: 'Log in to AO3 in Settings to mark stories for later.',
      done: 'Marked for later on AO3.',
      undone: 'Taken off Marked for later.',
    );
    if (now != null) markedLater[widget.url] = now;
    if (mounted) setState(() => _laterBusy = false);
  }

  Future<void> _subscribe() async {
    setState(() => _subBusy = true);
    final now = await ao3Toggle(
      context,
      on: !_sub,
      send: (on) => listsApi.subscribe(widget.url, on),
      loggedOut: 'Log in to AO3 in Settings to subscribe.',
      done: 'Subscribed. AO3 emails you when this story updates.',
      undone: 'Unsubscribed from this story.',
    );
    if (now != null) subscribedTo[widget.url] = now;
    if (mounted) setState(() => _subBusy = false);
  }

  @override
  Widget build(BuildContext context) => Row(children: [
        _Action(
          icon: _later ? Ic.clockFill : Ic.clock,
          label: _later ? 'Marked for later' : 'Mark for later',
          busy: _laterBusy,
          onTap: _laterBusy ? null : _markForLater,
        ),
        const SizedBox(width: 8),
        _Action(
          icon: _sub ? Ic.bellFill : Ic.bell,
          label: _sub ? 'Subscribed' : 'Subscribe',
          busy: _subBusy,
          onTap: _subBusy ? null : _subscribe,
        ),
      ]);
}

/// A secondary action under the main button: icon over a short label, all the same size.
class _Action extends StatelessWidget {
  const _Action({required this.icon, required this.label, required this.onTap, this.danger = false, this.busy = false});
  final String icon, label;
  final VoidCallback? onTap;
  final bool danger, busy;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final color = onTap == null ? t.muted : (danger ? t.onDangerContainer : t.primary);
    return Expanded(
      child: Material(
        color: danger ? t.dangerContainer.withValues(alpha: 0.5) : t.primary.withValues(alpha: 0.1),
        borderRadius: BorderRadius.circular(16),
        child: InkWell(
          borderRadius: BorderRadius.circular(16),
          onTap: onTap,
          child: SizedBox(
            height: 64,
            child: Column(mainAxisAlignment: MainAxisAlignment.center, children: [
              busy ? SizedBox.square(dimension: 20, child: CircularProgressIndicator(strokeWidth: 2, color: color)) : AppIcon(icon, size: 20, color: color),
              const SizedBox(height: 6),
              Text(label, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: color)),
            ]),
          ),
        ),
      ),
    );
  }
}

class _Scaffold extends StatelessWidget {
  const _Scaffold({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(tooltip: 'Back', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.arrowLeft, color: t.text)),
        title: const Text('About this story'),
      ),
      body: child,
    );
  }
}

class _FicDetails extends StatelessWidget {
  const _FicDetails({required this.fic, required this.actions});
  final Fic fic;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final f = fic;
    final (rels, tags) = f.splitTags;
    final p = f.progress ?? 0;
    Widget stat(String icon, String text) => Row(mainAxisSize: MainAxisSize.min, children: [
          AppIcon(icon, size: 18, color: t.muted),
          const SizedBox(width: 6),
          Text(text, style: TextStyle(fontSize: 14, color: t.muted)),
        ]);
    Widget card(Widget child) => Container(
          padding: const EdgeInsets.all(20),
          decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
          child: child,
        );
    // Tablets: a readable column instead of edge-to-edge lines.
    final side = ((MediaQuery.sizeOf(context).width - 840) / 2).clamp(20.0, double.infinity);
    return ListView(
      padding: EdgeInsets.fromLTRB(side, 8, side, 32),
      children: [
        card(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Cover.fic(f, width: 120, progress: f.progress),
            const SizedBox(width: 16),
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Wrap(spacing: 6, runSpacing: 6, children: f.badges(t)),
                const SizedBox(height: 10),
                Text(f.title, style: TextStyle(fontFamily: 'PT Serif', fontSize: 22, fontWeight: FontWeight.bold, height: 1.15, color: t.text)),
                const SizedBox(height: 4),
                if (hasAuthorPage(f.site, f.author))
                  Semantics(
                    button: true,
                    label: 'More by ${f.author}',
                    excludeSemantics: true,
                    child: InkWell(
                      borderRadius: BorderRadius.circular(8),
                      onTap: () => openAuthor(context, f.site, f.author),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(vertical: 6),
                        child: Text('by ${f.author}', style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600, color: t.primary)),
                      ),
                    ),
                  )
                else
                  Text(f.author.isEmpty ? 'Unknown author' : 'by ${f.author}', style: TextStyle(fontSize: 14, color: t.muted)),
              ]),
            ),
          ]),
          const SizedBox(height: 16),
          Wrap(spacing: 18, runSpacing: 6, children: [
            stat(Ic.textAa, '${compact(f.words)} words'),
            stat(Ic.list, '${f.chapters} ${f.chapters == '1' ? 'chapter' : 'chapters'}'),
            if (p > 0) stat(Ic.bookOpen, 'Chapter ${f.chapter + 1} · ${percentLabel(p)} read'),
          ]),
          if (f.fandoms.isNotEmpty) ...[
            const SizedBox(height: 10),
            Text(f.fandoms.join(', '), style: TextStyle(fontSize: 14, fontWeight: FontWeight.w500, color: t.text)),
          ],
          const SizedBox(height: 20),
          ...actions,
        ])),
        if (f.summary.trim().isNotEmpty) ...[
          const SectionHeading('Summary'),
          card(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            for (final para in f.summary.split('\n\n').map((p) => p.trim()).where((p) => p.isNotEmpty))
              Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: Text(para.replaceAll('\n', ' '), style: TextStyle(fontSize: 15, height: 1.6, color: t.text)),
              ),
          ])),
        ],
        if (rels.isNotEmpty) ...[
          const SectionHeading('Relationships'),
          Wrap(spacing: 6, runSpacing: 6, children: [for (final r in rels) TagChip(r)]),
        ],
        if (tags.isNotEmpty) ...[
          const SectionHeading('Tags'),
          Wrap(spacing: 6, runSpacing: 6, children: [for (final tag in tags) TagChip(tag)]),
        ],
        if (f.url case final url?) ...[const SizedBox(height: 24), _SourceLink(url)],
        // Debug sample works (lists_sample.dart) have no page on AO3 to ask.
        if (f.url case final url? when isAo3(url) && !url.contains('/works/sample_'))
          _Comments(key: ValueKey(url), url: url, chapters: int.tryParse(f.chapters.split('/').first.trim()) ?? 1),
      ],
    );
  }
}

/// Comments at the bottom of an AO3 story: a page of them, more on demand, and a button to
/// comment on any chapter as the logged-in user (port of desktop pages/comments.rs).
class _Comments extends StatefulWidget {
  const _Comments({super.key, required this.url, required this.chapters});
  final String url;
  final int chapters;

  @override
  State<_Comments> createState() => _CommentsState();
}

class _CommentsState extends State<_Comments> {
  final _list = <CommentInfo>[];
  int _pages = 0;
  bool _more = false, _loading = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    if (_loading) return;
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final page = await ao3Comments(url: widget.url, page: _pages + 1);
      if (!mounted) return;
      setState(() {
        _list.addAll(page.comments);
        _pages++;
        _more = page.hasMore;
      });
    } catch (e) {
      if (mounted) setState(() => _error = "Couldn't load the comments: ${errorText(e)}");
    }
    if (mounted) setState(() => _loading = false);
  }

  Future<void> _write() async {
    final posted = await showModalBottomSheet<bool>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      useSafeArea: true,
      builder: (_) => CommentSheet(url: widget.url, chapter: 0, chapters: widget.chapters),
    );
    if (posted != true || !mounted) return;
    // Start over from the first page; AO3 lists the new comment where it belongs.
    setState(() {
      _list.clear();
      _pages = 0;
    });
    _load();
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final loggedIn = AppScope.of(context).ao3User.isNotEmpty;
    Widget card(Widget child) => Container(
          margin: const EdgeInsets.only(bottom: 10),
          padding: const EdgeInsets.all(16),
          decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
          child: child,
        );
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      const SectionHeading('Comments'),
      if (loggedIn)
        Padding(
          padding: const EdgeInsets.only(bottom: 12),
          child: FilledButton.tonalIcon(onPressed: _write, icon: const AppIcon(Ic.comment, size: 18), label: const Text('Leave a comment')),
        )
      else
        card(Text('Log in to AO3 in Settings › Accounts to leave a comment as yourself.', style: TextStyle(fontSize: 14, color: t.muted))),
      for (final c in _list)
        card(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Wrap(spacing: 8, runSpacing: 4, crossAxisAlignment: WrapCrossAlignment.center, children: [
            Text(c.author, style: TextStyle(fontSize: 13, fontWeight: FontWeight.bold, color: t.text)),
            if (c.chapter.isNotEmpty) TagChip(c.chapter),
            Text(c.date, style: TextStyle(fontSize: 13, color: t.muted)),
          ]),
          const SizedBox(height: 8),
          for (final para in c.text.split('\n\n'))
            Padding(padding: const EdgeInsets.only(bottom: 6), child: Text(para, style: TextStyle(fontSize: 15, height: 1.5, color: t.text))),
        ])),
      if (_loading)
        const Padding(padding: EdgeInsets.all(12), child: Center(child: CircularProgressIndicator()))
      else if (_error case final e?)
        Row(children: [
          AppIcon(Ic.warning, size: 18, color: t.danger),
          const SizedBox(width: 10),
          Expanded(child: Text(e, style: TextStyle(fontSize: 14, color: t.danger))),
          TextButton(onPressed: _load, child: const Text('Try again')),
        ])
      else if (_more)
        Center(child: OutlinedButton(onPressed: _load, child: const Text('Load more comments')))
      else if (_list.isEmpty)
        Text('No comments yet. Be the first!', style: TextStyle(fontSize: 14, color: t.muted)),
    ]);
  }
}

/// "Source: <link>": tap opens it in the browser; the copy button or a long press copies it.
class _SourceLink extends StatelessWidget {
  const _SourceLink(this.url);
  final String url;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    void copy() {
      Clipboard.setData(ClipboardData(text: url));
      ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Link copied')));
    }

    return Row(children: [
      Text('Source: ', style: TextStyle(fontSize: 13, color: t.muted)),
      Expanded(
        child: InkWell(
          onTap: () => openInBrowser(url),
          onLongPress: copy,
          child: Text(url, style: TextStyle(fontSize: 13, color: t.primary, decoration: TextDecoration.underline, decorationColor: t.primary)),
        ),
      ),
      IconButton(tooltip: 'Copy link', onPressed: copy, icon: AppIcon(Ic.clipboard, size: 20, color: t.muted)),
    ]);
  }
}
