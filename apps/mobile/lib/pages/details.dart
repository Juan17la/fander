// About a story, full page: cover, stats, the full summary, relationships and every tag.
// Library books add read / update / delete; search results add "Add to library".
// Port of crates/desktop/src/pages/details.rs.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../share.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'author.dart';
import 'groups.dart';
import 'library.dart';
import 'reader.dart';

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
                const SizedBox(height: 8),
                // Which groups it is in; the button puts it in more or takes it out.
                Row(children: [
                  Expanded(
                    child: Wrap(spacing: 6, runSpacing: 6, children: [
                      for (final g in app.groups.where((g) => g.books.contains(b.id))) TagChip(g.name, strong: true),
                    ]),
                  ),
                  TextButton.icon(
                    onPressed: () => pickGroups(context, [b.id]),
                    icon: AppIcon(Ic.folder, size: 20, color: t.primary),
                    label: Text(app.groups.any((g) => g.books.contains(b.id)) ? 'Groups' : 'Add to group'),
                  ),
                ]),
                Row(children: [
                  if (url != null)
                    Expanded(
                      child: TextButton.icon(
                        onPressed: updating ? null : () => app.startDownload(url, b.title),
                        icon: updating
                            ? SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted))
                            : AppIcon(Ic.refresh, size: 20, color: t.primary),
                        label: Text(updating ? 'Updating…' : 'Check for new chapters'),
                      ),
                    ),
                  TextButton.icon(
                    onPressed: () async {
                      if (await confirmDelete(context, [b]) && context.mounted) Navigator.pop(context);
                    },
                    style: TextButton.styleFrom(foregroundColor: t.onDangerContainer),
                    icon: AppIcon(Ic.trash, size: 20, color: t.onDangerContainer),
                    label: const Text('Delete'),
                  ),
                ]),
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
    final t = Palette.of(context);
    final w = result;
    return _Scaffold(
      child: _FicDetails(fic: Fic.preview(w), actions: [
        SizedBox(width: double.infinity, height: 48, child: AddButton(result: w)),
        const SizedBox(height: 8),
        TextButton.icon(onPressed: () => openInBrowser(w.url), icon: AppIcon(Ic.link, size: 20, color: t.primary), label: const Text('Open in browser')),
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
            Cover(title: f.title, author: f.author, label: f.coverLabel, width: 120, progress: f.progress),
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
        if (f.url case final url?) ...[const SizedBox(height: 24), SelectableText('Source: $url', style: TextStyle(fontSize: 13, color: t.muted))],
      ],
    );
  }
}
