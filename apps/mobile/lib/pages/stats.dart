// "Your reading" and Rewind. Port of crates/desktop/src/pages/stats.rs: the cards are worded in
// core (stats::slides); this page lays them out, Rewind shows them one at a time, full screen.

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
      if (!mounted) return;
      setState(() {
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
    final hasReading = cards != null && cards.isNotEmpty && cards.first.kicker != 'Nothing yet';
    return Scaffold(
      appBar: AppBar(),
      body: ListView(padding: const EdgeInsets.fromLTRB(20, 0, 20, 32), children: [
        const LargeTitle('Your reading'),
        const SizedBox(height: 4),
        Text('Time spent in the reader on this phone and on the devices you sync with. Every January, Rewind sums up your year.',
            style: TextStyle(fontSize: 15, color: t.muted)),
        const SizedBox(height: 16),
        Wrap(spacing: 6, runSpacing: 6, children: [
          for (final y in _years.take(5)) ChoiceChip(label: Text('$y'), selected: y == _year, onSelected: (_) => _load(y)),
        ]),
        if (hasReading) ...[
          const SizedBox(height: 12),
          SizedBox(
            height: 48,
            child: FilledButton.icon(
              onPressed: () => showRewind(context, _year!),
              icon: AppIcon(Ic.sparkle, size: 20, color: t.onPrimary),
              label: Text('Play $_year Rewind'),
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
            child: _SlideBody(c, big: 28, color: t.text),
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
    return Scaffold(
      backgroundColor: bg,
      body: GestureDetector(
        behavior: HitTestBehavior.opaque,
        // Left third goes back, the rest forward (like stories).
        onTapUp: (d) => _step(d.localPosition.dx < MediaQuery.sizeOf(context).width / 3 ? -1 : 1),
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 300),
          color: bg,
          child: SafeArea(
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
                child: Row(children: [
                  for (var i = 0; i < n; i++)
                    Expanded(
                      child: Container(
                        height: 4,
                        margin: const EdgeInsets.symmetric(horizontal: 2),
                        decoration: BoxDecoration(color: i <= _at ? fg : fg.withValues(alpha: 0.25), borderRadius: BorderRadius.circular(2)),
                      ),
                    ),
                ]),
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 4, 4, 0),
                child: Row(children: [
                  Expanded(child: Text('Fander Rewind ${widget.year}', style: TextStyle(fontWeight: FontWeight.w600, color: fg))),
                  IconButton(tooltip: 'Close', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.x, size: 22, color: fg)),
                ]),
              ),
              Expanded(
                child: Center(
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.symmetric(horizontal: 28),
                    child: AnimatedSwitcher(
                      duration: const Duration(milliseconds: 320),
                      transitionBuilder: (child, a) => FadeTransition(
                        opacity: a,
                        child: SlideTransition(position: Tween(begin: const Offset(0, 0.04), end: Offset.zero).animate(a), child: child),
                      ),
                      child: KeyedSubtree(key: ValueKey(_at), child: _SlideBody(widget.slides[_at], big: 44, color: fg)),
                    ),
                  ),
                ),
              ),
              Padding(
                padding: const EdgeInsets.only(bottom: 16),
                child: Text(_at + 1 == n ? 'Tap to close' : 'Tap for the next one',
                    textAlign: TextAlign.center, style: TextStyle(fontSize: 13, color: fg.withValues(alpha: 0.7))),
              ),
            ]),
          ),
        ),
      ),
    );
  }
}

/// Kicker, big line, caption, ranked list and bars, sized from `big` (Rewind is larger).
class _SlideBody extends StatelessWidget {
  const _SlideBody(this.s, {required this.big, required this.color});
  final Slide s;
  final double big;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final muted = color.withValues(alpha: 0.72);
    final barH = big * 1.8;
    // Long headlines (ships, crossover fandoms) get smaller instead of cut off.
    final size = s.big.length > 22 ? big * 0.72 : big;
    return SizedBox(width: double.infinity, child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(s.kicker, style: TextStyle(fontSize: big * 0.4, fontWeight: FontWeight.w600, color: muted)),
      const SizedBox(height: 6),
      Text(s.big, maxLines: 4, overflow: TextOverflow.ellipsis,
          style: TextStyle(fontFamily: 'PT Serif', fontSize: size, height: 1.1, fontWeight: FontWeight.bold, color: color)),
      if (s.caption.isNotEmpty) ...[
        const SizedBox(height: 8),
        Text(s.caption, style: TextStyle(fontSize: big * 0.36, height: 1.45, color: muted)),
      ],
      if (s.list.isNotEmpty) ...[
        const SizedBox(height: 12),
        for (final (i, r) in s.list.indexed)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: Row(children: [
              SizedBox(width: big * 0.7, child: Text('${i + 1}', style: TextStyle(fontSize: big * 0.34, fontWeight: FontWeight.bold, color: muted))),
              Expanded(child: Text(r.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: big * 0.34, color: color))),
              const SizedBox(width: 8),
              Text(r.value, style: TextStyle(fontSize: big * 0.34, color: muted)),
            ]),
          ),
      ],
      if (s.bars.isNotEmpty) ...[
        const SizedBox(height: 16),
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
    ]));
  }
}
