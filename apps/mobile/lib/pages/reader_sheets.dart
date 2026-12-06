// Reader bottom sheets (the desktop's side sheets and speed popover): contents, text & layout, voice, speed.

import 'package:material_ui/material_ui.dart';
import 'package:scrollable_positioned_list/scrollable_positioned_list.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

class _SheetTitle extends StatelessWidget {
  const _SheetTitle(this.text, {this.inset = true});
  final String text;

  /// False when the sheet body already has the 24 px side padding.
  final bool inset;

  @override
  Widget build(BuildContext context) => Container(
        alignment: Alignment.centerLeft,
        padding: EdgeInsets.fromLTRB(inset ? 24 : 0, 0, inset ? 24 : 0, 12),
        child: Text(text, style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: Palette.of(context).text)),
      );
}

class _GroupLabel extends StatelessWidget {
  const _GroupLabel(this.text);
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(top: 20, bottom: 10),
        child: Text(text.toUpperCase(), style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, letterSpacing: 0.6, color: Palette.of(context).muted)),
      );
}

/// Tall sheets scroll inside the bottom sheet.
Widget _tall(Widget Function(ScrollController) child) => DraggableScrollableSheet(
      expand: false,
      initialChildSize: 0.7,
      maxChildSize: 0.95,
      builder: (_, controller) => child(controller),
    );

class ContentsSheet extends StatelessWidget {
  const ContentsSheet({super.key, required this.titles, required this.current, required this.onPick});
  final List<String> titles;
  final int current;
  final ValueChanged<int> onPick;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return DraggableScrollableSheet(
      expand: false,
      initialChildSize: 0.7,
      maxChildSize: 0.95,
      builder: (_, _) => Column(children: [
        const _SheetTitle('Contents'),
        Expanded(
          // Positioned list so long books open the sheet at the current chapter.
          child: ScrollablePositionedList.builder(
            initialScrollIndex: current,
            initialAlignment: 0.3,
            itemCount: titles.length,
            itemBuilder: (_, i) {
              final sel = i == current;
              return ListTile(
                selected: sel,
                selectedTileColor: t.primary.withValues(alpha: 0.12),
                leading: SizedBox(width: 28, child: Text('${i + 1}', style: TextStyle(fontSize: 12, color: sel ? t.primary : t.muted))),
                minLeadingWidth: 28,
                title: Text(titles[i], maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14, fontWeight: sel ? FontWeight.w600 : FontWeight.normal, color: t.text)),
                onTap: () => onPick(i),
              );
            },
          ),
        ),
      ]),
    );
  }
}

class TypographySheet extends StatelessWidget {
  const TypographySheet({super.key});

  @override
  Widget build(BuildContext context) => _tall((controller) => ListView(
        controller: controller,
        padding: const EdgeInsets.fromLTRB(24, 0, 24, 32),
        children: const [_SheetTitle('Text & layout', inset: false), TypographyControls()],
      ));
}

/// Font, size, line spacing, page width, page color and layout (the reader sheet and Settings > Reading, as on desktop).
class TypographyControls extends StatelessWidget {
  const TypographyControls({super.key});

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final p = app.prefs;
    final t = Palette.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          const _GroupLabel('Font'),
          GridView.count(
            crossAxisCount: 4,
            shrinkWrap: true,
            physics: const NeverScrollableScrollPhysics(),
            mainAxisSpacing: 8,
            crossAxisSpacing: 8,
            childAspectRatio: 0.9,
            children: [
              for (final (i, (family, label)) in fonts.indexed)
                _Choice(
                  selected: p.font == i,
                  onTap: () => app.updatePrefs((p) => p.font = i),
                  child: Column(mainAxisAlignment: MainAxisAlignment.center, children: [
                    Text('Aa', style: TextStyle(fontFamily: family, fontSize: 24, color: t.text)),
                    Text(label, style: TextStyle(fontSize: 11, color: t.muted)),
                  ]),
                ),
            ],
          ),
          const _GroupLabel('Size'),
          Row(children: [
            Text('A', style: TextStyle(fontSize: 12, color: t.text)),
            Expanded(
              child: Slider(
                value: p.fontSize,
                min: 14,
                max: 34,
                divisions: 20,
                label: '${p.fontSize.round()}',
                onChanged: (v) => app.updatePrefs((p) => p.fontSize = v),
              ),
            ),
            Text('A', style: TextStyle(fontSize: 20, color: t.text)),
          ]),
          const _GroupLabel('Line spacing'),
          SegmentedButton<double>(
            showSelectedIcon: false,
            segments: const [
              ButtonSegment(value: 1.45, label: Text('Compact')),
              ButtonSegment(value: 1.65, label: Text('Comfortable')),
              ButtonSegment(value: 1.9, label: Text('Airy')),
            ],
            selected: {[1.45, 1.65, 1.9].firstWhere((v) => (v - p.lineHeight).abs() < 0.01, orElse: () => 1.65)},
            onSelectionChanged: (s) => app.updatePrefs((p) => p.lineHeight = s.first),
          ),
          // Only where the screen is wider than the narrowest column (tablets, landscape), as on desktop.
          if (MediaQuery.sizeOf(context).width > 600) ...[
            const _GroupLabel('Page width'),
            SegmentedButton<double>(
              showSelectedIcon: false,
              segments: const [
                ButtonSegment(value: 600, label: Text('Narrow')),
                ButtonSegment(value: 720, label: Text('Medium')),
                ButtonSegment(value: 880, label: Text('Wide')),
              ],
              selected: {[600.0, 720.0, 880.0].firstWhere((v) => (v - p.width).abs() < 1, orElse: () => 720)},
              onSelectionChanged: (s) => app.updatePrefs((p) => p.width = s.first),
            ),
          ],
          const _GroupLabel('Page color'),
          Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [
            for (final pt in PageTheme.values)
              _PageSwatch(theme: pt, selected: p.pageTheme == pt, onTap: () => app.updatePrefs((p) => p.pageTheme = pt)),
          ]),
          const _GroupLabel('Layout'),
          SegmentedButton<ReadMode>(
            showSelectedIcon: false,
            segments: const [
              ButtonSegment(value: ReadMode.scroll, label: Text('Scroll')),
              ButtonSegment(value: ReadMode.pages, label: Text('Pages')),
            ],
            selected: {p.mode},
            onSelectionChanged: (s) => app.updatePrefs((p) => p.mode = s.first),
          ),
          if (p.mode == ReadMode.pages)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text('Swipe, or tap the left or right edge, to turn pages.', style: TextStyle(fontSize: 12, color: t.muted)),
            ),
        ]);
  }
}

class _Choice extends StatelessWidget {
  const _Choice({required this.selected, required this.onTap, required this.child});
  final bool selected;
  final VoidCallback onTap;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Semantics(
      selected: selected,
      button: true,
      child: Material(
        color: selected ? t.primary.withValues(alpha: 0.1) : Colors.transparent,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12), side: BorderSide(color: selected ? t.primary : t.border)),
        child: InkWell(borderRadius: BorderRadius.circular(12), onTap: onTap, child: child),
      ),
    );
  }
}

class _PageSwatch extends StatelessWidget {
  const _PageSwatch({required this.theme, required this.selected, required this.onTap});
  final PageTheme theme;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final p = AppScope.of(context).prefs;
    // Resolve this page color against the current app theme, as desktop's page_swatch does.
    final sw = Palette.from(
      Prefs()
        ..primary = p.primary
        ..secondary = p.secondary
        ..pageTheme = theme
        ..appTheme = t.dark ? AppTheme.dark : AppTheme.light,
      systemDark: t.dark,
    );
    final label = theme.name[0].toUpperCase() + theme.name.substring(1);
    return Semantics(
      selected: selected,
      button: true,
      label: '$label page',
      child: GestureDetector(
        onTap: onTap,
        child: Column(children: [
          Container(
            width: 48,
            height: 48,
            alignment: Alignment.center,
            decoration: BoxDecoration(color: sw.pageBg, shape: BoxShape.circle, border: Border.all(color: selected ? t.primary : t.border, width: 2)),
            child: Text('Aa', style: TextStyle(fontFamily: 'PT Serif', color: sw.pageText)),
          ),
          const SizedBox(height: 4),
          Text(label, style: TextStyle(fontSize: 11, color: selected ? t.text : t.muted)),
        ]),
      ),
    );
  }
}

class VoiceSheet extends StatelessWidget {
  const VoiceSheet({super.key, required this.reading, required this.onPick, required this.onPreview});
  final bool reading;
  final ValueChanged<int> onPick, onPreview;

  @override
  Widget build(BuildContext context) => _tall((controller) => ListView(
        controller: controller,
        padding: const EdgeInsets.only(bottom: 24),
        children: [const _SheetTitle('Voice'), VoiceList(reading: reading, onPick: onPick, onPreview: onPreview)],
      ));
}

/// Speaks a short sample in `voice` (the speaker buttons in the voice list).
void previewVoice(int voice, double speed) {
  if (!voiceModelInstalled()) return;
  final v = voices()[voice];
  final sample = switch (voiceLanguage(voice: voice)) {
    'es' => 'Hola, soy ${v.name}. ¿Te leo una historia?',
    'pt' => 'Olá, eu sou ${v.name}. Quer que eu leia uma história?',
    'fr' => 'Bonjour, je suis ${v.name}. Je vous lis une histoire ?',
    _ => "Hi, I'm ${v.name}. Shall I read to you?",
  };
  speak(items: [sample], voice: voice, speed: speed);
}

/// All voices: recommended first, then by language, each with a preview button (sheet and Settings).
class VoiceList extends StatelessWidget {
  const VoiceList({super.key, required this.reading, required this.onPick, required this.onPreview});
  final bool reading;
  final ValueChanged<int> onPick, onPreview;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final prefs = AppScope.of(context).prefs;
    final selected = prefs.voice;
    final all = voices();
    bool mine(int id) => prefs.languages.contains(voiceLanguage(voice: id)); // only the user's languages
    final recommended = recommendedVoices().where(mine).toList();
    final groups = <String, List<Voice>>{};
    for (final v in all.where((v) => !recommendedVoices().contains(v.id) && mine(v.id))) {
      groups.putIfAbsent(v.description.split(' · ').first, () => []).add(v);
    }

    Widget row(Voice v) {
      final (a, b) = coverColors(v.name);
      final sel = v.id == selected;
      return ListTile(
        selected: sel,
        selectedTileColor: t.primary.withValues(alpha: 0.12),
        onTap: () => onPick(v.id),
        leading: CircleAvatar(radius: 17, backgroundColor: a, child: Text(v.name[0], style: TextStyle(fontWeight: FontWeight.bold, color: b))),
        title: Row(children: [
          Text(v.name, style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
          if (recommended.contains(v.id)) ...[
            const SizedBox(width: 8),
            StatusBadge('Top pick', container: t.secondaryContainer, on: t.onSecondaryContainer),
          ],
        ]),
        subtitle: Text(v.description, style: TextStyle(fontSize: 12, color: t.muted)),
        trailing: Row(mainAxisSize: MainAxisSize.min, children: [
          if (!reading && voiceModelInstalled())
            IconButton(onPressed: () => onPreview(v.id), tooltip: 'Hear ${v.name}', icon: AppIcon(Ic.speaker, size: 20, color: t.muted)),
          SizedBox(width: 24, child: sel ? AppIcon(Ic.check, size: 20, color: t.primary) : null),
        ]),
      );
    }

    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 24),
        child: Text(
          'All voices run on this phone, no internet needed. Tap the speaker to hear one. Showing your languages (Settings › Languages).',
          style: TextStyle(fontSize: 12, color: t.muted),
        ),
      ),
      if (recommended.isNotEmpty) const Padding(padding: EdgeInsets.symmetric(horizontal: 24), child: _GroupLabel('Recommended')),
      for (final id in recommended) row(all[id]),
      for (final e in groups.entries) ...[
        Padding(padding: const EdgeInsets.symmetric(horizontal: 24), child: _GroupLabel(e.key)),
        for (final v in e.value) row(v),
      ],
    ]);
  }
}

class SpeedSheet extends StatelessWidget {
  const SpeedSheet({super.key, required this.onChanged});
  final ValueChanged<double> onChanged;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final speed = AppScope.of(context).prefs.speed;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(24, 0, 24, 24),
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
          Row(children: [
            Expanded(child: Text('Reading speed', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text))),
            Text('${speed.toStringAsFixed(2)}×', style: TextStyle(fontWeight: FontWeight.bold, color: t.primary)),
          ]),
          Slider(value: speed, min: 0.5, max: 2.0, divisions: 30, onChanged: onChanged),
          SegmentedButton<double>(
            showSelectedIcon: false,
            emptySelectionAllowed: true,
            segments: [for (final v in [0.8, 1.0, 1.25, 1.5]) ButtonSegment(value: v, label: Text('$v×'))],
            selected: {...[0.8, 1.0, 1.25, 1.5].where((v) => (v - speed).abs() < 0.01)},
            onSelectionChanged: (s) => s.isEmpty ? null : onChanged(s.first),
          ),
        ]),
      ),
    );
  }
}
