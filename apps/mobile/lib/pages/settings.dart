// Settings: appearance (theme, primary/secondary seeds) and the voice model.
// shortcut: reading defaults, voices list and AO3 session arrive with the feature/mobile-settings branch.

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key});

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  int? _installing; // percent while the voice model downloads
  String? _installError;

  Future<void> _installVoices() async {
    setState(() {
      _installing = 0;
      _installError = null;
    });
    try {
      await for (final p in installVoiceModel()) {
        if (p.total > 0) setState(() => _installing = p.done * 100 ~/ p.total);
      }
    } catch (e) {
      _installError = errorText(e);
    }
    if (mounted) setState(() => _installing = null);
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final p = app.prefs;
    final t = Palette.of(context);
    return ListView(padding: const EdgeInsets.fromLTRB(20, 16, 20, 24), children: [
      const LargeTitle('Settings'),
      const SectionHeading('Appearance'),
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
      Text('Primary color', style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
      const SizedBox(height: 10),
      _Swatches(selected: p.primary, onPick: (c) => app.updatePrefs((p) => p.primary = c)),
      const SizedBox(height: 20),
      Text('Secondary color', style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
      const SizedBox(height: 10),
      _Swatches(selected: p.secondary, onPick: (c) => app.updatePrefs((p) => p.secondary = c)),
      const SectionHeading('Read-aloud'),
      Container(
        padding: const EdgeInsets.all(20),
        decoration: BoxDecoration(color: t.tertiaryContainer, borderRadius: BorderRadius.circular(20)),
        child: Row(children: [
          AppIcon(Ic.headphones, color: t.onTertiaryContainer),
          const SizedBox(width: 16),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text('Offline voices', style: TextStyle(fontWeight: FontWeight.bold, color: t.onTertiaryContainer)),
              Text(
                _installError ??
                    (voiceModelInstalled()
                        ? '54 voices installed'
                        : _installing != null
                            ? 'Downloading… $_installing%'
                            : 'One-time download, about 130 MB'),
                style: TextStyle(color: t.onTertiaryContainer),
              ),
            ]),
          ),
          if (!voiceModelInstalled())
            FilledButton(onPressed: _installing == null ? _installVoices : null, child: const Text('Download')),
        ]),
      ),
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
    return Wrap(spacing: 12, runSpacing: 12, children: [
      for (final (hex, name) in swatches)
        Semantics(
          label: name,
          selected: hex == selected,
          button: true,
          child: InkResponse(
            onTap: () => onPick(hex),
            radius: 26,
            child: Container(
              width: 44,
              height: 44,
              decoration: BoxDecoration(
                color: Color(0xFF000000 | hex),
                shape: BoxShape.circle,
                border: Border.all(color: hex == selected ? t.text : Colors.transparent, width: 3),
              ),
              child: hex == selected ? Center(child: AppIcon(Ic.check, size: 20, color: const Color(0xFF1B194D))) : null,
            ),
          ),
        ),
    ]);
  }
}
