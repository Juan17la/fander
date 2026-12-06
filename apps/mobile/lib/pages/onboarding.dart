// First-run onboarding: what Fander does (shown, not listed), name, colors, reading style,
// languages, and the voice download. Port of crates/desktop/src/pages/onboarding.rs.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'languages.dart';
import 'reader_sheets.dart';

const _steps = 7;
const _demo = [
  'The rain had stopped by the time she reached the tower.',
  'For once the whole village was quiet enough to hear the sea.',
  'She opened the letter, and read it twice.',
];

class OnboardingPage extends StatefulWidget {
  const OnboardingPage({super.key});

  @override
  State<OnboardingPage> createState() => _OnboardingPageState();
}

class _OnboardingPageState extends State<OnboardingPage> {
  int _step = 0;
  final _name = TextEditingController();

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  void _next() {
    final app = AppScope.of(context);
    FocusManager.instance.primaryFocus?.unfocus();
    if (_step == 1) app.updatePrefs((p) => p.name = _name.text.trim());
    if (_step + 1 >= _steps) {
      app.updatePrefs((p) => p.onboarded = true); // FanderApp swaps in the Shell
      return;
    }
    setState(() => _step++);
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final p = app.prefs;
    final (title, subtitle, content, nextLabel) = switch (_step) {
      0 => (
          'Your fanfic, read to you',
          'Paste a link from AO3 or FanFiction.net, read it in a calm reader, or let a natural voice read it aloud. Everything stays on this phone.',
          const _Welcome(),
          'Get started',
        ),
      1 => (
          'What should we call you?',
          'Just for the greeting. It never leaves this phone.',
          TextField(
            controller: _name,
            autofocus: true,
            textCapitalization: TextCapitalization.words,
            textInputAction: TextInputAction.next,
            onSubmitted: (_) => _next(),
            decoration: InputDecoration(
              hintText: 'Your name',
              prefixIcon: Padding(padding: const EdgeInsets.all(12), child: AppIcon(Ic.user, size: 20, color: t.muted)),
            ),
          ),
          'Continue',
        ),
      2 => ('Make it yours', 'Pick two colors and a theme. You can change them any time in Settings.', const _Colors(), 'Continue'),
      3 => ('How do you like to read?', 'Font and page color. The preview updates as you choose.', const _Reading(), 'Continue'),
      4 => (
          'Which languages do you read?',
          'Pick every language you want stories in. Their voices come with the voice pack. To have stories translated into one, download its translation: about ${translationModelMb()} MB each, only for the languages you pick. You can change this any time in Settings.',
          Container(
            clipBehavior: Clip.antiAlias,
            decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
            child: const LanguageList(),
          ),
          'Continue',
        ),
      5 => (
          'Read aloud, or just read?',
          '54 natural voices that run on your phone, no internet needed afterwards. Prefer reading on your own? Turn it off and the player controls stay out of your way. You can change this any time in Settings.',
          const _Voices(),
          'Continue',
        ),
      _ => (
          "You're all set",
          app.books.isEmpty
              ? (p.name.isEmpty ? "Let's add your first story." : "Let's add your first story, ${p.name}.")
              : (p.name.isEmpty ? 'Your library is ready.' : 'Enjoy your stories, ${p.name}.'),
          Align(alignment: Alignment.centerLeft, child: AppIcon(Ic.mark, size: 64, color: t.primary)),
          app.books.isEmpty ? 'Add my first story' : 'Open my library',
        ),
    };

    return Scaffold(
      body: SafeArea(
        child: Column(children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 16, 24, 0),
            child: Row(children: [
              AppIcon(Ic.mark, size: 26, color: t.primary),
              const SizedBox(width: 10),
              Text('Fander', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text)),
              const Spacer(),
              // Step indicator: one segment per step, filled up to here.
              Semantics(
                label: 'Step ${_step + 1} of $_steps',
                child: SizedBox(
                  width: 120,
                  child: Row(children: [
                    for (var i = 0; i < _steps; i++)
                      Expanded(
                        child: Container(
                          height: 4,
                          margin: const EdgeInsets.symmetric(horizontal: 2),
                          decoration: BoxDecoration(color: i <= _step ? t.primary : t.surfaceTop, borderRadius: BorderRadius.circular(2)),
                        ),
                      ),
                  ]),
                ),
              ),
            ]),
          ),
          Expanded(
            child: ListView(
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              padding: const EdgeInsets.fromLTRB(24, 32, 24, 24),
              children: [
                AnimatedSwitcher(
                  duration: p.reduceMotion ? Duration.zero : const Duration(milliseconds: 250),
                  child: Column(
                    key: ValueKey(_step),
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(title, style: TextStyle(fontSize: 30, fontWeight: FontWeight.bold, height: 1.1, color: t.text)),
                      const SizedBox(height: 10),
                      Text(subtitle, style: TextStyle(fontSize: 16, height: 1.5, color: t.muted)),
                      const SizedBox(height: 24),
                      content,
                    ],
                  ),
                ),
              ],
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 24, 16),
            child: Row(children: [
              if (_step > 0)
                TextButton.icon(
                  onPressed: () => setState(() => _step--),
                  icon: AppIcon(Ic.arrowLeft, size: 18, color: t.primary),
                  label: const Text('Back'),
                ),
              const Spacer(),
              if (_step == 1 || _step == 5) TextButton(onPressed: () => setState(() => _step++), child: const Text('Skip for now')),
              const SizedBox(width: 4),
              FilledButton(onPressed: _next, child: Text(nextLabel)),
            ]),
          ),
        ]),
      ),
    );
  }
}

/// A live miniature of the product: the highlight steps from sentence to sentence while a voice reads.
class _Welcome extends StatefulWidget {
  const _Welcome();

  @override
  State<_Welcome> createState() => _WelcomeState();
}

class _WelcomeState extends State<_Welcome> {
  int _active = 0;
  Timer? _timer;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _timer?.cancel();
    if (!AppScope.of(context).prefs.reduceMotion) {
      _timer = Timer.periodic(const Duration(milliseconds: 1800), (_) => setState(() => _active = (_active + 1) % _demo.length));
    }
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final page = t.forPage();
    final voice = voices()[AppScope.of(context).prefs.voice];
    return Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(color: page.bg, borderRadius: BorderRadius.circular(24), border: Border.all(color: page.border)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text.rich(
          TextSpan(children: [
            for (final (i, s) in _demo.indexed)
              TextSpan(text: '$s ', style: TextStyle(backgroundColor: i == _active ? t.secondary.withValues(alpha: 0.35) : null)),
          ]),
          style: TextStyle(fontFamily: 'PT Serif', fontSize: 18, height: 1.7, color: page.text),
        ),
        const SizedBox(height: 16),
        Container(
          padding: const EdgeInsets.fromLTRB(6, 6, 16, 6),
          decoration: BoxDecoration(color: t.secondaryContainer, borderRadius: BorderRadius.circular(999)),
          child: Row(children: [
            CircleAvatar(radius: 16, backgroundColor: t.primary, child: AppIcon(Ic.pause, size: 14, color: t.onPrimary)),
            const SizedBox(width: 10),
            AppIcon(Ic.waveform, size: 18, color: t.onSecondaryContainer),
            const SizedBox(width: 8),
            Expanded(
              child: Text('${voice.name} · ${voice.description}',
                  maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.onSecondaryContainer)),
            ),
          ]),
        ),
      ]),
    );
  }
}

class _Colors extends StatelessWidget {
  const _Colors();

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final p = app.prefs;
    final t = Palette.of(context);
    Widget label(String s) => Padding(
          padding: const EdgeInsets.only(bottom: 10),
          child: Text(s.toUpperCase(), style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, letterSpacing: 0.6, color: t.muted)),
        );
    Widget swatchRow(int current, void Function(int) pick) => Wrap(spacing: 10, runSpacing: 10, children: [
          for (final (hex, name) in swatches)
            Semantics(
              label: name,
              selected: hex == current,
              button: true,
              child: GestureDetector(
                onTap: () => pick(hex),
                child: Container(
                  width: 40,
                  height: 40,
                  decoration: BoxDecoration(color: Color(0xFF000000 | hex), shape: BoxShape.circle, border: Border.all(color: hex == current ? t.text : Colors.transparent, width: 3)),
                  child: hex == current ? const Center(child: AppIcon(Ic.check, size: 18, color: Color(0xFF1B194D))) : null,
                ),
              ),
            ),
        ]);
    return Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        label('Primary color'),
        swatchRow(p.primary, (hex) => app.updatePrefs((p) => p.primary = hex)),
        const SizedBox(height: 20),
        label('Secondary color'),
        swatchRow(p.secondary, (hex) => app.updatePrefs((p) => p.secondary = hex)),
        const SizedBox(height: 20),
        label('Theme'),
        SegmentedButton<AppTheme>(
          showSelectedIcon: false,
          segments: const [
            ButtonSegment(value: AppTheme.system, label: Text('System')),
            ButtonSegment(value: AppTheme.light, label: Text('Light')),
            ButtonSegment(value: AppTheme.dark, label: Text('Dark')),
          ],
          selected: {p.appTheme},
          onSelectionChanged: (s) => app.updatePrefs((p) => p.appTheme = s.first),
        ),
        const SizedBox(height: 20),
        const Divider(height: 1),
        const SizedBox(height: 16),
        // Live preview of the roles these colors produce.
        Wrap(spacing: 8, runSpacing: 8, crossAxisAlignment: WrapCrossAlignment.center, children: [
          FilledButton.icon(onPressed: () {}, icon: AppIcon(Ic.play, size: 18, color: t.onPrimary), label: const Text('Resume')),
          FilledButton.tonal(onPressed: () {}, child: const Text('Tonal')),
          StatusBadge('Complete', container: t.tertiaryContainer, on: t.onTertiaryContainer),
        ]),
      ]),
    );
  }
}

class _Reading extends StatelessWidget {
  const _Reading();

  @override
  Widget build(BuildContext context) {
    final p = AppScope.of(context).prefs;
    final t = Palette.of(context);
    final page = t.forPage();
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Container(
        padding: const EdgeInsets.all(18),
        decoration: BoxDecoration(color: page.bg, borderRadius: BorderRadius.circular(16), border: Border.all(color: page.border)),
        child: Text(_demo.take(2).join(' '), style: TextStyle(fontFamily: p.fontFamily, fontSize: 18, height: p.lineHeight, color: page.text)),
      ),
      const SizedBox(height: 8),
      const TypographyControls(),
    ]);
  }
}

class _Voices extends StatelessWidget {
  const _Voices();

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final installed = voiceModelInstalled();
    final voice = voices()[app.prefs.voice];
    return Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          AppIcon(Ic.headphones, size: 26, color: t.primary),
          const SizedBox(width: 12),
          Expanded(child: Text('Use read-aloud', style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold, color: t.text))),
          Switch(value: app.prefs.readAloud, onChanged: (v) => app.updatePrefs((p) => p.readAloud = v)),
        ]),
        if (app.prefs.readAloud) ...[
        const SizedBox(height: 16),
        Row(children: [
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text('Kokoro voices', style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold, color: t.text)),
              Text('Starts with ${voice.name} (${voice.description}). About 130 MB, downloaded once.', style: TextStyle(fontSize: 13, color: t.muted)),
            ]),
          ),
        ]),
        const SizedBox(height: 16),
        if (installed)
          Row(children: [
            AppIcon(Ic.checkCircle, size: 20, color: t.primary),
            const SizedBox(width: 8),
            Text('Installed and ready', style: TextStyle(fontWeight: FontWeight.w600, color: t.primary)),
          ])
        else if (app.installing != null) ...[
          Text('Downloading… ${app.installing}% · you can continue, it keeps going in the background', style: TextStyle(fontSize: 13, color: t.muted)),
          const SizedBox(height: 8),
          ClipRRect(
            borderRadius: BorderRadius.circular(2),
            child: LinearProgressIndicator(value: app.installing == 0 ? null : app.installing! / 100, minHeight: 4, color: t.primary, backgroundColor: t.surfaceTop),
          ),
        ] else ...[
          if (app.installError != null) ...[
            Text(errorText(app.installError!), style: TextStyle(fontSize: 13, color: t.onDangerContainer)),
            const SizedBox(height: 8),
          ],
          FilledButton.tonalIcon(
            onPressed: app.installVoices,
            icon: AppIcon(Ic.download, size: 18, color: t.onSecondaryContainer),
            label: const Text('Download voices'),
          ),
        ],
        ],
      ]),
    );
  }
}
