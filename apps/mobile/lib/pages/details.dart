// About a story: cover, stats, the full summary and every tag, plus read / update / delete.
// Port of crates/desktop/src/pages/details.rs.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../theme.dart';
import '../widgets.dart';
import 'library.dart';
import 'reader.dart';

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
    Widget stat(String icon, String text) => Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        AppIcon(icon, size: 18, color: t.muted),
        const SizedBox(width: 6),
        Text(text, style: TextStyle(fontSize: 14, color: t.muted)),
      ],
    );
    Widget card(Widget child) => Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
      child: child,
    );

    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          tooltip: 'Back',
          onPressed: () => Navigator.pop(context),
          icon: AppIcon(Ic.arrowLeft, color: t.text),
        ),
        title: const Text('About this story'),
      ),
      body:
          b ==
              null // deleted from elsewhere: nothing to show
          ? const SizedBox.shrink()
          : ListView(
              padding: const EdgeInsets.fromLTRB(20, 8, 20, 32),
              children: [
                card(
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Cover(title: b.title, author: b.author, label: coverLabel(b), width: 120, progress: b.progress),
                          const SizedBox(width: 16),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Wrap(
                                  spacing: 6,
                                  runSpacing: 6,
                                  children: [
                                    if (b.site.isNotEmpty) StatusBadge(b.site, container: t.primaryContainer, on: t.onPrimaryContainer),
                                    if (b.status == 'Complete')
                                      StatusBadge('Complete', container: t.tertiaryContainer, on: t.onTertiaryContainer)
                                    else if (b.status.isNotEmpty)
                                      StatusBadge(b.status, container: t.secondaryContainer, on: t.onSecondaryContainer),
                                    if (b.rating.isNotEmpty) TagChip(b.rating),
                                  ],
                                ),
                                const SizedBox(height: 10),
                                Text(
                                  b.title,
                                  style: TextStyle(fontFamily: 'PT Serif', fontSize: 22, fontWeight: FontWeight.bold, height: 1.15, color: t.text),
                                ),
                                const SizedBox(height: 4),
                                Text(b.author.isEmpty ? 'Unknown author' : 'by ${b.author}', style: TextStyle(fontSize: 14, color: t.muted)),
                              ],
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 16),
                      Wrap(
                        spacing: 18,
                        runSpacing: 6,
                        children: [
                          stat(Ic.textAa, '${compact(b.words)} words'),
                          stat(Ic.list, '${b.chapters} chapters'),
                          if (b.progress > 0) stat(Ic.bookOpen, 'Chapter ${b.chapter + 1} · ${percentLabel(b.progress)} read'),
                        ],
                      ),
                      if (b.fandoms.isNotEmpty) ...[
                        const SizedBox(height: 10),
                        Text(
                          b.fandoms.join(', '),
                          style: TextStyle(fontSize: 14, fontWeight: FontWeight.w500, color: t.text),
                        ),
                      ],
                      const SizedBox(height: 20),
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
                      Row(
                        children: [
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
                        ],
                      ),
                    ],
                  ),
                ),
                if (b.summary.trim().isNotEmpty) ...[
                  const SectionHeading('Summary'),
                  card(
                    Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        for (final p in b.summary.split('\n\n').map((p) => p.trim()).where((p) => p.isNotEmpty))
                          Padding(
                            padding: const EdgeInsets.only(bottom: 10),
                            child: Text(p.replaceAll('\n', ' '), style: TextStyle(fontSize: 15, height: 1.6, color: t.text)),
                          ),
                      ],
                    ),
                  ),
                ],
                if (b.tags.isNotEmpty) ...[
                  const SectionHeading('Tags'),
                  Wrap(spacing: 6, runSpacing: 6, children: [for (final tag in b.tags) TagChip(tag)]),
                ],
                if (url != null) ...[const SizedBox(height: 24), SelectableText('Source: $url', style: TextStyle(fontSize: 13, color: t.muted))],
              ],
            ),
    );
  }
}
