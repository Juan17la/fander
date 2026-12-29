// Reader: one chapter at a time, read aloud with the spoken sentence highlighted.
// Mirrors crates/desktop/src/pages/reader.rs (narration, auto-continue, restart on voice/speed change,
// progress saving). Double-tap a sentence to read from it, as double-click does on desktop; long-press
// selects it and offers "Read aloud from here" / "Read this".
// Pages layout: swipe (flick or 48dp drag), or tap the left/right edge, to turn one screen at a time (desktop page_turn).

import 'dart:async';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:scrollable_positioned_list/scrollable_positioned_list.dart';

import '../app_state.dart';
import '../media.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'languages.dart';
import 'reader_sheets.dart';

/// Everything in the reader, sheets included, takes the page colors (as desktop's `for_page`).
class ReaderPage extends StatelessWidget {
  const ReaderPage({super.key, required this.entry});
  final BookEntry entry;

  @override
  Widget build(BuildContext context) => Theme(data: Palette.of(context).forPage().toThemeData(), child: _Reader(entry: entry));
}

class _Reader extends StatefulWidget {
  const _Reader({required this.entry});
  final BookEntry entry;

  @override
  State<_Reader> createState() => _ReaderPageState();
}

/// A read-aloud run over one chapter.
class _Narration {
  _Narration(this.job, this.chapter, this.items, this.only);
  final int job, chapter;
  final bool only; // "Read this": one sentence, then stop instead of continuing
  final List<NarrationItem> items;
  int? current = 0; // highlight the start right away, before the first audio is ready
  bool paused = false;
  bool speaking = false; // audio has started; until then the play button shows a spinner
}

class _ReaderPageState extends State<_Reader> with SingleTickerProviderStateMixin {
  late AppState _app;
  Book? _book;
  List<String> _titles = [];
  List<int> _offsets = [0]; // blocks before each chapter; last = total
  List<BlockView> _blocks = [];
  int _chapter = 0;
  String? _error;

  var _scroll = ItemScrollController();
  var _positions = ItemPositionsListener.create();
  var _scrollBy = ScrollOffsetController();
  // Two-page view (Pages on a wide landscape screen): the right page is a second list that
  // follows the left one, starting where it ends.
  var _mirror = ItemScrollController();
  var _mirrorPositions = ItemPositionsListener.create();
  bool _twoUp = false;
  bool _ready = false; // the current chapter's text has arrived
  bool _syncQueued = false;
  double _viewport = 600; // list height, for the Pages step
  double _dragDx = 0; // Pages: horizontal drag so far, so a slow swipe turns the page too
  double _width = 360; // list width, for the page slide
  /// Pages: how far the page is pushed sideways (follows the finger, then slides out and the next one in).
  late final _slide = AnimationController.unbounded(vsync: this);
  bool _turning = false;
  /// Pages: where each page's text ends (list pixels), at a line boundary; below it is covered.
  double? _cutL, _cutR;
  final _leftPage = GlobalKey(), _rightPage = GlobalKey();
  /// Pages: the steps taken forward, so a page back lands exactly where that page began.
  final _back = <double>[];

  /// Continuous: list index = blocks before the chapter + block; other chapters' text (original) by chapter.
  final Map<int, List<BlockView>> _cache = {};
  final Set<int> _fetching = {};
  int _top = 0; // first block on screen, in the current chapter
  ReadMode? _builtMode;
  bool get _continuous => _app.prefs.mode == ReadMode.continuous;
  int get _base => _continuous ? _offsets[_chapter] : 0;
  (int, Span)? _selected; // long-pressed sentence, highlighted while its menu is open

  /// Bottom of the list the read-aloud pill can cover (52dp pill, 16dp margin, a little air).
  double get _playerSpace => _tts ? 80.0 : 0;

  /// The top bars float over the text: toolbar and title strip.
  static const _barsHeight = kToolbarHeight + 52;
  int _initialBlock = 0;

  _Narration? _nar;
  (int, NarrationItem)? _resume; // (chapter, item): where Play and voice/speed changes pick up again
  Timer? _poll, _restart, _saveTimer;
  bool _tts = false; // read-aloud starts off on every visit; the top bar's headphones turn it on for this one

  /// Top bars and the read-aloud pill: shown on open and on a tap, hidden after a few idle seconds or a scroll.
  bool _chrome = true;
  bool _kudosSending = false;
  Timer? _chromeTimer;

  void _showChrome() {
    _chromeTimer?.cancel();
    if (!_chrome) setState(() => _chrome = true);
    _chromeTimer = Timer(const Duration(seconds: 4), _hideChrome);
  }

  void _hideChrome() {
    _chromeTimer?.cancel();
    if (mounted && _chrome) setState(() => _chrome = false);
  }

  /// Bumped on every setState, so the open read-aloud sheet follows the reader's state.
  final _changed = ValueNotifier(0);

  @override
  void setState(VoidCallback fn) {
    super.setState(fn);
    _changed.value++;
  }

  (int, int) _saved = (-1, -1);

  // Reading time (desktop's `log_reading`): logged every 30 s while the page moved in the last
  // 5 minutes (in the foreground) or read-aloud is playing.
  Timer? _beatTimer;
  var _beat = DateTime.now(), _activeAt = DateTime.now();

  void _logReading() {
    final now = DateTime.now();
    final secs = now.difference(_beat).inSeconds.clamp(0, 30);
    _beat = now;
    final n = _nar;
    final listening = n != null && n.speaking && !n.paused;
    final foreground = WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed;
    if (secs > 0 && (listening || (foreground && now.difference(_activeAt) < const Duration(minutes: 5)))) {
      logReading(id: widget.entry.id, seconds: secs);
    }
  }

  // Translation (desktop's `Translation`): the chapter on screen, translated a few blocks at a time.
  String? _lang; // language the book is written in, if recognized
  String? _to; // translating into; null shows the original
  int _trJob = -1, _trChapter = -1, _trDone = 0, _trTotal = 0; // sentences, for the dialog
  bool _trFinished = false; // the chapter is shown translated (all at once, never half)
  Timer? _trPoll;
  (int, int)? _narrateAfter; // read-aloud waits for the chapter's translation, then starts here

  /// The voice that reads the page: the chosen one, unless the page is in a language it can't speak.
  int get _voice {
    final lang = _to ?? _lang;
    return lang == null ? _app.prefs.voice : voiceFor(lang: lang, preferred: _app.prefs.voice);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _app = AppScope.of(context);
  }

  @override
  void initState() {
    super.initState();
    _open();
    _showChrome();
    _beatTimer = Timer.periodic(const Duration(seconds: 30), (_) => _logReading());
  }

  Future<void> _open() async {
    try {
      final book = await openBook(path: widget.entry.path, title: widget.entry.title);
      final counts = book.blockCounts();
      _offsets = [0];
      for (final c in counts) {
        _offsets.add(_offsets.last + c);
      }
      _book = book;
      _lang = book.language();
      _titles = book.chapterTitles();
      _saved = (widget.entry.chapter, widget.entry.block);
      await _load(widget.entry.chapter.clamp(0, _titles.length - 1), widget.entry.block);
      // Lock screen, notification and headset buttons drive this reader.
      media.controls = (
        play: () => _nar?.paused ?? true ? _togglePlay() : null,
        pause: () => _nar != null && !_nar!.paused ? _togglePlay() : null,
        next: () => _step(1),
        previous: () => _step(-1),
        stop: _stop,
      );
    } catch (e) {
      if (mounted) setState(() => _error = errorText(e));
    }
  }

  /// Shows `chapter` starting at `block`. A fresh list (and controllers) per chapter keeps jumps exact.
  Future<void> _load(int chapter, int block) async {
    final blocks = await _book!.chapter(index: chapter, translated: false);
    if (!mounted) return;
    _cache[chapter] = blocks;
    _ready = true;
    // Continuous: one list for the whole book, so a jump is just a scroll.
    if (_continuous && _scroll.isAttached) {
      setState(() {
        _chapter = chapter;
        _blocks = blocks;
      });
      _top = block.clamp(0, blocks.isEmpty ? 0 : blocks.length - 1);
      _scroll.jumpTo(index: _offsets[chapter] + _top);
      _prefetch();
      if (_to != null) _translate(chapter);
      return;
    }
    _back.clear();
    setState(() {
      _chapter = chapter;
      _blocks = blocks;
      _initialBlock = block.clamp(0, blocks.isEmpty ? 0 : blocks.length - 1);
      _top = _initialBlock; // until the new list reports what's on screen
      _scroll = ItemScrollController();
      _scrollBy = ScrollOffsetController();
      _positions = ItemPositionsListener.create()
        ..itemPositions.addListener(_onPositions)
        ..itemPositions.addListener(_scheduleSave)
        ..itemPositions.addListener(_syncPages);
      _mirror = ItemScrollController();
      _mirrorPositions = ItemPositionsListener.create();
    });
    _prefetch();
    if (_to != null) _translate(chapter); // after the original is set, so the translation replaces it
  }

  double get _line => _app.prefs.fontSize * _app.prefs.lineHeight;

  /// Pages: finds where each page's text has to end so no line is cut in half, covers the rest,
  /// and (two pages) starts the right page exactly where the left one ends.
  void _syncPages() {
    if (!_app.prefs.mode.paged || _syncQueued) return;
    _syncQueued = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _syncQueued = false;
      if (!mounted) return;
      final cutL = _pageCut(_leftPage);
      if (cutL == null) return;
      if (_cutL != cutL) setState(() => _cutL = cutL);
      if (!_twoUp || !_mirror.isAttached) return;
      final pos = _positions.itemPositions.value.toList()..sort((a, b) => a.index.compareTo(b.index));
      if (pos.isEmpty) return;
      final at = pos.where((p) => p.itemTrailingEdge * _viewport > cutL).firstOrNull ?? pos.last;
      _mirror.jumpTo(index: at.index, alignment: (at.itemLeadingEdge * _viewport - cutL) / _viewport);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        final cutR = mounted ? _pageCut(_rightPage) : null;
        if (cutR != null && cutR != _cutR) setState(() => _cutR = cutR);
      });
    });
  }

  /// The bottom of the text on a page: above the read-aloud pill, moved up to a line boundary.
  double? _pageCut(GlobalKey page) {
    final box = page.currentContext?.findRenderObject() as RenderBox?;
    if (box == null || !box.hasSize) return null;
    final bottom = box.size.height - _playerSpace;
    final cut = lineCut(box, bottom - 0.5, _textXs(box.size.width)); // just inside: the box edge itself hits nothing
    return cut > bottom * 0.3 ? cut : bottom; // a block too tall to split: let it run on
  }

  /// Where text sits across a page: just inside the column's left edge (past a quote's indent), and the middle.
  List<double> _textXs(double width) {
    final column = (width - 44).clamp(0.0, _app.prefs.width);
    final left = (width - column) / 2;
    return [left + 30, width / 2];
  }

  /// Pages, going back: a page that starts mid-line moves down to show that line whole.
  void _alignTop() => WidgetsBinding.instance.addPostFrameCallback((_) {
        final box = _leftPage.currentContext?.findRenderObject() as RenderBox?;
        if (!mounted || box == null || !box.hasSize || !_scroll.isAttached) return;
        final top = lineCut(box, 0.5, _textXs(box.size.width));
        if (top < -0.5 && top > -_line * 2) _scrollBy.animateScroll(offset: top, duration: const Duration(milliseconds: 1));
      });

  int get _topBlock => _top;

  /// Keeps `_top` (and, scrolling through chapters, `_chapter`) on what is on screen.
  void _onPositions() {
    final visible = _positions.itemPositions.value.where((p) => p.itemTrailingEdge > 0);
    if (visible.isEmpty || _offsets.length < 2) return;
    final first = visible.map((p) => p.index).reduce((a, b) => a < b ? a : b);
    if (_continuous) {
      final c = _chapterOf(first);
      final blocks = _cache[c];
      if (c != _chapter && blocks != null) {
        // After the frame: positions can arrive mid-layout.
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (!mounted || c == _chapter) return;
          setState(() {
            _chapter = c;
            _blocks = blocks;
          });
          _prefetch();
          if (_to != null) _translate(c);
        });
        return;
      }
    }
    _top = (first - _base).clamp(0, _blocks.isEmpty ? 0 : _blocks.length - 1);
  }

  /// The chapter a continuous-list index falls in.
  int _chapterOf(int index) {
    var lo = 0, hi = _titles.length - 1;
    while (lo < hi) {
      final mid = (lo + hi + 1) >> 1;
      if (_offsets[mid] <= index) {
        lo = mid;
      } else {
        hi = mid - 1;
      }
    }
    return lo;
  }

  /// Continuous: the chapters around this one are ready before they scroll into view; far ones are let go.
  void _prefetch() {
    if (!_continuous) return;
    _cache.removeWhere((c, _) => (c - _chapter).abs() > 2);
    for (final c in [_chapter - 1, _chapter + 1]) {
      if (c >= 0 && c < _titles.length) _fetch(c);
    }
  }

  Future<void> _fetch(int chapter) async {
    if (_cache.containsKey(chapter) || !_fetching.add(chapter)) return;
    final blocks = await _book!.chapter(index: chapter, translated: false);
    _fetching.remove(chapter);
    if (mounted) setState(() => _cache[chapter] = blocks);
  }

  double get _progress => _offsets.length < 2 ? 0 : ((_offsets[_chapter] + _topBlock) / (_offsets.last < 1 ? 1 : _offsets.last)).clamp(0.0, 1.0);

  void _scheduleSave() {
    _saveTimer?.cancel();
    _saveTimer = Timer(const Duration(milliseconds: 800), _saveProgress);
  }

  void _saveProgress() {
    if (_book == null) return;
    final pos = (_chapter, _topBlock);
    if (pos == _saved) return;
    _saved = pos;
    _activeAt = DateTime.now();
    setProgress(id: widget.entry.id, chapter: pos.$1, block: pos.$2, progress: _progress);
  }

  // ---------- chapters ----------

  Future<void> _jumpToChapter(int chapter, [int block = 0]) async {
    if (chapter < 0 || chapter >= _titles.length) return;
    _stop();
    await _load(chapter, block);
    _saveProgress();
  }

  /// Pages layout: one screen forward/back, crossing into the next/previous chapter at the ends.
  /// The page slides out sideways and the next one slides in; the text never visibly scrolls.
  Future<void> _pageTurn(int dir) async {
    if (_turning) return;
    _hideChrome();
    final pos = _positions.itemPositions.value;
    if (pos.isEmpty || _blocks.isEmpty) return _settle();
    // Each page ends on a whole line (see `_syncPages`), so the next one starts on the line after it.
    final full = _viewport - _playerSpace;
    final fwd = (_cutL ?? full) + (_twoUp ? (_cutR ?? full) : 0);
    final step = dir > 0 || _back.isEmpty ? fwd : _back.last;
    Future<void> Function()? move;
    if (dir > 0) {
      bool ends(Iterable<ItemPosition> pos) => pos.any((p) => p.index == _blocks.length - 1 && p.itemTrailingEdge * _viewport <= _viewport - _playerSpace);
      final atEnd = ends(pos) || (_twoUp && ends(_mirrorPositions.itemPositions.value));
      if (!atEnd) {
        move = () {
          _back.add(step);
          return _scrollBy.animateScroll(offset: step, duration: const Duration(milliseconds: 1));
        };
      } else if (_chapter + 1 < _titles.length) {
        move = () => _jumpToChapter(_chapter + 1);
      }
    } else {
      final atTop = pos.any((p) => p.index == 0 && p.itemLeadingEdge >= -0.001);
      if (!atTop) {
        move = () async {
          if (_back.isNotEmpty) _back.removeLast();
          await _scrollBy.animateScroll(offset: -step, duration: const Duration(milliseconds: 1));
          _alignTop();
        };
      } else if (_chapter > 0) {
        move = () => _jumpToChapter(_chapter - 1, 1 << 30); // clamped to the last block
      }
    }
    if (move == null) return _settle(); // first or last page of the book
    if (_app.prefs.reduceMotion) {
      _slide.value = 0;
      return move();
    }
    _turning = true;
    final shift = _width * _slideShare;
    await _slide.animateTo(-dir * shift, duration: const Duration(milliseconds: 120), curve: Curves.easeIn);
    await move();
    _slide.value = dir * shift;
    await _slide.animateTo(0, duration: const Duration(milliseconds: 200), curve: Curves.easeOutCubic);
    _turning = false;
  }

  /// Share of the width a page slides before it's gone (fully faded).
  static const _slideShare = 0.3;

  Future<void> _settle() => _slide.animateTo(0, duration: const Duration(milliseconds: 180), curve: Curves.easeOutCubic);

  // ---------- read-aloud ----------

  /// Reads aloud from `from` (UTF-16) of `block`; while the chapter is being translated, from
  /// the moment it's done (desktop `narrate_from`).
  /// With `only`, reads just that sentence (long-press "Read this").
  Future<void> _narrateFrom(int block, int from, {Span? only}) async {
    if (only == null && _to != null && (_trChapter != _chapter || !_trFinished)) {
      setState(() => _narrateAfter = (block, from)); // `_trTick` starts it
      return;
    }
    // Double-tap or "Read this" with read-aloud off: show the play button so it can be paused.
    if (_narrateAfter != null || !_tts) {
      setState(() {
        _narrateAfter = null;
        _tts = true;
      });
      _showChrome(); // so the new pill is seen
    }
    if (!voiceModelInstalled()) {
      final ok = await _app.installVoices();
      if (!ok) {
        _snack(_app.installError != null ? 'Voice download failed: ${errorText(_app.installError!)}' : 'Voices are still downloading');
        return;
      }
    }
    _restart?.cancel();
    _restart = null;
    var items = _book!.narration(chapter: _chapter, block: block, from: from, translated: _to != null);
    if (only != null) items = items.where((i) => i.block == block && i.span.start < only.end).toList();
    if (items.isEmpty || !mounted) return;
    final job = await speak(items: [for (final i in items) i.text], voice: _voice, speed: _app.prefs.speed);
    setState(() {
      _nar = _Narration(job, _chapter, items, only != null);
      _resume = (_chapter, items.first);
    });
    _publish();
    _reveal(items.first.block);
    _poll?.cancel();
    _poll = Timer.periodic(const Duration(milliseconds: 120), (_) => _tick());
  }

  void _tick() {
    final n = _nar;
    if (n == null || !mounted) return;
    final s = speakState();
    if (s.job != n.job) return; // update from a run already replaced
    if (s.error != null) {
      _stop();
      return _snack('Read-aloud error: ${s.error}');
    }
    if (s.finished) {
      // Chapter done: continue with the next one, like an audiobook.
      _poll?.cancel();
      setState(() => _nar = null);
      final next = n.chapter + 1;
      if (!n.only && _app.prefs.autoContinue && next < _titles.length) {
        _load(next, 0).then((_) => _narrateFrom(0, 0));
      } else {
        media.hide();
      }
      return;
    }
    final playing = s.playing;
    if (playing != null && (!n.speaking || playing != n.current)) {
      final started = !n.speaking;
      final prev = started || n.current == null ? null : n.items[n.current!].block;
      setState(() {
        n.speaking = true;
        n.current = playing;
        _resume = (n.chapter, n.items[playing]);
      });
      if (started) _publish();
      _reveal(n.items[playing].block, after: prev);
    }
  }

  /// Scrolls `block` to the top unless it already fits on screen. With `after` (the paragraph
  /// read before), only while that one is still on screen: if the reader scrolled away, stay put.
  void _reveal(int block, {int? after}) {
    if (after == block || !_scroll.isAttached) return;
    _back.clear();
    final base = _base;
    if (after != null) after += base;
    block += base;
    final bottom = 1 - _playerSpace / _viewport; // the player bar covers the rest
    // Both pages count in the two-page view.
    final pos = [..._positions.itemPositions.value, if (_twoUp) ..._mirrorPositions.itemPositions.value];
    if (after != null && !pos.any((p) => p.index == after && p.itemLeadingEdge < bottom && p.itemTrailingEdge > 0)) return;
    if (pos.any((p) => p.index == block && p.itemLeadingEdge >= 0 && p.itemTrailingEdge <= bottom)) return;
    if (_app.prefs.reduceMotion) {
      _scroll.jumpTo(index: block);
    } else {
      _scroll.scrollTo(index: block, duration: const Duration(milliseconds: 350), curve: Curves.easeOutCubic);
    }
  }

  void _togglePlay() {
    if (!_tts) return;
    if (_nar == null && _narrateAfter != null) return setState(() => _narrateAfter = null); // stop waiting
    final n = _nar;
    if (n != null) {
      setState(() => n.paused = !n.paused);
      setPaused(paused: n.paused);
      _publish();
      return;
    }
    // Resume where reading stopped if that spot is on screen; else from the top of the page.
    final top = _topBlock;
    final r = _resume;
    if (r != null && r.$1 == _chapter && r.$2.block >= top && r.$2.block < top + 20) {
      _narrateFrom(r.$2.block, r.$2.span.start);
    } else {
      _narrateFrom(top, 0);
    }
  }

  void _stop() {
    _poll?.cancel();
    _restart?.cancel();
    _restart = null;
    _narrateAfter = null;
    stopSpeaking();
    media.hide();
    if (mounted) setState(() => _nar = null);
  }

  void _step(int delta) {
    final n = _nar;
    if (n == null) return;
    final i = ((n.current ?? 0) + delta).clamp(0, n.items.length - 1);
    final item = n.items[i];
    _narrateFrom(item.block, item.span.start);
  }

  /// Voice or speed changed: cut the audio now, pick up from the same sentence shortly after.
  void _restartNarration() {
    if (_nar == null && _restart == null) return;
    _poll?.cancel();
    stopSpeaking();
    setState(() => _nar = null);
    _restart?.cancel();
    _restart = Timer(const Duration(milliseconds: 700), () async {
      _restart = null;
      final r = _resume;
      if (r == null) return;
      if (r.$1 != _chapter) await _load(r.$1, r.$2.block);
      await _narrateFrom(r.$2.block, r.$2.span.start);
    });
    setState(() {});
    _publish();
  }

  void _setVoice(int voice) {
    _app.updatePrefs((p) => p.voice = voice);
    if (_nar != null || _restart != null) {
      _restartNarration();
    } else {
      warmUp(voice: _voice);
    }
  }

  // ---------- translation ----------

  /// Shows the book translated into `to` (downloading that model first if needed), or the original.
  Future<void> _setTranslation(String? to) async {
    if (to == _to) return;
    _stop();
    if (to != null && !translationInstalled(lang: to)) {
      _snack('Downloading the translation into ${langName(to)}…');
      final error = await _app.installTranslation(to);
      if (error != null) return _snack('Translation download failed: ${errorText(error)}');
      if (!mounted) return;
    }
    _trPoll?.cancel();
    stopTranslating();
    final blocks = await _book!.chapter(index: _chapter, translated: false);
    if (!mounted) return;
    setState(() {
      _to = to;
      _blocks = blocks;
    });
    if (to != null) _translate(_chapter);
  }

  /// Translates `chapter` (shown once it's all done) and the next ones in the background.
  void _translate(int chapter) {
    setState(() {
      _trChapter = chapter;
      _trDone = _trTotal = 0;
      _trFinished = false;
    });
    _trJob = _book!.translateChapter(index: chapter, to: _to!);
    _book!.translateAhead(index: chapter, count: _app.prefs.translateAhead, to: _to!);
    _trPoll?.cancel();
    _trPoll = Timer.periodic(const Duration(milliseconds: 250), (_) => _trTick());
    _trTick(); // a cached chapter is finished already: show it without a flash of the dialog
  }

  Future<void> _trTick() async {
    final s = translateState();
    if (s.job != _trJob || !mounted || _trFinished) return;
    if (s.error != null) {
      _trPoll?.cancel();
      _snack('Translation error: ${s.error}');
      return _setTranslation(null);
    }
    if (!s.finished) {
      if ((s.done, s.total) != (_trDone, _trTotal)) {
        setState(() {
          _trDone = s.done;
          _trTotal = s.total;
        });
      }
      return;
    }
    _trPoll?.cancel();
    _trFinished = true; // before the await, so a second tick doesn't do this twice
    final blocks = await _book!.chapter(index: _chapter, translated: true);
    if (!mounted || s.job != _trJob) return;
    setState(() => _blocks = blocks);
    final after = _narrateAfter;
    _narrateAfter = null;
    if (after != null) _narrateFrom(after.$1, after.$2);
  }

  void _setTranslateAhead(int n) {
    _app.updatePrefs((p) => p.translateAhead = n);
    if (_to != null) _book!.translateAhead(index: _chapter, count: n, to: _to!);
  }

  /// Over the page while its chapter is translated: progress, and how many chapters to translate
  /// ahead so the next ones are ready when the reader gets there (desktop `translating_dialog`).
  Widget _translatingDialog(Palette t) => Positioned.fill(
        child: ColoredBox(
          color: t.pageBg.withValues(alpha: 0.7),
          child: Center(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Material(
                color: Color.lerp(t.pageBg, t.pageText, 0.08),
                elevation: 8,
                borderRadius: BorderRadius.circular(t.r(28)),
                child: Padding(
                  padding: const EdgeInsets.all(24),
                  child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                    Row(children: [
                      AppIcon(Ic.translate, size: 24, color: t.primary),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Text('Translating into ${langName(_to!)}', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.pageText)),
                      ),
                    ]),
                    const SizedBox(height: 10),
                    Text(
                      "${_titles[_trChapter.clamp(0, _titles.length - 1)]}. It opens as soon as the whole chapter is ready; translation runs on this phone.",
                      style: TextStyle(fontSize: 14, height: 1.4, color: t.pageMuted),
                    ),
                    const SizedBox(height: 16),
                    ClipRRect(
                      borderRadius: BorderRadius.circular(3),
                      child: LinearProgressIndicator(
                        value: _trTotal == 0 ? null : _trDone / _trTotal,
                        minHeight: 6,
                        color: t.primary,
                        backgroundColor: t.pageText.withValues(alpha: 0.1),
                      ),
                    ),
                    const SizedBox(height: 6),
                    Text(_trTotal == 0 ? 'Getting the translator ready…' : '${_trDone * 100 ~/ _trTotal}%', style: TextStyle(fontSize: 12, color: t.pageMuted)),
                    const Divider(height: 32),
                    Text('Translate ahead while you read', style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.pageText)),
                    const SizedBox(height: 10),
                    SegmentedButton<int>(
                      showSelectedIcon: false,
                      segments: [for (final (n, label) in Prefs.aheadChoices) ButtonSegment(value: n, label: Text(label))],
                      selected: {_app.prefs.translateAhead},
                      onSelectionChanged: (s) => _setTranslateAhead(s.first),
                    ),
                    const SizedBox(height: 8),
                    Text(
                      'The next chapters are translated in the background, so they open instantly when you get there.',
                      style: TextStyle(fontSize: 12, color: t.pageMuted),
                    ),
                    const SizedBox(height: 8),
                    Align(alignment: Alignment.centerRight, child: TextButton(onPressed: () => _setTranslation(null), child: const Text('Show the original'))),
                  ]),
                ),
              ),
            ),
          ),
        ),
      );

  void _openTranslate() => _openSheet((ctx) {
        final t = Palette.of(ctx);
        final installing = _app.translationInstalling;
        Widget option(String? to, String title, String desc, bool enabled) => ListTile(
              enabled: enabled,
              selected: _to == to,
              selectedTileColor: t.primary.withValues(alpha: 0.12),
              title: Text(title, style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
              subtitle: Text(desc, style: TextStyle(fontSize: 12, color: t.muted)),
              trailing: SizedBox(width: 24, child: _to == to ? AppIcon(Ic.check, size: 20, color: t.primary) : null),
              onTap: () {
                Navigator.pop(ctx);
                _setTranslation(to);
              },
            );
        return ListView(shrinkWrap: true, padding: const EdgeInsets.only(bottom: 24), children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
            child: Text('Translate', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text)),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
            child: Text(
              'Runs on this phone; translated chapters are kept. More languages in Settings › Languages.',
              style: TextStyle(fontSize: 12, color: t.muted),
            ),
          ),
          option(null, _lang == null ? 'Original' : 'Original · ${langName(_lang!)}', 'As the author wrote it.', true),
          for (final code in _app.prefs.languages.where((c) => c != _lang))
            if (_lang != null && !canTranslate(from: _lang!, to: code))
              option(code, langName(code), 'Not available from ${langName(_lang!)} yet.', false)
            else
              option(
                code,
                langName(code),
                installing?.$1 == code
                    ? 'Downloading… ${installing!.$2}%'
                    : translationInstalled(lang: code)
                        ? 'Offline, translated a few paragraphs at a time.'
                        : 'Downloads the translation first (~${translationModelMb()} MB, once).',
                installing == null || installing.$1 == code,
              ),
        ]);
      });

  void _setSpeed(double speed) {
    _app.updatePrefs((p) => p.speed = (speed * 20).round() / 20);
    _restartNarration();
  }

  void _previewVoice(int voice) => _nar != null ? _setVoice(voice) : previewVoice(voice, _app.prefs.speed);

  /// Mirrors narration into the media session (lock screen, notification, headset).
  void _publish() {
    final n = _nar;
    if (n == null && _restart == null) return;
    media.show(
      chapter: _titles[n?.chapter ?? _chapter],
      book: widget.entry.title,
      voice: voices()[_voice].name,
      playing: n == null || !n.paused,
      preparing: n == null || !n.speaking,
    );
  }

  void _snack(String text) {
    if (mounted) ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(text)));
  }

  @override
  void dispose() {
    _slide.dispose();
    _poll?.cancel();
    _restart?.cancel();
    _saveTimer?.cancel();
    _changed.dispose();
    _chromeTimer?.cancel();
    _trPoll?.cancel();
    _beatTimer?.cancel();
    _logReading();
    releaseVoice(); // stops, and frees the ~400 MB voice model until the next book opens
    releaseTranslator(); // and the ~300 MB translation model
    media.controls = null;
    media.hide();
    _saveProgress();
    _app.refreshBooks();
    super.dispose();
  }

  // ---------- UI ----------

  /// The highlighted sentence for this chapter, if any (also while a voice change is pending).
  (int, Span)? get _mark {
    final n = _nar;
    if (n != null && n.current != null && n.chapter == _chapter) {
      final it = n.items[n.current!];
      return (it.block, it.span);
    }
    final r = _resume;
    if (_restart != null && r != null && r.$1 == _chapter) return (r.$2.block, r.$2.span);
    return null;
  }

  /// Long-press on a sentence: select it and offer to read from it or just it.
  Future<void> _sentenceMenu(int block, Span s, Offset at) async {
    HapticFeedback.selectionClick();
    setState(() => _selected = (block, s));
    final screen = MediaQuery.sizeOf(context);
    final choice = await showMenu<bool>(
      context: context,
      position: RelativeRect.fromLTRB(at.dx, at.dy, screen.width - at.dx, screen.height - at.dy),
      items: [
        if (_tts) const PopupMenuItem(value: false, child: Text('Read aloud from here')),
        const PopupMenuItem(value: true, child: Text('Read this')),
      ],
    );
    if (!mounted) return;
    setState(() => _selected = null);
    if (choice == null) return;
    _stop();
    _narrateFrom(block, s.start, only: choice ? s : null);
  }

  Future<void> _openSheet(Widget Function(BuildContext) builder) =>
      showModalBottomSheet(context: context, isScrollControlled: true, showDragHandle: true, useSafeArea: true, builder: builder);

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final p = _app.prefs;
    final mark = _mark;
    final sel = _selected;

    // 46dp wide (48 tall): back and six actions fit a 360dp phone.
    Widget iconBtn(String icon, String tip, VoidCallback? onTap, {Color? color}) => IconButton(
          onPressed: onTap,
          tooltip: tip,
          style: IconButton.styleFrom(minimumSize: const Size(46, 48), tapTargetSize: MaterialTapTargetSize.shrinkWrap, padding: EdgeInsets.zero),
          icon: AppIcon(icon, color: onTap == null ? t.pageMuted.withValues(alpha: 0.5) : color ?? t.pageText),
        );

    final screen = MediaQuery.sizeOf(context);
    // Two pages need room for two readable columns; on a narrow screen it's one page.
    _twoUp = p.mode == ReadMode.twoPages && screen.width >= 600;
    // Layout changed while reading: the new list opens where the old one was.
    if (_builtMode != p.mode) {
      if (_builtMode != null) _initialBlock = _top;
      _builtMode = p.mode;
    }
    _syncPages();
    final continuous = _continuous;
    Widget block(int c, int i) {
      final blocks = c == _chapter ? _blocks : _cache[c];
      if (blocks == null || i >= blocks.length) {
        _fetch(c);
        return SizedBox(height: _line * 4);
      }
      final here = c == _chapter; // read-aloud and the sentence menu work in the current chapter
      return Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: p.width),
          child: _BlockText(
            block: blocks[i],
            prefs: p,
            mark: !here ? null : (sel != null && sel.$1 == i ? sel.$2 : (mark != null && mark.$1 == i ? mark.$2 : null)),
            markColor: (sel != null && sel.$1 == i ? t.primary : t.secondary).withValues(alpha: 0.32),
            text: t.pageText,
            muted: t.pageMuted,
            onDoubleTap: (offset) {
              if (!here) return;
              _stop();
              _narrateFrom(i, offset);
            },
            onLongPress: (s, at) => here ? _sentenceMenu(i, s, at) : null,
          ),
        ),
      );
    }

    Widget list({bool mirror = false}) => ScrollablePositionedList.builder(
                key: ValueKey((continuous ? -1 : _chapter, mirror, p.mode)),
                itemScrollController: mirror ? _mirror : _scroll,
                itemPositionsListener: mirror ? _mirrorPositions : _positions,
                scrollOffsetController: mirror ? null : _scrollBy,
                // Pages: no free scrolling; swipes and edge taps turn the page instead.
                physics: p.mode.paged ? const NeverScrollableScrollPhysics() : null,
                initialScrollIndex: _base + _initialBlock,
                // The right page needs room to show the chapter's end, or nothing.
                padding: EdgeInsets.fromLTRB(22, _barsHeight + 12, 22, mirror ? _viewport : 180),
                itemCount: continuous ? _offsets.last : _blocks.length,
                itemBuilder: (_, g) {
                  final c = continuous ? _chapterOf(g) : _chapter;
                  return block(c, g - (continuous ? _offsets[c] : 0));
                },
              );
    // Pages: the text below the page's last whole line is covered (it opens the next page).
    Widget page({bool mirror = false}) {
      final cut = !p.mode.paged ? null : (mirror ? _cutR : _cutL);
      return Stack(children: [
        KeyedSubtree(key: mirror ? _rightPage : _leftPage, child: list(mirror: mirror)),
        if (cut != null) Positioned(left: 0, right: 0, top: cut, bottom: 0, child: ColoredBox(color: t.pageBg)),
      ]);
    }

    final body = _error != null
        ? Center(child: Padding(padding: const EdgeInsets.all(24), child: Text(_error!, style: TextStyle(color: t.pageText))))
        : _book == null
            ? _OpeningSkeleton(title: widget.entry.title, width: p.width)
            : _ready && _blocks.isEmpty
                ? Center(child: Text('There is no text in this story.', style: TextStyle(color: t.pageMuted)))
                : !_twoUp
                ? page()
                : Row(children: [
                    Expanded(child: page()),
                    Container(width: 1, margin: const EdgeInsets.symmetric(vertical: 32), color: t.pageMuted.withValues(alpha: 0.25)),
                    Expanded(child: page(mirror: true)),
                  ]);

    // Fades (and slides, unless reduce motion is on) the bars away; while shown, any touch on them keeps them up.
    Widget chrome(Widget child, {required bool top}) => IgnorePointer(
          ignoring: !_chrome,
          child: Listener(
            onPointerDown: (_) => _showChrome(),
            child: AnimatedOpacity(
              opacity: _chrome ? 1 : 0,
              duration: const Duration(milliseconds: 220),
              curve: Curves.easeOut,
              child: AnimatedSlide(
                offset: _chrome || p.reduceMotion ? Offset.zero : Offset(0, top ? -0.4 : 0.4),
                duration: const Duration(milliseconds: 260),
                curve: Curves.easeOutCubic,
                child: child,
              ),
            ),
          ),
        );

    return Scaffold(
      backgroundColor: t.pageBg,
      body: Stack(children: [
        Positioned.fill(
          child: SafeArea(
            bottom: false,
            // A tap on the text (not the page-turn edges) shows or hides the bars; scrolling hides them.
            child: GestureDetector(
              onTap: () => _chrome ? _hideChrome() : _showChrome(),
              child: NotificationListener<UserScrollNotification>(
                onNotification: (n) {
                  if (n.direction != ScrollDirection.idle) _hideChrome();
                  return false;
                },
                child: LayoutBuilder(builder: (context, c) {
                  // Turned sideways (or resized): a page left cut at the top moves to its whole line.
                  if (p.mode.paged && (_viewport != c.maxHeight || _width != c.maxWidth)) _alignTop();
                  _viewport = c.maxHeight;
                  _width = c.maxWidth;
                  if (!p.mode.paged || _book == null) return body;
                  Widget edge(int dir) => Semantics(
                        button: true,
                        label: dir > 0 ? 'Next page' : 'Previous page',
                        child: GestureDetector(behavior: HitTestBehavior.opaque, onTap: () => _pageTurn(dir)),
                      );
                  return GestureDetector(
                    onHorizontalDragStart: (_) => _dragDx = 0,
                    onHorizontalDragUpdate: (d) {
                      _dragDx += d.delta.dx;
                      // The page follows the finger (at half speed, so it never runs away).
                      if (!_turning && !p.reduceMotion) _slide.value = _dragDx / 2;
                    },
                    onHorizontalDragEnd: (d) {
                      final v = d.primaryVelocity ?? 0;
                      // A flick, or a slow drag past 48dp; swipe left = next page.
                      if (v.abs() > 200 || _dragDx.abs() > 48) {
                        _pageTurn((v.abs() > 200 ? v : _dragDx) < 0 ? 1 : -1);
                      } else if (!_turning) {
                        _settle();
                      }
                    },
                    child: Stack(children: [
                      Positioned.fill(
                        child: AnimatedBuilder(
                          animation: _slide,
                          builder: (_, child) => Transform.translate(
                            offset: Offset(_slide.value, 0),
                            child: Opacity(opacity: (1 - _slide.value.abs() / (_width * _slideShare)).clamp(0.0, 1.0), child: child),
                          ),
                          child: body,
                        ),
                      ),
                      Positioned(left: 0, top: 0, bottom: 0, width: c.maxWidth * 0.2, child: edge(-1)),
                      Positioned(right: 0, top: 0, bottom: 0, width: c.maxWidth * 0.2, child: edge(1)),
                    ]),
                  );
                }),
              ),
            ),
          ),
        ),
        Positioned(
          left: 0,
          right: 0,
          top: 0,
          height: MediaQuery.paddingOf(context).top + _barsHeight, // an AppBar with a bottom needs a bounded height
          child: chrome(
            top: true,
            AppBar(
              backgroundColor: t.pageBg,
              surfaceTintColor: Colors.transparent,
              foregroundColor: t.pageText,
              leading: iconBtn(Ic.arrowLeft, 'Back', () => Navigator.pop(context)),
              bottom: PreferredSize(preferredSize: const Size.fromHeight(52), child: _titleStrip(t)),
              actions: [
                iconBtn(Ic.caretLeft, 'Previous chapter', _book == null || _chapter == 0 ? null : () => _jumpToChapter(_chapter - 1)),
                iconBtn(Ic.caretRight, 'Next chapter', _book == null || _chapter + 1 >= _titles.length ? null : () => _jumpToChapter(_chapter + 1)),
                iconBtn(Ic.list, 'Contents', _titles.isEmpty ? null : () => _openSheet((_) => ContentsSheet(titles: _titles, current: _chapter, onPick: (c) {
                      Navigator.pop(context);
                      _jumpToChapter(c);
                    }))),
                // Settings > Read aloud off keeps the reader to just reading.
                if (p.readAloud)
                  _tts
                      ? iconBtn(Ic.headphonesFill, 'Read aloud: voice, speed, turn off', _book == null ? null : _openPlayer, color: t.primary)
                      : iconBtn(Ic.headphones, 'Read aloud', _book == null ? null : _startReading),
                iconBtn(Ic.translate, _to == null ? 'Translate' : 'Translated into ${langName(_to!)}', _book == null ? null : _openTranslate),
                iconBtn(Ic.textAa, 'Text & layout', () => _openSheet((_) => const TypographySheet())),
              ],
            ),
          ),
        ),
        if (_book != null && _tts)
          Positioned(
            left: 0,
            right: 0,
            bottom: 16,
            child: SafeArea(top: false, child: Center(child: chrome(top: false, _controls(t)))),
          ),
        if (_book != null && _to != null && !_trFinished) _translatingDialog(t),
      ]),
    );
  }

  String get _url => widget.entry.sourceUrl ?? '';

  /// A 40 px icon button of the title strip (a done state keeps it filled but untappable).
  Widget _ao3Action(String icon, String tip, Color color, VoidCallback? onTap) => IconButton(
        tooltip: tip,
        onPressed: onTap,
        constraints: const BoxConstraints.tightFor(width: 40, height: 40),
        padding: EdgeInsets.zero,
        icon: AppIcon(icon, size: 20, color: color),
      );

  /// Under the top row: story title, chapter, where in the book, and a thin progress line.
  Widget _titleStrip(Palette t) {
    final title = widget.entry.title;
    final chapter = _titles.isEmpty ? '' : _titles[_chapter];
    return ValueListenableBuilder(
      valueListenable: _positions.itemPositions,
      builder: (_, _, _) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 8),
          child: Row(children: [
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
                Text(title, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontFamily: t.titleFont, fontSize: 16, fontWeight: FontWeight.bold, color: t.pageText)),
                // One-chapter books often repeat the story title as the chapter's.
                Text(chapter.isEmpty || chapter == title ? 'Chapter ${_chapter + 1}' : chapter,
                    maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.pageMuted)),
              ]),
            ),
            // AO3 works: kudos (one tap), bookmark and comment (each its own form). Here, as the
            // top bar has no room left on a phone.
            if (_book != null && (widget.entry.sourceUrl?.startsWith('https://archiveofourown.org/') ?? false)) ...[
              const SizedBox(width: 4),
              if (_kudosSending)
                // AO3 can take several seconds: show it is working, not stuck.
                SizedBox.square(dimension: 40, child: Center(child: SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.onDangerContainer))))
              else
              _ao3Action(
                kudosLeft.contains(_url) ? Ic.heartFill : Ic.heart,
                kudosLeft.contains(_url) ? 'Kudos left' : 'Leave kudos',
                kudosLeft.contains(_url) ? t.onDangerContainer : t.pageMuted,
                kudosLeft.contains(_url) || _kudosSending
                    ? null
                    : () async {
                        setState(() => _kudosSending = true);
                        await leaveKudos(context, _url);
                        if (mounted) setState(() => _kudosSending = false);
                      },
              ),
              _ao3Action(bookmarked.contains(_url) ? Ic.bookmarkFill : Ic.bookmark, 'Bookmark on AO3', bookmarked.contains(_url) ? t.primary : t.pageMuted,
                  () => _openSheet((_) => BookmarkSheet(url: _url)).then((_) => mounted ? setState(() {}) : null)),
              _ao3Action(Ic.comment, 'Comment on this chapter', t.pageMuted, () => _openSheet((_) => CommentSheet(url: _url, chapter: _chapter))),
            ],
          ]),
        ),
        LinearProgressIndicator(
          value: _book == null ? 0 : _progress,
          minHeight: 2,
          color: t.primary,
          backgroundColor: Color.lerp(t.pageBg, t.pageText, 0.1),
        ),
      ]),
    );
  }

  /// Headphones while read-aloud is off: turn it on for this visit and start from the top of the page.
  void _startReading() {
    setState(() => _tts = true);
    _showChrome();
    _togglePlay();
  }

  /// Read-aloud pill, only while read-aloud is on: voice, sentence back, play/pause, sentence on, stop, speed.
  Widget _controls(Palette t) {
    final n = _nar;
    final active = n != null || _restart != null || _narrateAfter != null;
    final preparing = (n != null && !n.speaking && !n.paused) || _restart != null || _narrateAfter != null;
    final speaking = n != null && n.speaking && !n.paused;
    final installing = _app.installing;
    final v = voices()[_voice];
    final (va, vb) = coverColors(v.name);
    final speed = _app.prefs.speed;
    Widget btn(String icon, String tip, VoidCallback? onTap) => IconButton(
          onPressed: onTap,
          tooltip: tip,
          style: IconButton.styleFrom(minimumSize: const Size(44, 44), tapTargetSize: MaterialTapTargetSize.shrinkWrap, padding: EdgeInsets.zero),
          icon: AppIcon(icon, size: 20, color: onTap == null ? t.pageMuted.withValues(alpha: 0.5) : t.pageText),
        );
    return Material(
      color: Color.lerp(t.pageBg, t.pageText, 0.1),
      elevation: 3,
      shadowColor: const Color(0x55000000),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(t.ctl)),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 4),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Semantics(
            button: true,
            label: 'Voice: ${v.name}',
            child: InkWell(
              customBorder: const CircleBorder(),
              onTap: () => _openSheet((_) => VoiceSheet(reading: _nar != null, onPick: _setVoice, onPreview: _previewVoice)),
              child: Padding(
                padding: const EdgeInsets.all(6),
                child: CircleAvatar(
                  radius: 16,
                  backgroundColor: va,
                  child: speaking ? AppIcon(Ic.waveform, size: 16, color: vb) : Text(v.name[0], style: TextStyle(fontSize: 13, fontWeight: FontWeight.bold, color: vb)),
                ),
              ),
            ),
          ),
          btn(Ic.skipBack, 'Previous sentence', n == null ? null : () => _step(-1)),
          Semantics(
            button: true,
            label: installing != null ? 'Downloading voices, $installing%' : speaking ? 'Pause' : 'Play',
            child: Material(
              color: t.primaryContainer,
              shape: const CircleBorder(),
              child: InkWell(
                customBorder: const CircleBorder(),
                onTap: installing != null ? null : _togglePlay,
                child: SizedBox.square(
                  dimension: 44,
                  child: Center(
                    child: installing != null || preparing
                        ? SizedBox.square(
                            dimension: 20,
                            child: CircularProgressIndicator(
                              strokeWidth: 2.5,
                              value: installing == null || installing == 0 ? null : installing / 100,
                              color: t.onPrimaryContainer,
                            ),
                          )
                        : AppIcon(speaking ? Ic.pause : Ic.play, size: 22, color: t.onPrimaryContainer),
                  ),
                ),
              ),
            ),
          ),
          btn(Ic.skipForward, 'Next sentence', n == null ? null : () => _step(1)),
          btn(Ic.stop, 'Stop', active ? _stop : null),
          TextButton(
            style: TextButton.styleFrom(minimumSize: const Size(48, 44), padding: const EdgeInsets.symmetric(horizontal: 10), shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(t.ctl))),
            onPressed: () => _openSheet((_) => SpeedSheet(onChanged: _setSpeed)),
            child: Text(
              '${speed.toStringAsFixed(2).replaceFirst(RegExp(r'0$'), '')}×',
              semanticsLabel: 'Speed ${speed.toStringAsFixed(2)}',
              style: TextStyle(color: t.pageText, fontWeight: FontWeight.bold),
            ),
          ),
        ]),
      ),
    );
  }

  /// Read-aloud sheet (headphones while on): sentence controls, voice, speed, and turning it off.
  void _openPlayer() => _openSheet((ctx) => ListenableBuilder(
        listenable: _changed,
        builder: (ctx, _) {
          final t = Palette.of(ctx);
          final n = _nar;
          final active = n != null || _restart != null || _narrateAfter != null;
          final speaking = n != null && n.speaking && !n.paused;
          final v = voices()[_voice];
          final (va, vb) = coverColors(v.name);
          final speed = AppScope.of(ctx).prefs.speed;
          final installing = _app.installing;
          Widget control(String icon, String tip, VoidCallback? onTap) =>
              IconButton(onPressed: onTap, tooltip: tip, iconSize: 28, icon: AppIcon(icon, size: 28, color: onTap == null ? t.muted.withValues(alpha: 0.5) : t.text));
          return SafeArea(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(24, 0, 24, 16),
              child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                Row(children: [
                  Expanded(child: Text('Read aloud', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text))),
                  TextButton(
                    onPressed: () {
                      Navigator.pop(ctx);
                      _stop();
                      setState(() => _tts = false);
                    },
                    child: const Text('Turn off'),
                  ),
                ]),
                if (installing != null)
                  Padding(padding: const EdgeInsets.only(top: 4), child: Text('Downloading voices… $installing%', style: TextStyle(fontSize: 13, color: t.muted))),
                const SizedBox(height: 12),
                Row(mainAxisAlignment: MainAxisAlignment.center, children: [
                  control(Ic.skipBack, 'Previous sentence', n == null ? null : () => _step(-1)),
                  const SizedBox(width: 16),
                  Semantics(
                    button: true,
                    label: speaking ? 'Pause' : 'Play',
                    child: Material(
                      color: t.primaryContainer,
                      borderRadius: BorderRadius.circular(t.r(20)),
                      child: InkWell(
                        borderRadius: BorderRadius.circular(t.r(20)),
                        onTap: installing != null ? null : _togglePlay,
                        child: SizedBox.square(dimension: 64, child: Center(child: AppIcon(speaking ? Ic.pause : Ic.play, size: 28, color: t.onPrimaryContainer))),
                      ),
                    ),
                  ),
                  const SizedBox(width: 16),
                  control(Ic.skipForward, 'Next sentence', n == null ? null : () => _step(1)),
                  const SizedBox(width: 8),
                  control(Ic.stop, 'Stop', active ? _stop : null),
                ]),
                const SizedBox(height: 12),
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  onTap: () {
                    Navigator.pop(ctx);
                    _openSheet((_) => VoiceSheet(reading: _nar != null, onPick: _setVoice, onPreview: _previewVoice));
                  },
                  leading: CircleAvatar(radius: 18, backgroundColor: va, child: Text(v.name[0], style: TextStyle(fontWeight: FontWeight.bold, color: vb))),
                  title: Text('Voice', style: TextStyle(fontWeight: FontWeight.w500, color: t.text)),
                  subtitle: Text('${v.name} · ${v.description}', style: TextStyle(fontSize: 13, color: t.muted)),
                  trailing: AppIcon(Ic.caretRight, size: 18, color: t.muted),
                ),
                Row(children: [
                  Expanded(child: Text('Speed', style: TextStyle(fontWeight: FontWeight.w500, color: t.text))),
                  Text('${speed.toStringAsFixed(2)}×', style: TextStyle(fontWeight: FontWeight.bold, color: t.primary)),
                ]),
                Slider(value: speed, min: 0.5, max: 2.0, divisions: 30, onChanged: _setSpeed),
              ]),
            ),
          );
        },
      ));
}

/// Shown while the book is parsed (desktop's reader skeleton): "Opening <title>" over placeholder lines.
class _OpeningSkeleton extends StatelessWidget {
  const _OpeningSkeleton({required this.title, required this.width});
  final String title;
  final double width;

  static const _lines = [0.42, 1.0, 0.97, 0.88, 1.0, 0.62, 0.0, 1.0, 0.94, 0.99, 0.71, 0.0, 0.96, 1.0, 0.83];

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final bar = Color.lerp(t.pageBg, t.pageText, 0.08)!;
    return Semantics(
      label: 'Opening $title',
      child: Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: width),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(22, 16, 22, 0),
            child: LayoutBuilder(
              builder: (_, c) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Row(children: [
                  SizedBox.square(dimension: 16, child: CircularProgressIndicator(strokeWidth: 2, color: t.primary)),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Text('Opening $title',
                        maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600, color: t.pageText)),
                  ),
                ]),
                const SizedBox(height: 24),
                for (final (i, w) in _lines.indexed)
                  Container(
                    width: c.maxWidth * w,
                    height: i == 0 ? 30 : 16,
                    margin: const EdgeInsets.only(bottom: 14),
                    decoration: BoxDecoration(color: w == 0 ? null : bar, borderRadius: BorderRadius.circular(t.r(6))),
                  ),
              ]),
            ),
          ),
        ),
      ),
    );
  }
}

/// One block of text: bold/italic runs plus the spoken-sentence highlight. Double-tap reads from the tapped sentence.
class _BlockText extends StatefulWidget {
  const _BlockText({required this.block, required this.prefs, required this.mark, required this.markColor, required this.text, required this.muted, required this.onDoubleTap, required this.onLongPress});
  final BlockView block;
  final Prefs prefs;
  final Span? mark;
  final Color markColor, text, muted;
  final void Function(int utf16Offset) onDoubleTap;
  final void Function(Span sentence, Offset global) onLongPress;

  @override
  State<_BlockText> createState() => _BlockTextState();
}

class _BlockTextState extends State<_BlockText> {
  final _key = GlobalKey(); // to map a tap position to a text offset
  Offset? _down;

  /// The sentence under `pos` (or the last one before it).
  Span? _sentenceAt(Offset? pos) {
    final para = _key.currentContext?.findRenderObject() as RenderParagraph?;
    if (para == null || pos == null) return null;
    final at = para.getPositionForOffset(pos).offset;
    final ss = widget.block.sentences;
    return ss.lastWhere((s) => s.start <= at, orElse: () => ss.isEmpty ? const Span(start: 0, end: 0) : ss.first);
  }

  @override
  Widget build(BuildContext context) {
    final (prefs, mark, markColor, text, muted) = (widget.prefs, widget.mark, widget.markColor, widget.text, widget.muted);
    final size = prefs.fontSize;
    final b = widget.block;
    if (b.kind == BlockKind.rule) {
      return Padding(padding: EdgeInsets.symmetric(vertical: size), child: Center(child: SizedBox(width: 64, child: Divider(color: muted))));
    }
    final heading = b.kind == BlockKind.heading;
    final quote = b.kind == BlockKind.quote;
    final style = TextStyle(
      fontFamily: prefs.fontFamily,
      fontSize: heading ? size * 1.45 : size,
      height: heading ? 1.25 : prefs.lineHeight,
      fontWeight: heading ? FontWeight.bold : FontWeight.normal,
      fontStyle: quote ? FontStyle.italic : FontStyle.normal,
      color: quote ? muted : text,
    );
    return Padding(
      padding: EdgeInsets.only(top: heading ? size * 1.2 : 0, bottom: heading ? size * 1.2 : size * 0.9, left: quote ? 24 : 0),
      child: GestureDetector(
        onDoubleTapDown: (d) => _down = d.localPosition,
        onDoubleTap: () {
          final s = _sentenceAt(_down);
          if (s != null) widget.onDoubleTap(s.start);
        },
        onLongPressStart: (d) {
          final s = _sentenceAt(d.localPosition);
          if (s != null && s.end > s.start) widget.onLongPress(s, d.globalPosition);
        },
        child: Text.rich(TextSpan(style: style, children: runs(b, mark, markColor)), key: _key),
      ),
    );
  }
}

/// Splits a block into spans at every style and highlight boundary (port of desktop `runs`).
List<TextSpan> runs(BlockView b, Span? mark, Color markColor) {
  final len = b.text.length;
  final cuts = <int>{0, len};
  for (final s in b.styles) {
    cuts..add(s.span.start.clamp(0, len))..add(s.span.end.clamp(0, len));
  }
  if (mark != null) cuts..add(mark.start.clamp(0, len))..add(mark.end.clamp(0, len));
  final points = cuts.toList()..sort();
  final out = <TextSpan>[];
  for (var i = 0; i + 1 < points.length; i++) {
    final a = points[i], z = points[i + 1];
    if (a == z) continue;
    bool covers(Span s) => s.start <= a && z <= s.end;
    final bold = b.styles.any((s) => s.bold && covers(s.span));
    final italic = b.styles.any((s) => s.italic && covers(s.span));
    final marked = mark != null && covers(mark);
    out.add(TextSpan(
      text: b.text.substring(a, z),
      style: TextStyle(
        fontWeight: bold ? FontWeight.bold : null,
        fontStyle: italic ? FontStyle.italic : null,
        backgroundColor: marked ? markColor : null,
      ),
    ));
  }
  return out;
}

/// Moves `y` (a pixel row of `page`) up to the top of the text line it would cut through, so
/// nothing above it shows half a line. `xs` are columns where text sits. A paragraph whose lines
/// can't be told apart moves `y` to its top.
double lineCut(RenderBox page, double y, List<double> xs) {
  for (final x in xs) {
    final hit = BoxHitTestResult();
    if (!page.hitTest(hit, position: Offset(x, y))) continue;
    for (final e in hit.path) {
      final para = e.target;
      if (para is! RenderParagraph) continue;
      final top = para.localToGlobal(Offset.zero, ancestor: page).dy;
      // The line that crosses `y`: the text's own line boxes (BoxHeightStyle.max makes them tile).
      final boxes = para.getBoxesForSelection(TextSelection(baseOffset: 0, extentOffset: para.text.toPlainText().length), boxHeightStyle: ui.BoxHeightStyle.max);
      for (final b in boxes) {
        if (y - top >= b.top - 0.5 && y - top < b.bottom) return top + b.top;
      }
      return y;
    }
  }
  return y;
}
