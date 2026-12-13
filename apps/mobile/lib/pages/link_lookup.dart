// Adding a story by link, inside Find: a pasted or shared link is looked up, its preview
// checked, then downloaded in the background (Activity), so the next one can go in right away.
// Port of crates/desktop/src/pages/download.rs, stacked for a phone.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

/// Where a link lookup is; Find shows nothing of it while there is none.
sealed class LinkState {}

class LinkLoading extends LinkState {}

class LinkFailed extends LinkState {
  LinkFailed(this.message);
  final String message;
}

class LinkFound extends LinkState {
  LinkFound(this.lookup, this.preview);
  final Lookup lookup;
  final StoryPreview preview;
}

/// The looked-up story, its skeleton while loading, or why it failed.
class LinkLookupView extends StatelessWidget {
  const LinkLookupView({super.key, required this.state, required this.onClear});
  final LinkState state;
  final VoidCallback onClear;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final app = AppScope.of(context);
    return AnimatedSwitcher(
      duration: app.prefs.reduceMotion ? Duration.zero : const Duration(milliseconds: 220),
      child: KeyedSubtree(
        key: ValueKey(state),
        child: switch (state) {
          LinkLoading() => const _PreviewSkeleton(),
          LinkFailed(:final message) => Container(
              padding: const EdgeInsets.all(20),
              decoration: BoxDecoration(color: t.dangerContainer, borderRadius: BorderRadius.circular(20)),
              child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                AppIcon(Ic.warning, size: 22, color: t.onDangerContainer),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Text("Couldn't get that story", style: TextStyle(fontWeight: FontWeight.bold, color: t.onDangerContainer)),
                    const SizedBox(height: 4),
                    Text(message, style: TextStyle(fontSize: 14, color: t.onDangerContainer)),
                    TextButton(onPressed: onClear, child: const Text('Clear')),
                  ]),
                ),
              ]),
            ),
          LinkFound(:final lookup, :final preview) => _Preview(
              info: preview,
              busy: app.isDownloading(preview.url),
              onDownload: () {
                app.startDownload(preview.url, preview.title, found: lookup);
                onClear();
              },
              onClear: onClear,
            ),
        },
      ),
    );
  }
}

class _Preview extends StatelessWidget {
  const _Preview({required this.info, required this.busy, required this.onDownload, required this.onClear});
  final StoryPreview info;
  final bool busy;
  final VoidCallback onDownload, onClear;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final existing = info.existingId != null;
    Widget stat(String icon, String text) => Row(mainAxisSize: MainAxisSize.min, children: [
          AppIcon(icon, size: 18, color: t.muted),
          const SizedBox(width: 6),
          Text(text, style: TextStyle(fontSize: 14, color: t.muted)),
        ]);
    return Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Cover(title: info.title, author: info.author, label: info.fandoms.isNotEmpty ? info.fandoms.first : info.site, width: 104),
          const SizedBox(width: 16),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Wrap(spacing: 6, runSpacing: 6, children: [
                StatusBadge(info.site, container: t.primaryContainer, on: t.onPrimaryContainer),
                if (info.status == 'Complete')
                  StatusBadge('Complete', container: t.tertiaryContainer, on: t.onTertiaryContainer)
                else if (info.status.isNotEmpty)
                  StatusBadge('In progress', container: t.secondaryContainer, on: t.onSecondaryContainer),
                if (info.rating.isNotEmpty) TagChip(info.rating),
                if (existing) StatusBadge('In your library', container: t.secondaryContainer, on: t.onSecondaryContainer),
              ]),
              const SizedBox(height: 10),
              Text(info.title, maxLines: 4, overflow: TextOverflow.ellipsis, style: TextStyle(fontFamily: 'PT Serif', fontSize: 22, fontWeight: FontWeight.bold, height: 1.15, color: t.text)),
              const SizedBox(height: 4),
              Text('by ${info.author}', style: TextStyle(fontSize: 14, color: t.muted)),
            ]),
          ),
        ]),
        const SizedBox(height: 16),
        Wrap(spacing: 18, runSpacing: 6, children: [
          stat(Ic.textAa, '${compact(info.words)} words'),
          stat(Ic.list, '${info.chapters} chapters'),
        ]),
        if (info.facts.isNotEmpty) ...[
          const SizedBox(height: 6),
          Text(info.facts.join(' · '), style: TextStyle(fontSize: 14, color: t.muted)),
        ],
        if (info.fandoms.isNotEmpty) ...[
          const SizedBox(height: 10),
          Text(info.fandoms.join(', '), style: TextStyle(fontSize: 14, fontWeight: FontWeight.w500, color: t.text)),
        ],
        if (info.summary.isNotEmpty) ...[
          const SizedBox(height: 10),
          Text(info.summary.replaceAll('\n\n', ' '), maxLines: 7, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 15, height: 1.55, color: t.muted)),
        ],
        if (info.tags.isNotEmpty) ...[
          const SizedBox(height: 12),
          Wrap(spacing: 4, runSpacing: 4, children: [for (final tag in info.tags.take(14)) TagChip(tag)]),
        ],
        const SizedBox(height: 20),
        SizedBox(
          width: double.infinity,
          height: 48,
          child: FilledButton.icon(
            onPressed: busy ? null : onDownload,
            icon: busy
                ? SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted))
                : AppIcon(Ic.download, size: 20, color: t.onPrimary),
            label: Text(busy ? 'Downloading…' : existing ? 'Update in library' : 'Download to library'),
          ),
        ),
        Center(child: TextButton(onPressed: onClear, child: const Text('Clear'))),
      ]),
    );
  }
}

/// Placeholder in the shape of the preview card while the story is looked up.
class _PreviewSkeleton extends StatelessWidget {
  const _PreviewSkeleton();

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    Widget box(double w, double h, [double r = 6]) =>
        Container(width: w, height: h, decoration: BoxDecoration(color: t.surfaceTop, borderRadius: BorderRadius.circular(r)));
    return Semantics(
      label: 'Looking up the story',
      child: Container(
        padding: const EdgeInsets.all(20),
        decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
        child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          box(104, 156, 12),
          const SizedBox(width: 16),
          Expanded(
            child: LayoutBuilder(
              builder: (_, c) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [box(80, 24, 12), const SizedBox(width: 6), box(60, 24, 12)]),
                const SizedBox(height: 12),
                box(c.maxWidth * 0.9, 24),
                const SizedBox(height: 8),
                box(c.maxWidth * 0.5, 14),
                const SizedBox(height: 18),
                box(c.maxWidth, 12),
                const SizedBox(height: 8),
                box(c.maxWidth * 0.8, 12),
              ]),
            ),
          ),
        ]),
      ),
    );
  }
}
