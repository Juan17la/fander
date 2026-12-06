// Add story: paste a link -> look it up -> check the preview -> download into the library.
// Port of crates/desktop/src/pages/download.rs, stacked for a phone.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'reader.dart';

const _sites = ['Archive of Our Own', 'FanFiction.net', 'FictionPress', 'SpaceBattles', 'Sufficient Velocity', 'Royal Road'];

sealed class _State {}

class _Idle extends _State {}

class _Loading extends _State {}

class _Failed extends _State {
  _Failed(this.message);
  final String message;
}

class _Found extends _State {
  _Found(this.lookup, this.preview);
  final Lookup lookup;
  final StoryPreview preview;
}

class _Added extends _State {
  _Added(this.id);
  final int id;
}

class AddStoryPage extends StatefulWidget {
  const AddStoryPage({super.key, required this.onGoToLibrary});
  final VoidCallback onGoToLibrary;

  @override
  State<AddStoryPage> createState() => AddStoryPageState();
}

class AddStoryPageState extends State<AddStoryPage> {
  final _url = TextEditingController();
  final _focus = FocusNode();
  _State _state = _Idle();
  bool _busy = false; // downloading the found story

  @override
  void dispose() {
    _url.dispose();
    _focus.dispose();
    super.dispose();
  }

  /// A link shared from another app: fill it in and look it up right away.
  void lookUpShared(String url) {
    if (_state is _Loading || _busy) return;
    _url.text = url;
    _lookUp();
  }

  Future<void> _paste() async {
    final text = (await Clipboard.getData(Clipboard.kTextPlain))?.text?.trim();
    if (text == null || text.isEmpty) return;
    _url.text = text;
    await _lookUp();
  }

  Future<void> _lookUp() async {
    final url = _url.text.trim();
    if (url.isEmpty || _state is _Loading) return;
    _focus.unfocus();
    setState(() => _state = _Loading());
    try {
      final found = await lookUp(url: url);
      if (mounted) setState(() => _state = _Found(found, found.preview()));
    } catch (e) {
      if (mounted) setState(() => _state = _Failed(errorText(e)));
    }
  }

  Future<void> _download(Lookup found) async {
    if (_busy) return;
    final app = AppScope.of(context);
    setState(() => _busy = true);
    try {
      final id = await found.download();
      await app.refreshBooks();
      if (mounted) setState(() => _state = _Added(id));
    } catch (e) {
      if (mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('Download failed: ${errorText(e)}')));
    }
    if (mounted) setState(() => _busy = false);
  }

  void _reset() => setState(() {
        _state = _Idle();
        _url.clear();
      });

  void _openBook(int id) {
    final entry = AppScope.of(context).books.where((b) => b.id == id).firstOrNull;
    if (entry != null) Navigator.push(context, MaterialPageRoute(builder: (_) => ReaderPage(entry: entry)));
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final loading = _state is _Loading;
    return ListView(
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      padding: const EdgeInsets.fromLTRB(20, 16, 20, 32),
      children: [
        const LargeTitle('Add a story'),
        const SizedBox(height: 4),
        Text('Paste a link and check the details before it goes into your library. It downloads straight to this phone.',
            style: TextStyle(fontSize: 15, color: t.muted)),
        const SizedBox(height: 20),
        TextField(
          controller: _url,
          focusNode: _focus,
          enabled: !loading,
          keyboardType: TextInputType.url,
          textInputAction: TextInputAction.search,
          onSubmitted: (_) => _lookUp(),
          onTapOutside: (_) => _focus.unfocus(),
          decoration: InputDecoration(
            hintText: 'archiveofourown.org/works/…',
            prefixIcon: Padding(padding: const EdgeInsets.all(12), child: AppIcon(Ic.link, size: 20, color: t.muted)),
            suffixIcon: IconButton(onPressed: loading ? null : _paste, tooltip: 'Paste and look up', icon: AppIcon(Ic.clipboard, size: 20, color: t.muted)),
          ),
        ),
        const SizedBox(height: 12),
        SizedBox(
          width: double.infinity,
          height: 48,
          child: FilledButton.icon(
            onPressed: loading ? null : _lookUp,
            icon: loading
                ? SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted))
                : AppIcon(Ic.search, size: 20, color: t.onPrimary),
            label: Text(loading ? 'Looking up…' : 'Look up'),
          ),
        ),
        const SizedBox(height: 16),
        Wrap(spacing: 6, runSpacing: 6, crossAxisAlignment: WrapCrossAlignment.center, children: [
          Text('Works with', style: TextStyle(fontSize: 13, color: t.muted)),
          for (final s in _sites) TagChip(s),
        ]),
        const SizedBox(height: 24),
        AnimatedSwitcher(
          duration: AppScope.of(context).prefs.reduceMotion ? Duration.zero : const Duration(milliseconds: 220),
          child: KeyedSubtree(key: ValueKey(_state), child: _body(t)),
        ),
      ],
    );
  }

  Widget _body(Palette t) => switch (_state) {
        _Idle() => _RecentDownloads(onOpen: _openBook),
        _Loading() => const _PreviewSkeleton(),
        _Failed(:final message) => Container(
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
                ]),
              ),
            ]),
          ),
        _Found(:final lookup, :final preview) => _Preview(info: preview, busy: _busy, onDownload: () => _download(lookup), onClear: _reset),
        _Added(:final id) => Container(
            padding: const EdgeInsets.all(28),
            decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
            child: Column(children: [
              AppIcon(Ic.checkCircle, size: 44, color: t.primary),
              const SizedBox(height: 12),
              Text('Added to your library', style: TextStyle(fontSize: 22, fontWeight: FontWeight.bold, color: t.text)),
              const SizedBox(height: 20),
              SizedBox(
                width: double.infinity,
                child: FilledButton.icon(onPressed: () => _openBook(id), icon: AppIcon(Ic.bookOpen, size: 20, color: t.onPrimary), label: const Text('Start reading')),
              ),
              const SizedBox(height: 8),
              Row(mainAxisAlignment: MainAxisAlignment.center, children: [
                TextButton(onPressed: _reset, child: const Text('Add another')),
                TextButton(onPressed: widget.onGoToLibrary, child: const Text('Go to library')),
              ]),
            ]),
          ),
      };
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
        if (busy) ...[
          const SizedBox(height: 12),
          ClipRRect(borderRadius: BorderRadius.circular(2), child: LinearProgressIndicator(minHeight: 4, color: t.primary, backgroundColor: t.surfaceTop)),
        ] else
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

/// Idle state: the last stories downloaded from links, one tap from reading.
class _RecentDownloads extends StatelessWidget {
  const _RecentDownloads({required this.onOpen});
  final ValueChanged<int> onOpen;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final recent = AppScope.of(context).books.where((b) => b.sourceUrl != null).take(4).toList();
    if (recent.isEmpty) return const SizedBox.shrink();
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      const SectionHeading('Recently downloaded'),
      Container(
        decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
        padding: const EdgeInsets.symmetric(vertical: 6),
        child: Column(children: [
          for (final b in recent)
            ListTile(
              onTap: () => onOpen(b.id),
              leading: Cover(title: b.title, author: b.author, label: coverLabel(b), width: 36, progress: b.progress),
              title: Text(b.title, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
              subtitle: Text('${b.author} · ${b.site} · ${compact(b.words)} words', maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.muted)),
              trailing: AppIcon(Ic.caretRight, size: 18, color: t.muted),
            ),
        ]),
      ),
    ]);
  }
}
