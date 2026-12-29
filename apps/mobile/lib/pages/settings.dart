// Settings in tabs: General (profile, appearance), Reading (reading, languages), Read aloud,
// Accounts (AO3), Sync & storage, About.
// Port of crates/desktop/src/pages/settings.rs; same settings keys, so both apps agree on library.db.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../update_check.dart';
import '../widgets.dart';
import 'ao3_account.dart';
import 'languages.dart';
import 'reader_sheets.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key});

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  final _name = TextEditingController();
  final _primaryHex = TextEditingController();
  final _secondaryHex = TextEditingController();
  bool _loaded = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_loaded) return;
    _loaded = true;
    final p = AppScope.of(context).prefs;
    _name.text = p.name;
    _syncHex(p);
  }

  @override
  void dispose() {
    for (final c in [_name, _primaryHex, _secondaryHex]) {
      c.dispose();
    }
    super.dispose();
  }

  void _syncHex(Prefs p) {
    _primaryHex.text = '#${p.primary.toRadixString(16).toUpperCase().padLeft(6, '0')}';
    _secondaryHex.text = '#${p.secondary.toRadixString(16).toUpperCase().padLeft(6, '0')}';
  }

  void _snack(String text) => ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(text)));

  void _saveName() {
    final name = _name.text.trim();
    AppScope.of(context).updatePrefs((p) => p.name = name);
    FocusManager.instance.primaryFocus?.unfocus();
    _snack('Name saved.');
  }

  void _applyHex(bool primary) {
    final hex = parseHex(primary ? _primaryHex.text : _secondaryHex.text);
    if (hex == null) return _snack('Use a color like #5E5CE6.');
    AppScope.of(context).updatePrefs((p) => primary ? p.primary = hex : p.secondary = hex);
    FocusManager.instance.primaryFocus?.unfocus();
  }

  void _pickLook(Look look) {
    final app = AppScope.of(context);
    app.updatePrefs((p) => p.setLook(look));
    _syncHex(app.prefs);
  }

  void _pickSwatch(bool primary, int hex) {
    final app = AppScope.of(context);
    app.updatePrefs((p) => primary ? p.primary = hex : p.secondary = hex);
    _syncHex(app.prefs);
  }

  Future<void> _removeVoices() async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Remove the offline voices?'),
        content: const Text('Frees about 180 MB. Read-aloud will download them again the next time you use it.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancel')),
          FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Remove')),
        ],
      ),
    );
    if (ok != true) return;
    try {
      await removeVoiceModel();
      _snack('Voices removed.');
    } catch (e) {
      _snack('Could not remove voices: ${errorText(e)}');
    }
    if (mounted) setState(() {});
  }

  void _openVoices() {
    final app = AppScope.of(context);
    if (voiceModelInstalled()) warmUp(voice: app.prefs.voice); // load while the list opens, so the first preview is quick
    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      useSafeArea: true,
      builder: (_) => VoiceSheet(
        reading: false,
        onPick: (v) {
          app.updatePrefs((p) => p.voice = v);
          if (voiceModelInstalled()) warmUp(voice: v);
        },
        onPreview: (v) => previewVoice(v, app.prefs.speed),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final p = app.prefs;
    final t = Palette.of(context);
    final installed = voiceModelInstalled();
    final voice = voices()[p.voice];
    final (va, vb) = coverColors(voice.name);
    final modelStatus = app.installError != null
        ? errorText(app.installError!)
        : installed
            ? 'Kokoro-82M · installed · ${voiceModelSize() ~/ 1000000} MB'
            : app.installing != null
                ? 'Downloading… ${app.installing}%'
                : 'Not installed · ~130 MB download';

    Widget field(TextEditingController c, String hint, VoidCallback onSave, {bool secret = false, String label = 'Save'}) => Row(children: [
          Expanded(
            child: TextField(
              controller: c,
              obscureText: secret,
              autocorrect: !secret,
              enableSuggestions: !secret,
              decoration: InputDecoration(hintText: hint, isDense: true),
              onSubmitted: (_) => onSave(),
              onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
            ),
          ),
          const SizedBox(width: 8),
          FilledButton.tonal(onPressed: onSave, child: Text(label)),
        ]);

    Widget swatchGroup(String title, bool primary) => _Block(children: [
          Text(title, style: TextStyle(fontSize: 15, fontWeight: FontWeight.w500, color: t.text)),
          const SizedBox(height: 12),
          _Swatches(colors: p.look.swatches, selected: primary ? p.primary : p.secondary, onPick: (hex) => _pickSwatch(primary, hex)),
          const SizedBox(height: 12),
          SizedBox(width: 240, child: field(primary ? _primaryHex : _secondaryHex, '#RRGGBB', () => _applyHex(primary), label: 'Apply')),
        ]);

    // One tab per area, each scrolling on its own; pills, like the nav bar's selected item.
    Widget tab(List<Widget> sections) => ListView(
          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 32),
          children: sections,
        );
    return DefaultTabController(
      length: 6,
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        const Padding(padding: EdgeInsets.fromLTRB(20, 16, 20, 12), child: LargeTitle('Settings', subtitle: 'Everything stays on this phone.')),
        TabBar(
          isScrollable: true,
          tabAlignment: TabAlignment.start,
          padding: const EdgeInsets.symmetric(horizontal: 16), // + 4 label padding: pills line up with the cards
          labelPadding: const EdgeInsets.symmetric(horizontal: 4),
          dividerColor: Colors.transparent,
          indicatorSize: TabBarIndicatorSize.tab,
          indicator: BoxDecoration(color: t.secondaryContainer, borderRadius: BorderRadius.circular(t.ctl)),
          labelColor: t.onSecondaryContainer,
          unselectedLabelColor: t.muted,
          labelStyle: const TextStyle(fontSize: 14, fontWeight: FontWeight.w600),
          splashBorderRadius: BorderRadius.circular(t.ctl),
          tabs: [
            const Tab(height: 40, child: Padding(padding: EdgeInsets.symmetric(horizontal: 10), child: Text('General'))),
            const Tab(height: 40, child: Padding(padding: EdgeInsets.symmetric(horizontal: 10), child: Text('Reading'))),
            const Tab(height: 40, child: Padding(padding: EdgeInsets.symmetric(horizontal: 10), child: Text('Read aloud'))),
            const Tab(height: 40, child: Padding(padding: EdgeInsets.symmetric(horizontal: 10), child: Text('Accounts'))),
            const Tab(height: 40, child: Padding(padding: EdgeInsets.symmetric(horizontal: 10), child: Text('Sync & storage'))),
            const Tab(height: 40, child: Padding(padding: EdgeInsets.symmetric(horizontal: 10), child: Text('About'))),
          ],
        ),
        const SizedBox(height: 4),
        Expanded(
          child: TabBarView(children: [
            tab([
                _Section('Profile', Ic.user, [
                  _Block(children: [
                    const _RowText('Name', 'Used to greet you.'),
                    const SizedBox(height: 10),
                    field(_name, 'Your name', _saveName),
                  ]),
                ]),
                _Section('Appearance', Ic.palette, [
                  _Block(children: [
                    const _RowText('Style', 'Shapes, type and colors. Each style has its own colors and remembers the ones you pick for it.'),
                    const SizedBox(height: 10),
                    LookPicker(prefs: p, onPick: _pickLook),
                  ]),
                  _Block(children: [
                    const _RowText('Theme', "System follows your phone's light or dark mode."),
                    const SizedBox(height: 10),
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
                  ]),
                  swatchGroup('Primary color', true),
                  swatchGroup('Secondary color', false),
                  SwitchListTile(
                    contentPadding: const EdgeInsets.symmetric(horizontal: 20),
                    title: Text('Reduce motion', style: TextStyle(fontWeight: FontWeight.w500, color: t.text)),
                    subtitle: Text('Keeps fades and loading indicators, removes sliding and bouncing.', style: TextStyle(fontSize: 13, color: t.muted)),
                    value: p.reduceMotion,
                    onChanged: (v) => app.updatePrefs((p) => p.reduceMotion = v),
                  ),
                ]),
            ]),
            tab([
                const _Section('Reading', Ic.textAa, [
                  Padding(padding: EdgeInsets.fromLTRB(20, 0, 20, 20), child: TypographyControls()),
                ]),
                const _Section('Languages', Ic.translate, [LanguageList()]),
            ]),
            tab([
                _Section(null, Ic.waveform, [
                  SwitchListTile(
                    contentPadding: const EdgeInsets.symmetric(horizontal: 20),
                    title: Text('Read aloud', style: TextStyle(fontWeight: FontWeight.w500, color: t.text)),
                    subtitle: Text('Show the play button, voices and speed. Off keeps the reader to just reading.', style: TextStyle(fontSize: 13, color: t.muted)),
                    value: p.readAloud,
                    onChanged: (v) => app.updatePrefs((p) => p.readAloud = v),
                  ),
                  if (p.readAloud) ...[
                  _Block(children: [
                    Row(children: [
                      Expanded(child: _RowText('Offline voices', modelStatus)),
                      const SizedBox(width: 12),
                      if (installed)
                        FilledButton.tonal(onPressed: _removeVoices, child: const Text('Remove'))
                      else if (app.installing == null)
                        FilledButton(onPressed: app.installVoices, child: const Text('Download')),
                    ]),
                    if (!installed && app.installing != null) ...[
                      const SizedBox(height: 10),
                      ClipRRect(
                        borderRadius: BorderRadius.circular(3),
                        child: LinearProgressIndicator(value: app.installing == 0 ? null : app.installing! / 100, minHeight: 6, color: t.primary, backgroundColor: t.surfaceHi),
                      ),
                    ],
                  ]),
                  ListTile(
                    contentPadding: const EdgeInsets.symmetric(horizontal: 20),
                    onTap: _openVoices,
                    leading: CircleAvatar(radius: 18, backgroundColor: va, child: Text(voice.name[0], style: TextStyle(fontWeight: FontWeight.bold, color: vb))),
                    title: Text('Voice', style: TextStyle(fontWeight: FontWeight.w500, color: t.text)),
                    subtitle: Text('${voice.name} · ${voice.description}', style: TextStyle(fontSize: 13, color: t.muted)),
                    trailing: AppIcon(Ic.caretRight, size: 18, color: t.muted),
                  ),
                  _Block(children: [
                    _RowText('Speed', '${p.speed.toStringAsFixed(2)}×'),
                    Slider(value: p.speed, min: 0.5, max: 2.0, divisions: 30, onChanged: (v) => app.updatePrefs((p) => p.speed = (v * 20).round() / 20)),
                  ]),
                  SwitchListTile(
                    contentPadding: const EdgeInsets.symmetric(horizontal: 20),
                    title: Text('Continue to the next chapter', style: TextStyle(fontWeight: FontWeight.w500, color: t.text)),
                    subtitle: Text('Keep reading aloud when a chapter ends.', style: TextStyle(fontSize: 13, color: t.muted)),
                    value: p.autoContinue,
                    onChanged: (v) => app.updatePrefs((p) => p.autoContinue = v),
                  ),
                  ],
                ]),
            ]),
            tab([
                _Section(null, Ic.link, [
                  ListTile(
                    contentPadding: const EdgeInsets.symmetric(horizontal: 20, vertical: 4),
                    onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => const Ao3AccountPage())),
                    title: Text('AO3 account', style: TextStyle(fontWeight: FontWeight.w500, color: t.text)),
                    subtitle: Text(
                      app.ao3 ? 'Logged in as ${app.ao3User.isEmpty ? 'a pasted session' : app.ao3User}' : 'Not logged in. Log in to also find works AO3 shows only to members.',
                      style: TextStyle(fontSize: 13, color: t.muted),
                    ),
                    trailing: AppIcon(Ic.caretRight, size: 18, color: t.muted),
                  ),
                ]),
            ]),
            tab([
                const _Section('Sync with computer', Ic.refresh, [_SyncBlock()]),
                _Section('Storage', Ic.folder, [
                  _Block(children: [
                    _RowText('Library folder', '${dataDir()}  ·  ${app.books.length} ${app.books.length == 1 ? 'story' : 'stories'}'),
                  ]),
                ]),
            ]),
            tab([
                _Section(null, Ic.info, [
                  _Block(children: [
                    Text('Fander ${appVersion()}', style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
                    const SizedBox(height: 4),
                    Text(
                      'Voices: Kokoro-82M (Apache 2.0) via sherpa-onnx. Translation: Opus-MT (CC-BY 4.0, Helsinki-NLP) via candle. '
                      'Downloads: AO3 directly, other sites through FicHub.\n'
                      'Fonts: Figtree, Inter, Space Grotesk, PT Serif, Crimson Text, Atkinson Hyperlegible (SIL OFL). Icons: Phosphor (MIT).',
                      style: TextStyle(fontSize: 13, height: 1.5, color: t.muted),
                    ),
                    const SizedBox(height: 12),
                    Align(alignment: Alignment.centerLeft, child: OutlinedButton(onPressed: () => checkForUpdate(manual: true), child: const Text('Check for updates'))),
                  ]),
                ]),
            ]),
          ]),
        ),
      ]),
    );
  }
}

/// Heading with icon, then a card whose rows are separated by dividers (desktop `section`).
/// No title for a tab's only section: the tab already names it.
class _Section extends StatelessWidget {
  const _Section(this.title, this.icon, this.rows);
  final String? title;
  final String icon;
  final List<Widget> rows;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final title = this.title;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      if (title == null)
        const SizedBox(height: 16)
      else
        Padding(
          padding: const EdgeInsets.fromLTRB(4, 20, 4, 12),
          child: Row(children: [
            AppIcon(icon, size: 20, color: t.primary),
            const SizedBox(width: 8),
            Text(title, style: t.sectionStyle),
          ]),
        ),
      Container(
        clipBehavior: Clip.antiAlias,
        decoration: t.card(),
        child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          for (final (i, row) in rows.indexed) ...[if (i > 0) const Divider(height: 1), row],
        ]),
      ),
    ]);
  }
}

class _Block extends StatelessWidget {
  const _Block({required this.children});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.all(20),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: children),
      );
}

class _RowText extends StatelessWidget {
  const _RowText(this.title, this.description);
  final String title, description;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(title, style: TextStyle(fontSize: 15, fontWeight: FontWeight.w500, color: t.text)),
      const SizedBox(height: 2),
      Text(description, style: TextStyle(fontSize: 13, color: t.muted)),
    ]);
  }
}

class _Swatches extends StatelessWidget {
  const _Swatches({required this.colors, required this.selected, required this.onPick});
  final List<(int, String)> colors;
  final int selected;
  final ValueChanged<int> onPick;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Wrap(spacing: 10, runSpacing: 10, children: [
      for (final (hex, name) in colors)
        Semantics(
          label: name,
          selected: hex == selected,
          button: true,
          child: InkResponse(
            onTap: () => onPick(hex),
            radius: 24,
            child: Container(
              width: 40,
              height: 40,
              decoration: BoxDecoration(
                color: Color(0xFF000000 | hex),
                shape: BoxShape.circle,
                border: Border.all(color: hex == selected ? t.text : t.border, width: hex == selected ? 3 : 1),
              ),
              child: hex == selected ? Center(child: AppIcon(Ic.check, size: 18, color: inkOn(Color(0xFF000000 | hex)))) : null,
            ),
          ),
        ),
    ]);
  }
}

/// Wi-Fi sync: enter the code the computer shows (its Settings > Sync with your phone).
class _SyncBlock extends StatefulWidget {
  const _SyncBlock();

  @override
  State<_SyncBlock> createState() => _SyncBlockState();
}

class _SyncBlockState extends State<_SyncBlock> {
  final _code = TextEditingController(), _address = TextEditingController();
  bool _busy = false, _askAddress = false;
  String? _result, _error;
  /// '' merges both libraries; 'phone' or 'computer' keeps that device's library.
  String _keep = '';

  @override
  void dispose() {
    _code.dispose();
    _address.dispose();
    super.dispose();
  }

  Future<void> _sync() async {
    if (_busy || _code.text.trim().isEmpty) return;
    FocusManager.instance.primaryFocus?.unfocus();
    if (_keep.isNotEmpty) {
      final (kept, other) = _keep == 'phone' ? ('this phone', 'computer') : ('the computer', 'phone');
      final ok = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text('Keep only $kept\'s stories?'),
          content: Text('Stories that are only on the $other will be deleted from it. Stories on both keep the newest copy and reading position.'),
          actions: [
            TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancel')),
            FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Sync')),
          ],
        ),
      );
      if (ok != true || !mounted) return;
    }
    setState(() {
      _busy = true;
      _result = _error = null;
    });
    try {
      final r = await syncWithComputer(code: _code.text, address: _address.text, keep: _keep);
      final parts = [
        if (r.received > 0) '${r.received} received',
        if (r.sent > 0) '${r.sent} sent',
        if (r.positions > 0) '${r.positions} reading ${r.positions == 1 ? 'position' : 'positions'} updated',
        if (r.removed > 0) '${r.removed} removed',
      ];
      _result = parts.isEmpty ? 'Already in sync.' : 'Synced: ${parts.join(', ')}.';
      if (mounted) await AppScope.of(context).refreshBooks();
    } catch (e) {
      _error = errorText(e);
      // Discovery failed (router blocks broadcasts): offer the address the computer shows.
      if (_error!.contains("Couldn't find")) _askAddress = true;
    }
    if (mounted) setState(() => _busy = false);
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return _Block(children: [
      const _RowText('Wi-Fi sync',
          'Copies stories and reading positions to your computer over Wi-Fi. '
              'On the computer, press Start in Settings › Sync & storage to get the code.'),
      const SizedBox(height: 12),
      TextField(
        controller: _code,
        enabled: !_busy,
        keyboardType: TextInputType.number,
        decoration: const InputDecoration(hintText: 'Code from your computer', isDense: true),
        onSubmitted: (_) => _sync(),
        onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
      ),
      if (_askAddress) ...[
        const SizedBox(height: 8),
        TextField(
          controller: _address,
          enabled: !_busy,
          keyboardType: TextInputType.url,
          decoration: const InputDecoration(hintText: "Computer's address, e.g. 192.168.1.20", isDense: true),
          onSubmitted: (_) => _sync(),
          onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
        ),
      ],
      const SizedBox(height: 12),
      Text('Stories only on one device', style: TextStyle(fontSize: 13, color: t.muted)),
      const SizedBox(height: 6),
      Wrap(spacing: 6, runSpacing: 6, children: [
        for (final (label, value) in const [('Copy to both', ''), ("Keep this phone's", 'phone'), ("Keep the computer's", 'computer')])
          ChoiceChip(label: Text(label), selected: _keep == value, onSelected: _busy ? null : (_) => setState(() => _keep = value)),
      ]),
      const SizedBox(height: 10),
      SizedBox(
        width: double.infinity,
        child: FilledButton.icon(
          onPressed: _busy ? null : _sync,
          icon: _busy
              ? SizedBox.square(dimension: 16, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted))
              : AppIcon(Ic.refresh, size: 18, color: t.onPrimary),
          label: Text(_busy ? 'Syncing…' : 'Sync now'),
        ),
      ),
      if (_result case final r?) ...[const SizedBox(height: 10), Text(r, style: TextStyle(fontSize: 14, color: t.text))],
      if (_error case final e?) ...[const SizedBox(height: 10), Text(e, style: TextStyle(fontSize: 14, color: t.onDangerContainer))],
    ]);
  }
}
