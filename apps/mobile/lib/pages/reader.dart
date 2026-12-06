// Reader: one chapter at a time in the page colors and reading font; tap a paragraph to hear it.
// shortcut: no sentence highlight, typography sheet, contents, progress saving or player bar yet;
// the feature/mobile-reader branch adds them.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

class ReaderPage extends StatefulWidget {
  const ReaderPage({super.key, required this.entry});
  final BookEntry entry;

  @override
  State<ReaderPage> createState() => _ReaderPageState();
}

class _ReaderPageState extends State<ReaderPage> {
  Book? _book;
  List<String> _titles = [];
  List<BlockView> _blocks = [];
  late int _chapter = widget.entry.chapter;
  String? _error;
  int? _playing;
  Timer? _poll;
  final _scroll = ScrollController();

  @override
  void initState() {
    super.initState();
    _open();
  }

  Future<void> _open() async {
    try {
      final book = await openBook(path: widget.entry.path);
      _book = book;
      _titles = book.chapterTitles();
      await _load(_chapter.clamp(0, _titles.length - 1));
      if (voiceModelInstalled() && mounted) await warmUp(voice: AppScope.of(context).prefs.voice);
    } catch (e) {
      setState(() => _error = errorText(e));
    }
  }

  Future<void> _load(int chapter) async {
    final blocks = await _book!.chapter(index: chapter);
    setState(() {
      _chapter = chapter;
      _blocks = blocks;
    });
    if (_scroll.hasClients) _scroll.jumpTo(0);
  }

  Future<void> _speakFrom(BlockView b) async {
    final items = [for (final s in b.sentences) b.text.substring(s.start, s.end)];
    if (items.isEmpty) return;
    final prefs = AppScope.of(context).prefs;
    final job = await speak(items: items, voice: prefs.voice, speed: prefs.speed);
    _poll?.cancel();
    _poll = Timer.periodic(const Duration(milliseconds: 150), (_) {
      final s = speakState();
      if (s.job != job) return;
      setState(() {
        _playing = s.playing;
        if (s.error != null) _error = s.error;
      });
      if (s.finished || s.error != null) _poll?.cancel();
    });
  }

  @override
  void dispose() {
    _poll?.cancel();
    stopSpeaking();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final p = app.prefs;
    final title = _titles.isEmpty ? widget.entry.title : _titles[_chapter];
    return Scaffold(
      backgroundColor: t.pageBg,
      appBar: AppBar(
        backgroundColor: t.pageBg,
        foregroundColor: t.pageText,
        leading: IconButton(onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.arrowLeft, color: t.pageText), tooltip: 'Back'),
        title: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(widget.entry.title, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 12, color: t.pageMuted)),
          Text(title, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 16, fontWeight: FontWeight.w600, color: t.pageText)),
        ]),
        actions: [
          IconButton(
            onPressed: _chapter > 0 ? () => _load(_chapter - 1) : null,
            icon: AppIcon(Ic.caretLeft, color: _chapter > 0 ? t.pageText : t.pageMuted),
            tooltip: 'Previous chapter',
          ),
          IconButton(
            onPressed: _chapter < _titles.length - 1 ? () => _load(_chapter + 1) : null,
            icon: AppIcon(Ic.caretRight, color: _chapter < _titles.length - 1 ? t.pageText : t.pageMuted),
            tooltip: 'Next chapter',
          ),
        ],
      ),
      body: _error != null
          ? Padding(padding: const EdgeInsets.all(20), child: Text(_error!, style: TextStyle(color: t.pageText)))
          : ListView.builder(
              controller: _scroll,
              padding: const EdgeInsets.fromLTRB(22, 8, 22, 40),
              itemCount: _blocks.length,
              itemBuilder: (_, i) {
                final b = _blocks[i];
                if (b.kind == BlockKind.rule) return Divider(color: t.pageMuted, indent: 80, endIndent: 80, height: 40);
                final heading = b.kind == BlockKind.heading;
                return GestureDetector(
                  onTap: voiceModelInstalled() ? () => _speakFrom(b) : null,
                  child: Padding(
                    padding: EdgeInsets.only(bottom: p.fontSize * 0.8, left: b.kind == BlockKind.quote ? 20 : 0),
                    child: Text(
                      b.text,
                      style: TextStyle(
                        fontFamily: p.fontFamily,
                        fontSize: heading ? p.fontSize * 1.4 : p.fontSize,
                        fontWeight: heading ? FontWeight.bold : FontWeight.normal,
                        fontStyle: b.kind == BlockKind.quote ? FontStyle.italic : FontStyle.normal,
                        height: heading ? 1.2 : p.lineHeight,
                        color: t.pageText,
                      ),
                    ),
                  ),
                );
              },
            ),
      bottomNavigationBar: _playing == null
          ? null
          : SafeArea(
              child: Padding(
                padding: const EdgeInsets.all(12),
                child: Text('Speaking sentence ${_playing! + 1}', style: TextStyle(color: t.pageMuted)),
              ),
            ),
    );
  }
}
