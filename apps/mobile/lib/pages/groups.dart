// Library groups: sets of stories the user makes, or that a downloaded list became. A story can be
// in several groups and is only ever stored once. Shared by the Library and the details page.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';

/// Asks for a group name; null when cancelled.
Future<String?> askGroupName(BuildContext context, {String initial = '', String action = 'Create'}) =>
    showDialog<String>(context: context, builder: (_) => _NameDialog(initial: initial, action: action));

/// Owns its text box, so it is disposed only once the dialog has finished closing.
class _NameDialog extends StatefulWidget {
  const _NameDialog({required this.initial, required this.action});
  final String initial, action;

  @override
  State<_NameDialog> createState() => _NameDialogState();
}

class _NameDialogState extends State<_NameDialog> {
  late final _text = TextEditingController(text: widget.initial);

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  void _done() {
    final name = _text.text.trim();
    Navigator.pop(context, name.isEmpty ? null : name);
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
        title: Text(widget.initial.isEmpty ? 'New group' : 'Rename group'),
        content: TextField(
          controller: _text,
          autofocus: true,
          textCapitalization: TextCapitalization.sentences,
          decoration: const InputDecoration(hintText: 'e.g. Comfort reads'),
          onSubmitted: (_) => _done(),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: const Text('Cancel')),
          FilledButton(onPressed: _done, child: Text(widget.action)),
        ],
      );
}

/// Sheet to put `books` in groups or take them out: each group with a check (on when all of them
/// are in it), and New group.
Future<void> pickGroups(BuildContext context, List<int> books) => showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      isScrollControlled: true,
      builder: (sheet) => _GroupPicker(books: books),
    );

class _GroupPicker extends StatelessWidget {
  const _GroupPicker({required this.books});
  final List<int> books;

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    Future<void> toggle(GroupEntry g, bool on) async {
      for (final b in books) {
        on ? await addToGroup(group: g.id, book: b) : await removeFromGroup(group: g.id, book: b);
      }
      await app.refreshBooks();
    }

    return SafeArea(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.7),
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
            child: Text(books.length == 1 ? 'Groups' : 'Groups for ${books.length} stories', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text)),
          ),
          Flexible(
            child: ListView(shrinkWrap: true, children: [
              for (final g in app.groups)
                CheckboxListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 24),
                  value: books.every(g.books.contains),
                  title: Text(g.name),
                  subtitle: Text('${g.books.length} ${g.books.length == 1 ? 'story' : 'stories'}', style: TextStyle(fontSize: 13, color: t.muted)),
                  onChanged: (on) => toggle(g, on ?? false),
                ),
            ]),
          ),
          ListTile(
            contentPadding: const EdgeInsets.symmetric(horizontal: 24),
            leading: AppIcon(Ic.plus, color: t.primary),
            title: Text('New group', style: TextStyle(color: t.primary, fontWeight: FontWeight.w600)),
            onTap: () async {
              final name = await askGroupName(context);
              if (name == null) return;
              final id = await createGroup(name: name);
              for (final b in books) {
                await addToGroup(group: id, book: b);
              }
              await app.refreshBooks();
            },
          ),
          const SizedBox(height: 8),
        ]),
      ),
    );
  }
}

/// Long-press on a group chip: rename or delete it (its stories stay in the library).
Future<void> manageGroup(BuildContext context, GroupEntry g, {VoidCallback? onDeleted}) => showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      builder: (sheet) {
        final app = AppScope.of(context);
        final t = Palette.of(sheet);
        return SafeArea(
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
              child: Text(g.name, style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text)),
            ),
            ListTile(
              contentPadding: const EdgeInsets.symmetric(horizontal: 24),
              leading: AppIcon(Ic.textAa, color: t.text),
              title: const Text('Rename'),
              onTap: () async {
                Navigator.pop(sheet);
                final name = await askGroupName(context, initial: g.name, action: 'Rename');
                if (name == null) return;
                await renameGroup(id: g.id, name: name);
                await app.refreshBooks();
              },
            ),
            ListTile(
              contentPadding: const EdgeInsets.symmetric(horizontal: 24),
              leading: AppIcon(Ic.trash, color: t.onDangerContainer),
              title: Text('Delete group', style: TextStyle(color: t.onDangerContainer)),
              subtitle: Text('Its stories stay in your library.', style: TextStyle(fontSize: 13, color: t.muted)),
              onTap: () async {
                Navigator.pop(sheet);
                await deleteGroup(id: g.id);
                await app.refreshBooks();
                onDeleted?.call();
              },
            ),
            const SizedBox(height: 8),
          ]),
        );
      },
    );
