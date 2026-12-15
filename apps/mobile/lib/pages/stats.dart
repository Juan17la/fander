// "Your reading" and Rewind. Port of crates/desktop/src/pages/stats.rs: the cards are worded in
// core (stats::slides); this page lays them out, Rewind shows them one at a time, full screen.

import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

class StatsPage extends StatefulWidget {
  const StatsPage({super.key});

  @override
  State<StatsPage> createState() => _StatsPageState();
}

class _StatsPageState extends State<StatsPage> {
  int? _year;
  List<int> _years = [];
  List<Slide>? _cards;
  int? _rewind; // last year, in January only
  String? _error;

  @override
  void initState() {
    super.initState();
    _load(null);
  }

  Future<void> _load(int? year) async {
    final now = DateTime.now().year;
    try {
      final years = [...await readingYears()]; // the bridge's Int32List is fixed-length
      if (!years.contains(now)) years.insert(0, now);
      final y = year ?? now;
      final cards = await readingSlides(year: y, rewind: false);
      final rewind = await rewindYear();
      if (!mounted) return;
      setState(() {
        _rewind = rewind;
        _year = y;
        _years = years;
        _cards = cards;
      });
    } catch (e) {
      if (mounted) setState(() => _error = errorText(e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final cards = _cards;
    return Scaffold(
      appBar: AppBar(),
      body: ListView(padding: const EdgeInsets.fromLTRB(20, 0, 20, 32), children: [
        const LargeTitle('Your reading'),
        const SizedBox(height: 4),
        Text('Your time in the reader here and on synced devices. Each January, Rewind sums up the year.',
            style: TextStyle(fontSize: 15, color: t.muted)),
        const SizedBox(height: 16),
        Wrap(spacing: 6, runSpacing: 6, children: [
          for (final y in _years.take(5)) ChoiceChip(label: Text('$y'), selected: y == _year, onSelected: (_) => _load(y)),
        ]),
        // Debug builds always offer it, so Rewind can be checked outside January.
        if ((_rewind ?? (kDebugMode ? _year : null)) case final rewind?) ...[
          const SizedBox(height: 12),
          SizedBox(
            height: 48,
            child: FilledButton.icon(
              onPressed: () => showRewind(context, rewind),
              icon: AppIcon(Ic.sparkle, size: 20, color: t.onPrimary),
              label: Text('Play $rewind Rewind'),
            ),
          ),
        ],
        if (_error case final e?)
          Padding(padding: const EdgeInsets.only(top: 16), child: Text(e, style: TextStyle(color: t.onDangerContainer)))
        else if (cards == null) const Padding(padding: EdgeInsets.all(32), child: Center(child: CircularProgressIndicator())),
        for (final c in cards ?? <Slide>[])
          Container(
            margin: const EdgeInsets.only(top: 12),
            padding: const EdgeInsets.all(20),
            decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              _SlideHead(c, sc: (big: 28, text: 14), color: t.text),
              if (c.list.isNotEmpty || c.bars.isNotEmpty) ...[const SizedBox(height: 16), _SlideDetail(c, sc: (big: 28, text: 14), color: t.text)],
            ]),
          ),
      ]),
    );
  }
}

/// Shows last year's Rewind if it is due (once, in January). Called when the app opens.
Future<void> showRewindIfDue(BuildContext context) async {
  final year = await rewindDue();
  if (year == null || !context.mounted) return;
  await markRewindSeen(year: year); // only the automatic showing counts: playing it by hand in December must not skip January's
  if (context.mounted) await showRewind(context, year);
}

Future<void> showRewind(BuildContext context, int year) async {
  final slides = await readingSlides(year: year, rewind: true);
  if (!context.mounted) return;
  await Navigator.of(context).push(PageRouteBuilder(
    opaque: true,
    pageBuilder: (_, _, _) => _Rewind(year: year, slides: slides),
    transitionsBuilder: (_, a, _, child) => FadeTransition(opacity: a, child: child),
  ));
}

class _Rewind extends StatefulWidget {
  const _Rewind({required this.year, required this.slides});
  final int year;
  final List<Slide> slides;

  @override
  State<_Rewind> createState() => _RewindState();
}

class _RewindState extends State<_Rewind> {
  int _at = 0;

  void _step(int by) {
    final at = _at + by;
    if (at >= widget.slides.length) return Navigator.pop(context);
    setState(() => _at = at.clamp(0, widget.slides.length - 1));
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    // Each card gets its own colour, like turning pages.
    final (bg, fg) = [
      (t.primaryContainer, t.onPrimaryContainer),
      (t.tertiaryContainer, t.onTertiaryContainer),
      (t.secondaryContainer, t.onSecondaryContainer),
    ][_at % 3];
    final n = widget.slides.length;
    final slide = widget.slides[_at];
    final last = _at + 1 == n;
    final intro = slide.list.isEmpty && slide.bars.isEmpty;
    // Sizes follow the screen, so a phone and a tablet both get a full card.
    final size = MediaQuery.sizeOf(context);
    final big = (size.height * 0.07).clamp(40.0, 84.0);
    // Text follows the width too, so a phone's ranked names aren't cut short.
    final sc = (big: big, text: math.min((big * 0.3).clamp(15.0, 21.0), size.width / 24));
    final wide = !intro && size.width >= 720;
    Widget head = _SlideHead(slide, sc: sc, color: fg, center: intro);
    Widget detail = Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(color: fg.withValues(alpha: 0.08), borderRadius: BorderRadius.circular(28)),
      child: _SlideDetail(slide, sc: sc, color: fg),
    );
    final body = intro
        ? head
        : wide
            ? Row(crossAxisAlignment: CrossAxisAlignment.center, children: [Expanded(child: head), const SizedBox(width: 48), Expanded(child: detail)])
            : Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [head, const SizedBox(height: 28), detail]);
    Widget step(String icon, String tip, int by) => IconButton.filledTonal(
          tooltip: tip,
          style: IconButton.styleFrom(backgroundColor: fg.withValues(alpha: 0.1), fixedSize: const Size(52, 52)),
          onPressed: () => _step(by),
          icon: AppIcon(icon, size: 22, color: fg),
        );
    return Scaffold(
      backgroundColor: bg,
      body: GestureDetector(
        behavior: HitTestBehavior.opaque,
        // Left third goes back, the rest forward (like stories).
        onTapUp: (d) => _step(d.localPosition.dx < size.width / 3 ? -1 : 1),
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 300),
          decoration: BoxDecoration(
            gradient: LinearGradient(begin: Alignment.topLeft, end: Alignment.bottomRight, colors: [bg, Color.lerp(bg, fg, 0.16)!]),
          ),
          child: SafeArea(
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
                child: Row(children: [
                  for (var i = 0; i < n; i++)
                    Expanded(
                      child: Container(
                        height: 3,
                        margin: const EdgeInsets.symmetric(horizontal: 2),
                        decoration: BoxDecoration(color: i <= _at ? fg : fg.withValues(alpha: 0.22), borderRadius: BorderRadius.circular(2)),
                      ),
                    ),
                ]),
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 4, 4, 0),
                child: Row(children: [
                  AppIcon(Ic.mark, size: 22, color: fg),
                  const SizedBox(width: 8),
                  Expanded(child: Text('Rewind ${widget.year}', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: fg))),
                  IconButton(tooltip: 'Close', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.x, size: 22, color: fg)),
                ]),
              ),
              Expanded(
                child: Center(
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 16),
                    child: ConstrainedBox(
                      constraints: BoxConstraints(maxWidth: wide ? 1100 : 640),
                      child: AnimatedSwitcher(
                        duration: const Duration(milliseconds: 320),
                        transitionBuilder: (child, a) => FadeTransition(
                          opacity: a,
                          child: SlideTransition(position: Tween(begin: const Offset(0, 0.04), end: Offset.zero).animate(a), child: child),
                        ),
                        child: KeyedSubtree(key: ValueKey(_at), child: body),
                      ),
                    ),
                  ),
                ),
              ),
              Padding(
                padding: const EdgeInsets.only(bottom: 20, top: 8),
                child: Row(mainAxisAlignment: MainAxisAlignment.center, children: [
                  Visibility.maintain(visible: _at > 0, child: step(Ic.caretLeft, 'Previous', -1)),
                  SizedBox(
                    width: 84,
                    child: Text('${_at + 1} of $n', textAlign: TextAlign.center, style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600, color: fg.withValues(alpha: 0.75))),
                  ),
                  step(last ? Ic.check : Ic.caretRight, last ? 'Done' : 'Next', 1),
                ]),
              ),
            ]),
          ),
        ),
      ),
    );
  }
}

typedef _Scale = ({double big, double text});

/// The headline shrinks with its length, so a long ship or tag list fits instead of being cut off.
double _headline(String text, double big) => math.max(math.min(big, 20.0), big *
    switch (text.length) {
      <= 16 => 1.0,
      <= 28 => 0.78,
      <= 48 => 0.62,
      <= 64 => 0.5,
      _ => 0.42,
    });

/// Kicker, headline and caption; `center` for Rewind's opening and closing cards.
class _SlideHead extends StatelessWidget {
  const _SlideHead(this.s, {required this.sc, required this.color, this.center = false});
  final Slide s;
  final _Scale sc;
  final Color color;
  final bool center;

  @override
  Widget build(BuildContext context) {
    final muted = color.withValues(alpha: 0.72);
    final align = center ? TextAlign.center : TextAlign.start;
    return SizedBox(
      width: double.infinity,
      child: Column(crossAxisAlignment: center ? CrossAxisAlignment.center : CrossAxisAlignment.start, children: [
        Text(s.kicker, textAlign: align, style: TextStyle(fontSize: sc.text, fontWeight: FontWeight.w600, color: muted)),
        const SizedBox(height: 8),
        Text(s.big, textAlign: align, maxLines: 4, overflow: TextOverflow.ellipsis,
            style: TextStyle(fontFamily: 'PT Serif', fontSize: _headline(s.big, sc.big), height: 1.08, fontWeight: FontWeight.bold, color: color)),
        if (s.caption.isNotEmpty) ...[
          const SizedBox(height: 10),
          Text(s.caption, textAlign: align, style: TextStyle(fontSize: sc.text, height: 1.45, color: muted)),
        ],
      ]),
    );
  }
}

/// The ranked list and the bar chart.
class _SlideDetail extends StatelessWidget {
  const _SlideDetail(this.s, {required this.sc, required this.color});
  final Slide s;
  final _Scale sc;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final muted = color.withValues(alpha: 0.72);
    final barH = sc.big * 1.6;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      for (final (i, r) in s.list.indexed)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 5),
          child: Row(children: [
            Container(
              width: sc.text * 1.7,
              height: sc.text * 1.7,
              alignment: Alignment.center,
              decoration: BoxDecoration(shape: BoxShape.circle, color: color.withValues(alpha: i == 0 ? 0.2 : 0.08)),
              child: Text('${i + 1}', style: TextStyle(fontSize: sc.text * 0.8, fontWeight: FontWeight.bold, color: color)),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(r.name, maxLines: 1, overflow: TextOverflow.ellipsis,
                  style: TextStyle(fontSize: sc.text, fontWeight: i == 0 ? FontWeight.w600 : FontWeight.w400, color: color)),
            ),
            const SizedBox(width: 8),
            Text(r.value, style: TextStyle(fontSize: sc.text, color: muted, fontFeatures: const [FontFeature.tabularFigures()])),
          ]),
        ),
      if (s.bars.isNotEmpty) ...[
        if (s.list.isNotEmpty) const SizedBox(height: 16),
        SizedBox(
          height: barH + 24,
          child: Row(crossAxisAlignment: CrossAxisAlignment.end, children: [
            for (final b in s.bars)
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 2),
                  child: Column(mainAxisAlignment: MainAxisAlignment.end, children: [
                    Container(
                      height: (barH * b.value).clamp(3, barH),
                      decoration: BoxDecoration(color: b.value >= 1 ? color : color.withValues(alpha: 0.45), borderRadius: BorderRadius.circular(3)),
                    ),
                    const SizedBox(height: 4),
                    Text(b.label.substring(0, 1), style: TextStyle(fontSize: 11, color: muted)),
                  ]),
                ),
              ),
          ]),
        ),
      ],
    ]);
  }
}
