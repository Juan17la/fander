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
            // From the top, with two chapters above the current one for context (never a lone chapter mid-sheet).
            initialScrollIndex: (current - 2).clamp(0, titles.isEmpty ? 0 : titles.length - 1),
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
          SegmentedButton<bool>(
            showSelectedIcon: false,
            segments: const [
              ButtonSegment(value: false, label: Text('Scroll')),
              ButtonSegment(value: true, label: Text('Pages')),
            ],
            selected: {p.mode.paged},
            onSelectionChanged: (s) => app.updatePrefs((p) => p.mode = s.first ? ReadMode.pages : ReadMode.scroll),
          ),
          const SizedBox(height: 4),
          if (p.mode.paged)
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('Two pages side by side'),
              subtitle: Text(MediaQuery.sizeOf(context).width >= 600 ? 'Like an open book.' : 'Shows when the screen is wide: turn the phone sideways or use a tablet.'),
              value: p.mode == ReadMode.twoPages,
              onChanged: (on) => app.updatePrefs((p) => p.mode = on ? ReadMode.twoPages : ReadMode.pages),
            )
          else
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('Scroll through chapters'),
              subtitle: const Text('The next chapter follows on, no stop at the end.'),
              value: p.mode == ReadMode.continuous,
              onChanged: (on) => app.updatePrefs((p) => p.mode = on ? ReadMode.continuous : ReadMode.scroll),
            ),
          if (p.mode.paged) Text('Swipe, or tap the left or right edge, to turn pages.', style: TextStyle(fontSize: 12, color: t.muted)),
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
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(t.r(12)), side: BorderSide(color: selected ? t.primary : t.border)),
        child: InkWell(borderRadius: BorderRadius.circular(t.r(12)), onTap: onTap, child: child),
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
        ..look = p.look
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
          'Offline voices in your languages. Tap the speaker to hear one.',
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

/// AO3 works the user left kudos on, or bookmarked, this session (source links).
final kudosLeft = <String>{}, bookmarked = <String>{};

void _snack(BuildContext context, String msg, [Tone tone = Tone.info]) => showTone(context, msg, tone);

/// The reader's heart: leaves kudos on the AO3 work in one tap, as the logged-in user.
Future<void> leaveKudos(BuildContext context, String url) async {
  if (AppScope.of(context).ao3User.isEmpty) return _snack(context, 'Log in to AO3 in Settings to leave kudos.', Tone.warn);
  (String, Tone) said;
  try {
    said = await ao3Kudos(url: url) ? ('Kudos left. Thank you!', Tone.success) : ('You already left kudos on this story.', Tone.info);
    kudosLeft.add(url);
  } catch (e) {
    said = (errorText(e), Tone.error);
  }
  if (context.mounted) _snack(context, said.$1, said.$2);
}

/// Bookmarks the AO3 work on the user's account, with optional notes.
class BookmarkSheet extends StatefulWidget {
  const BookmarkSheet({super.key, required this.url});
  final String url;

  @override
  State<BookmarkSheet> createState() => _BookmarkSheetState();
}

class _BookmarkSheetState extends State<BookmarkSheet> {
  final _note = TextEditingController();
  bool _private = false, _sending = false;
  String? _error; // shown in the sheet: a snack bar would sit behind it

  @override
  void dispose() {
    _note.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    setState(() {
      _sending = true;
      _error = null;
    });
    try {
      await ao3Bookmark(url: widget.url, notes: _note.text, private: _private);
      bookmarked.add(widget.url);
      if (!mounted) return;
      Navigator.pop(context);
      _snack(context, 'Bookmarked on AO3.', Tone.success);
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _sending = false;
        _error = errorText(e);
      });
    }
  }

  @override
  Widget build(BuildContext context) => _Ao3Form(
        title: 'Bookmark on AO3',
        error: _error,
        children: [
          TextField(controller: _note, decoration: const InputDecoration(hintText: 'Notes (optional)'), maxLines: 4, minLines: 2),
          SwitchListTile(contentPadding: EdgeInsets.zero, title: const Text('Private'), subtitle: const Text('Only you see it'), value: _private, onChanged: (v) => setState(() => _private = v)),
          FilledButton(onPressed: _sending ? null : _save, child: _sending ? const Busy('Saving…') : const Text('Bookmark')),
        ],
      );
}

/// A comment on a chapter, posted to AO3 as the logged-in user. From the reader: the open
/// chapter. From a story's details: [chapters] > 1 lets the user pick which.
class CommentSheet extends StatefulWidget {
  const CommentSheet({super.key, required this.url, required this.chapter, this.chapters = 1});
  final String url;
  final int chapter; // 0-based
  final int chapters;

  @override
  State<CommentSheet> createState() => _CommentSheetState();
}

class _CommentSheetState extends State<CommentSheet> {
  final _text = TextEditingController();
  bool _sending = false;
  String? _error; // shown in the sheet: a snack bar would sit behind it
  late int _chapter = widget.chapter;

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  Future<void> _post() async {
    setState(() {
      _sending = true;
      _error = null;
    });
    try {
      await ao3Comment(url: widget.url, chapter: _chapter, text: _text.text);
      if (!mounted) return;
      Navigator.pop(context, true);
      _snack(context, 'Comment posted on chapter ${_chapter + 1}.', Tone.success);
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _sending = false;
        _error = errorText(e);
      });
    }
  }

  @override
  Widget build(BuildContext context) => _Ao3Form(
        title: 'Comment on chapter ${_chapter + 1}',
        error: _error,
        children: [
          if (widget.chapters > 1)
            Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: Row(children: [
                Expanded(child: Text('Chapter', style: TextStyle(color: Palette.of(context).muted))),
                IconButton(
                  tooltip: 'Previous chapter',
                  onPressed: _chapter > 0 ? () => setState(() => _chapter--) : null,
                  icon: const AppIcon(Ic.caretLeft, size: 20),
                ),
                SizedBox(width: 72, child: Text('${_chapter + 1} of ${widget.chapters}', textAlign: TextAlign.center, style: const TextStyle(fontWeight: FontWeight.w600))),
                IconButton(
                  tooltip: 'Next chapter',
                  onPressed: _chapter + 1 < widget.chapters ? () => setState(() => _chapter++) : null,
                  icon: const AppIcon(Ic.caretRight, size: 20),
                ),
              ]),
            ),
          TextField(
            controller: _text,
            autofocus: true,
            textCapitalization: TextCapitalization.sentences,
            decoration: const InputDecoration(hintText: 'Say something about this chapter'),
            maxLines: 8,
            minLines: 4,
          ),
          const SizedBox(height: 12),
          // Enabled once something is written.
          ListenableBuilder(
            listenable: _text,
            builder: (_, _) => FilledButton(
              onPressed: _sending || _text.text.trim().isEmpty ? null : _post,
              child: _sending ? const Busy('Posting…') : const Text('Post comment'),
            ),
          ),
        ],
      );
}

/// Title and fields of the AO3 sheets, above the keyboard; a log-in hint when logged out.
class _Ao3Form extends StatelessWidget {
  const _Ao3Form({required this.title, required this.children, this.error});
  final String title;
  final List<Widget> children;
  final String? error;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final loggedIn = AppScope.of(context).ao3User.isNotEmpty;
    return Padding(
      padding: EdgeInsets.fromLTRB(24, 0, 24, 24 + MediaQuery.viewInsetsOf(context).bottom),
      child: SingleChildScrollView(
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, mainAxisSize: MainAxisSize.min, children: [
          _SheetTitle(title, inset: false),
          if (error case final e?)
            Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                AppIcon(Ic.warning, size: 18, color: t.danger),
                const SizedBox(width: 8),
                Expanded(child: Text(e, style: TextStyle(color: t.danger))),
              ]),
            ),
          if (loggedIn) ...children else Text('Log in to AO3 in Settings › Accounts to do this as yourself.', style: TextStyle(color: t.muted)),
        ]),
      ),
    );
  }
}
