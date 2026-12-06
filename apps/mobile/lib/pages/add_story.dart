// Add story: paste a link and download it.
// shortcut: downloads in one step; the feature/mobile-add-story branch adds the look-up preview.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

class AddStoryPage extends StatefulWidget {
  const AddStoryPage({super.key, required this.onAdded});
  final VoidCallback onAdded;

  @override
  State<AddStoryPage> createState() => _AddStoryPageState();
}

class _AddStoryPageState extends State<AddStoryPage> {
  final _url = TextEditingController();
  bool _busy = false;
  String? _error;

  Future<void> _paste() async {
    final clip = await Clipboard.getData(Clipboard.kTextPlain);
    if (clip?.text != null) setState(() => _url.text = clip!.text!.trim());
  }

  Future<void> _download() async {
    final url = _url.text.trim();
    if (url.isEmpty) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    final app = AppScope.of(context);
    try {
      await addFromUrl(url: url);
      await app.refreshBooks();
      _url.clear();
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Added to your library')));
        widget.onAdded();
      }
    } catch (e) {
      setState(() => _error = errorText(e));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return ListView(padding: const EdgeInsets.fromLTRB(20, 16, 20, 24), children: [
      const LargeTitle('Add story', subtitle: 'AO3, FanFiction.net and other FicHub sites'),
      const SizedBox(height: 24),
      TextField(
        controller: _url,
        enabled: !_busy,
        keyboardType: TextInputType.url,
        decoration: InputDecoration(
          hintText: 'Paste a story link',
          prefixIcon: Padding(padding: const EdgeInsets.all(12), child: AppIcon(Ic.link, size: 20, color: t.muted)),
          suffixIcon: IconButton(onPressed: _busy ? null : _paste, icon: AppIcon(Ic.clipboard, size: 20, color: t.muted), tooltip: 'Paste'),
        ),
        onSubmitted: (_) => _download(),
      ),
      const SizedBox(height: 16),
      Align(
        alignment: Alignment.centerLeft,
        child: FilledButton.icon(
          onPressed: _busy ? null : _download,
          icon: _busy
              ? SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted))
              : AppIcon(Ic.download, size: 20, color: t.onPrimary),
          label: Text(_busy ? 'Downloading…' : 'Download to library'),
        ),
      ),
      if (_error != null) ...[
        const SizedBox(height: 16),
        Container(
          padding: const EdgeInsets.all(16),
          decoration: BoxDecoration(color: t.dangerContainer, borderRadius: BorderRadius.circular(16)),
          child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            AppIcon(Ic.warning, size: 20, color: t.onDangerContainer),
            const SizedBox(width: 12),
            Expanded(child: Text(_error!, style: TextStyle(color: t.onDangerContainer))),
          ]),
        ),
      ],
    ]);
  }
}
