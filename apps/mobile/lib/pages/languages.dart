// Languages the user reads and listens in (which voices are offered, what the reader can translate
// into), and the translation model behind each, downloaded only for the languages picked.
// Shared by onboarding and Settings. Port of crates/desktop/src/pages/languages.rs.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

String langName(String code) => languages().where((l) => l.code == code).firstOrNull?.name ?? code;

class LanguageList extends StatelessWidget {
  const LanguageList({super.key});

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final mb = translationModelMb();
    void snack(String text) => ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(text)));

    Future<void> remove(Language l) async {
      final ok = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text('Remove translation into ${l.name}?'),
          content: Text('Frees about $mb MB. You can download it again any time.'),
          actions: [
            TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancel')),
            FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Remove')),
          ],
        ),
      );
      if (ok != true) return;
      try {
        await removeTranslation(lang: l.code);
        snack('Translation removed.');
      } catch (e) {
        snack('Could not remove it: ${errorText(e)}');
      }
      app.refreshBooks(); // repaint the list
    }

    Future<void> download(Language l) async {
      final error = await app.installTranslation(l.code);
      if (context.mounted) snack(error == null ? 'Translation into ${l.name} installed.' : 'Translation download failed: ${errorText(error)}');
    }

    Widget row(Language l) {
      final on = app.prefs.languages.contains(l.code);
      final installed = translationInstalled(lang: l.code);
      final busy = app.translationInstalling;
      final downloading = busy?.$1 == l.code;
      final desc = downloading
          ? 'Downloading translation… ${busy!.$2}%'
          : installed
              ? 'Translation installed · ${translationSize(lang: l.code) ~/ 1000000} MB'
              : l.code == 'en'
                  ? 'Voices included. Optional: translate Spanish, Portuguese and French stories into English (~$mb MB).'
                  : 'Voices included. Optional: translate English stories into ${l.name} (~$mb MB).';
      return Opacity(
        opacity: on ? 1 : 0.75,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(20, 12, 12, 12),
          child: Row(children: [
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(l.name, style: TextStyle(fontSize: 15, fontWeight: FontWeight.w500, color: t.text)),
                const SizedBox(height: 2),
                Text(desc, style: TextStyle(fontSize: 13, color: t.muted)),
                if (downloading) ...[
                  const SizedBox(height: 8),
                  LinearProgressIndicator(value: busy!.$2 == 0 ? null : busy.$2 / 100, minHeight: 4, color: t.primary, backgroundColor: t.surfaceHi),
                ],
              ]),
            ),
            if (installed)
              IconButton(tooltip: 'Remove translation', onPressed: () => remove(l), icon: AppIcon(Ic.trash, size: 20, color: t.muted))
            else if (on && !downloading)
              IconButton(tooltip: 'Download translation', onPressed: busy == null ? () => download(l) : null, icon: AppIcon(Ic.download, size: 20, color: t.primary)),
            Switch(
              value: on,
              onChanged: (_) {
                if (!app.toggleLanguage(l.code)) snack('Keep at least one language.');
              },
            ),
          ]),
        ),
      );
    }

    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      for (final (i, l) in languages().indexed) ...[if (i > 0) const Divider(height: 1), row(l)],
    ]);
  }
}
