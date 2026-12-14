// Library groups: sets of stories the user makes, or that a downloaded list became. A story can be
// in several groups and is only ever stored once. Shared by the Library and the details page.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'library.dart';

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
              leading: AppIcon(Ic.plus, color: t.text),
              title: const Text('Add stories'),
              onTap: () {
                Navigator.pop(sheet);
                addStories(context, g.id);
              },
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
                final ok = await showDialog<bool>(
                  context: context,
                  builder: (ctx) => AlertDialog(
                    title: Text('Delete the group "${g.name}"?'),
                    content: const Text('Its stories stay in your library.'),
                    actions: [
                      TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancel')),
                      FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Delete group')),
                    ],
                  ),
                );
                if (ok != true) return;
                try {
                  await deleteGroup(id: g.id);
                } catch (e) {
                  messenger.currentState?.showSnackBar(SnackBar(content: Text("Couldn't delete the group: ${errorText(e)}")));
                  return;
                }
                await app.refreshBooks();
                onDeleted?.call();
              },
            ),
            const SizedBox(height: 8),
          ]),
        );
      },
    );

/// A searchable checklist of library stories; ticking one puts it in group `id`, unticking takes it out.
Future<void> addStories(BuildContext context, int id) => showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      isScrollControlled: true,
      builder: (_) => _AddStories(group: id),
    );

class _AddStories extends StatefulWidget {
  const _AddStories({required this.group});
  final int group;

  @override
  State<_AddStories> createState() => _AddStoriesState();
}

class _AddStoriesState extends State<_AddStories> {
  final _search = TextEditingController();

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final g = app.groups.where((g) => g.id == widget.group).firstOrNull;
    if (g == null) return const SizedBox.shrink();
    final q = _search.text.trim().toLowerCase();
    final books = app.books.where((b) => bookMatches(b, q)).toList();
    return SafeArea(
      child: Padding(
        padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom),
        child: SizedBox(
          height: MediaQuery.sizeOf(context).height * 0.75,
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 0, 24, 8),
              child: Text('Add stories to ${g.name}', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text)),
            ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 24),
              child: TextField(
                controller: _search,
                decoration: InputDecoration(hintText: 'Search your stories', prefixIcon: AppIcon(Ic.search, size: 20, color: t.muted)),
                onChanged: (_) => setState(() {}),
              ),
            ),
            Expanded(
              child: ListView.builder(
                itemCount: books.length,
                itemBuilder: (_, i) {
                  final b = books[i];
                  return CheckboxListTile(
                    contentPadding: const EdgeInsets.symmetric(horizontal: 24),
                    value: g.books.contains(b.id),
                    title: Text(b.title, maxLines: 1, overflow: TextOverflow.ellipsis),
                    subtitle: Text(b.author, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.muted)),
                    onChanged: (on) async {
                      on == true ? await addToGroup(group: g.id, book: b.id) : await removeFromGroup(group: g.id, book: b.id);
                      await app.refreshBooks();
                    },
                  );
                },
              ),
            ),
          ]),
        ),
      ),
    );
  }
}
