// Settings: profile, appearance, reading, languages, read aloud, sources, storage, about.
// Port of crates/desktop/src/pages/settings.rs; same settings keys, so both apps agree on library.db.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'languages.dart';
import 'reader_sheets.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key});

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  final _name = TextEditingController();
  final _cookie = TextEditingController();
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
    for (final c in [_name, _cookie, _primaryHex, _secondaryHex]) {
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

  Future<void> _saveCookie() async {
    final text = _cookie.text.trim();
    // Accept a bare value or a full "name=value" cookie string.
    final cookie = text.isEmpty || text.contains('=') ? text : '_otwarchive_session=$text';
    await setSetting(key: 'ao3_cookie', value: cookie);
    // A pasted session belongs to no name Fander knows.
    await setSetting(key: 'ao3_user', value: '');
    if (mounted) AppScope.of(context).setAo3(cookie.isNotEmpty);
    _cookie.clear();
    FocusManager.instance.primaryFocus?.unfocus();
    _snack(cookie.isEmpty ? 'AO3 session removed.' : 'AO3 session saved.');
  }

  void _applyHex(bool primary) {
    final hex = parseHex(primary ? _primaryHex.text : _secondaryHex.text);
    if (hex == null) return _snack('Use a color like #5E5CE6.');
    AppScope.of(context).updatePrefs((p) => primary ? p.primary = hex : p.secondary = hex);
    FocusManager.instance.primaryFocus?.unfocus();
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
          _Swatches(selected: primary ? p.primary : p.secondary, onPick: (hex) => _pickSwatch(primary, hex)),
          const SizedBox(height: 12),
          SizedBox(width: 240, child: field(primary ? _primaryHex : _secondaryHex, '#RRGGBB', () => _applyHex(primary), label: 'Apply')),
        ]);

    return ListView(
      keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
      padding: const EdgeInsets.fromLTRB(20, 16, 20, 32),
      children: [
        const LargeTitle('Settings', subtitle: 'Everything stays on this phone.'),
        _Section('Profile', Ic.user, [
          _Block(children: [
            const _RowText('Name', 'Used to greet you.'),
            const SizedBox(height: 10),
            field(_name, 'Your name', _saveName),
          ]),
        ]),
        _Section('Appearance', Ic.palette, [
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
        const _Section('Reading', Ic.textAa, [
          Padding(padding: EdgeInsets.fromLTRB(20, 0, 20, 20), child: TypographyControls()),
        ]),
        const _Section('Languages', Ic.translate, [LanguageList()]),
        _Section('Read aloud', Ic.waveform, [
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
        _Section('Sources', Ic.link, [
          const _Block(children: [Ao3Account()]),
          // Only while logged out: a write-only box, it never shows the kept session.
          if (!app.ao3)
            _Block(children: [
              const _RowText(
                'AO3 session cookie',
                "If logging in doesn't work, copy the _otwarchive_session cookie for archiveofourown.org from your browser and paste it here instead. "
                    'Stored only on this phone.',
              ),
              const SizedBox(height: 10),
              field(_cookie, '_otwarchive_session value', _saveCookie, secret: true),
            ]),
        ]),
        const _Section('Sync with computer', Ic.refresh, [_SyncBlock()]),
        _Section('Storage', Ic.folder, [
          _Block(children: [
            _RowText('Library folder', '${dataDir()}  ·  ${app.books.length} ${app.books.length == 1 ? 'story' : 'stories'}'),
          ]),
        ]),
        _Section('About', Ic.info, [
          _Block(children: [
            Text('Fander ${appVersion()}', style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
            const SizedBox(height: 4),
            Text(
              'Voices: Kokoro-82M (Apache 2.0) via sherpa-onnx. Translation: Opus-MT (CC-BY 4.0, Helsinki-NLP) via candle. '
              'Downloads: AO3 directly, other sites through FicHub.\n'
              'Fonts: Figtree, PT Serif, Crimson Text, Atkinson Hyperlegible (SIL OFL). Icons: Phosphor (MIT).',
              style: TextStyle(fontSize: 13, height: 1.5, color: t.muted),
            ),
          ]),
        ]),
      ],
    );
  }
}

/// Heading with icon, then a card whose rows are separated by dividers (desktop `section`).
class _Section extends StatelessWidget {
  const _Section(this.title, this.icon, this.rows);
  final String title, icon;
  final List<Widget> rows;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(
        padding: const EdgeInsets.fromLTRB(4, 28, 4, 12),
        child: Row(children: [
          AppIcon(icon, size: 20, color: t.primary),
          const SizedBox(width: 8),
          Text(title, style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold, color: t.text)),
        ]),
      ),
      Container(
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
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
  const _Swatches({required this.selected, required this.onPick});
  final int selected;
  final ValueChanged<int> onPick;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Wrap(spacing: 10, runSpacing: 10, children: [
      for (final (hex, name) in swatches)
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
                border: Border.all(color: hex == selected ? t.text : Colors.transparent, width: 3),
              ),
              child: hex == selected ? const Center(child: AppIcon(Ic.check, size: 18, color: Color(0xFF1B194D))) : null,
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
          'Copy stories and reading positions between this phone and your computer over Wi-Fi. Nothing goes to the cloud. '
              'On the computer, open Settings > Sync with your phone and press Start to see the code.'),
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

/// AO3 account: logged in, who and Log out; logged out, user name, password and Log in. Used in
/// Settings and, from Find's hint, in a sheet (`onLoggedIn` closes it).
class Ao3Account extends StatefulWidget {
  const Ao3Account({super.key, this.onLoggedIn});
  final VoidCallback? onLoggedIn;

  @override
  State<Ao3Account> createState() => _Ao3AccountState();
}

class _Ao3AccountState extends State<Ao3Account> {
  // The password is sent once and cleared, never kept.
  final _login = TextEditingController(), _password = TextEditingController();
  bool _busy = false;

  /// Why the last try failed, shown in the form: a snack bar would hide under Find's sheet.
  String? _error;

  @override
  void dispose() {
    _login.dispose();
    _password.dispose();
    super.dispose();
  }

  void _snack(String text) => ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(text)));

  Future<void> _logIn() async {
    final login = _login.text.trim(), password = _password.text;
    if (login.isEmpty || password.isEmpty) return setState(() => _error = 'Type your AO3 user name and password.');
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final user = await logInAo3(login: login, password: password);
      _password.clear();
      if (!mounted) return;
      AppScope.of(context).setAo3(true, user);
      _snack('Logged in to AO3 as $user.');
      widget.onLoggedIn?.call();
    } catch (e) {
      if (mounted) setState(() => _error = errorText(e));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _logOut() async {
    await logOutAo3();
    if (!mounted) return;
    AppScope.of(context).setAo3(false);
    _snack('Logged out of AO3.');
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    if (app.ao3) {
      return Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        _RowText('AO3 account', 'Logged in as ${app.ao3User.isEmpty ? 'a pasted session' : app.ao3User}. Searches and downloads also find works AO3 shows only to members.'),
        const SizedBox(height: 10),
        OutlinedButton(onPressed: _logOut, child: const Text('Log out')),
      ]);
    }
    return AutofillGroup(
      child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        const _RowText('AO3 account', "Log in to also find works AO3 shows only to members. Your password goes only to AO3 and isn't kept; the session stays on this phone."),
        const SizedBox(height: 10),
        TextField(
          controller: _login,
          autocorrect: false,
          autofillHints: const [AutofillHints.username],
          textInputAction: TextInputAction.next,
          decoration: const InputDecoration(hintText: 'User name or email', isDense: true),
          onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
        ),
        const SizedBox(height: 8),
        TextField(
          controller: _password,
          obscureText: true,
          autocorrect: false,
          enableSuggestions: false,
          autofillHints: const [AutofillHints.password],
          decoration: const InputDecoration(hintText: 'Password', isDense: true),
          onSubmitted: (_) => _logIn(),
          onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
        ),
        if (_error case final error?)
          Container(
            margin: const EdgeInsets.only(top: 10),
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(color: Palette.of(context).dangerContainer, borderRadius: BorderRadius.circular(12)),
            child: Text(error, style: TextStyle(fontSize: 13, color: Palette.of(context).onDangerContainer)),
          ),
        const SizedBox(height: 10),
        FilledButton(onPressed: _busy ? null : _logIn, child: Text(_busy ? 'Logging in…' : 'Log in')),
      ]),
    );
  }
}
