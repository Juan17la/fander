// Library: Continue reading card, search, and the cover grid (port of crates/desktop/src/pages/library.rs).
// Long-press (or Select) picks stories for bulk Update / Delete; the info button opens the details.
// The same page shows one group's stories when opened from Lists.

import 'dart:io';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart' show mergeSort;
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import '../app_state.dart';
import '../cover_art.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'details.dart';
import 'groups.dart';
import 'reader.dart';
import 'stats.dart';

/// Search over title, author, site, tags and fandoms (as desktop `matches`).
/// Asks once, then deletes [books]. True when they were deleted.
Future<bool> confirmDelete(BuildContext context, List<BookEntry> books) async {
  final app = AppScope.of(context);
  final one = books.length == 1;
  final ok = await showDialog<bool>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: Text(one ? 'Delete "${books.first.title}"?' : 'Delete ${books.length} stories?'),
      content: Text(one ? 'The book file is removed from this phone.' : 'Their book files are removed from this phone.'),
      actions: [
        TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancel')),
        FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Delete')),
      ],
    ),
  );
  if (ok != true) return false;
  final errors = <String>[];
  for (final b in books) {
    try {
      await removeBook(id: b.id);
    } catch (e) {
      errors.add('${b.title}: ${errorText(e)}');
    }
  }
  if (errors.isNotEmpty) messenger.currentState?.showSnackBar(SnackBar(content: Text('Delete failed: ${errors.join('\n')}')));
  await app.refreshBooks();
  return true;
}

/// Every word of `q` (lower case) is somewhere in the title, author, site, a tag or fandom, or the
/// summary, in any order: "kushina primetime" finds a story by its title and a character.
bool bookMatches(BookEntry b, String q) {
  final hay = [b.title, b.author, b.site, b.summary, ...b.tags, ...b.fandoms].map((s) => s.toLowerCase()).toList();
  return q.split(RegExp(r'\s+')).where((w) => w.isNotEmpty).every((w) => hay.any((h) => h.contains(w)));
}

/// A fandom as readers say it, the same for every site: AO3's "Naruto (Anime & Manga)" and
/// FanFiction.net's "Naruto" are both "Naruto". `fandom_name` in crates/core/src/source.rs does the
/// same: change both.
String fandomName(String name) {
  final last = name.replaceAll(RegExp(r'\([^()]*\)'), ' ').split(' | ').last.split(' - ').first;
  final short = last.split(RegExp(r'\s+')).where((w) => w.isNotEmpty).join(' ');
  return short.isEmpty ? name : short;
}

/// What stories can be filtered by, in the order the sheet shows. Filters and order work as in
/// crates/desktop/src/pages/library.rs: change both.
enum Facet {
  reading('Reading'),
  status('Status'),
  rating('Rating'),
  fandom('Fandom'),
  site('Website');

  const Facet(this.label);
  final String label;

  /// `b`'s values as its card shows them; none when the story doesn't say.
  Set<String> of(BookEntry b) => switch (this) {
        reading => {b.progress <= 0 ? 'Not started' : b.progress >= 0.995 ? 'Finished' : 'Reading'},
        status => {if (b.status.isNotEmpty) b.status == 'Complete' ? 'Complete' : 'In progress'},
        rating => {if (b.rating.isNotEmpty) shortRating(b.rating)},
        fandom => b.fandoms.map(fandomName).toSet(),
        site => {if (b.site.isNotEmpty) shortSite(b.site)},
      };

  /// The values `books` have and how many stories each: a fixed order for the few, else the most used first.
  List<(String, int)> choices(Iterable<BookEntry> books) {
    const order = ['Not started', 'Reading', 'Finished', 'Complete', 'In progress', 'General', 'Teen', 'Mature', 'Explicit', 'Not rated'];
    int rank(String v) => order.contains(v) ? order.indexOf(v) : order.length;
    final n = <String, int>{};
    for (final v in books.expand(of)) {
      n[v] = (n[v] ?? 0) + 1;
    }
    return [for (final e in n.entries) (e.key, e.value)]..sort((a, b) {
        final byRank = rank(a.$1).compareTo(rank(b.$1)), byCount = b.$2.compareTo(a.$2);
        return byRank != 0 ? byRank : byCount != 0 ? byCount : a.$1.compareTo(b.$1);
      });
  }
}

/// Several of one kind widen the list, different kinds narrow it.
bool shelfKeeps(Set<(Facet, String)> picked, BookEntry b) => Facet.values.every((f) {
      final want = picked.where((p) => p.$1 == f);
      return want.isEmpty || want.any((p) => f.of(b).contains(p.$2));
    });

/// (label, stored value). Recent is the core's own order: last opened or added first.
const shelfSorts = [('Recent', ''), ('Title', 'title'), ('Author', 'author'), ('Longest', 'longest'), ('Shortest', 'shortest')];

/// Equal stories keep the core's order.
void sortShelf(List<BookEntry> books, String sort) {
  int text(String a, String b) => a.toLowerCase().compareTo(b.toLowerCase());
  final compare = switch (sort) {
    'title' => (BookEntry a, BookEntry b) => text(a.title, b.title),
    // Unknown authors last.
    'author' => (BookEntry a, BookEntry b) => a.author.isEmpty != b.author.isEmpty ? (a.author.isEmpty ? 1 : -1) : text(a.author, b.author),
    'longest' => (BookEntry a, BookEntry b) => b.words.compareTo(a.words),
    'shortest' => (BookEntry a, BookEntry b) => a.words.compareTo(b.words),
    _ => null,
  };
  if (compare != null) mergeSort(books, compare: compare);
}

class LibraryPage extends StatefulWidget {
  const LibraryPage({super.key, this.onAddStory, this.group});
  final VoidCallback? onAddStory;

  /// Shows only this group's stories, as its own page.
  final int? group;

  @override
  State<LibraryPage> createState() => _LibraryPageState();
}

class _LibraryPageState extends State<LibraryPage> {
  final _search = _Search();
  final _scroll = ScrollController();
  Set<int>? _selected; // selection mode while not null
  final _picked = <(Facet, String)>{}; // filters that are on

  @override
  void dispose() {
    _search.dispose();
    _scroll.dispose();
    super.dispose();
  }

  void _open(BookEntry b) {
    _search.clearFocus();
    Navigator.push(context, MaterialPageRoute(builder: (_) => ReaderPage(entry: b)));
  }

  void _snack(String text) => ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(text)));

  bool _importing = false;

  /// Imports EPUB, HTML and TXT files the user already has (desktop's Import).
  Future<void> _import() async {
    if (_importing) return;
    final app = AppScope.of(context);
    final picked = await FilePicker.pickFiles(dialogTitle: 'Import stories');
    if (picked.isEmpty) return;
    setState(() => _importing = true);
    final tmp = await getTemporaryDirectory();
    final errors = <String>[];
    for (final f in picked) {
      // The picker may hand back a content:// document; copy it out under its own name,
      // since the core picks the format from the file extension.
      // The name comes from the providing app: no path separators, so the copy stays in tmp.
      final copy = File('${tmp.path}/${f.name.replaceAll(RegExp(r'[/\\]'), '_')}');
      try {
        await copy.writeAsBytes(await f.readAsBytes());
        await importFile(path: copy.path);
      } catch (e) {
        errors.add('${f.name}: ${errorText(e)}');
      } finally {
        if (await copy.exists()) await copy.delete();
      }
    }
    await FilePicker.clearTemporaryFiles(); // the picker keeps its own copies in the cache
    await app.refreshBooks();
    if (!mounted) return;
    final ok = picked.length - errors.length;
    setState(() {
      _importing = false;
      // Don't let a search, filter or scroll position hide what was just imported.
      if (ok > 0) {
        _search.clear();
        _picked.clear();
      }
    });
    if (ok > 0 && _scroll.hasClients) _scroll.jumpTo(0);
    _snack(errors.isEmpty ? (ok == 1 ? 'Imported.' : 'Imported $ok stories.') : errors.join('\n'));
  }

  void _toggle(int id) => setState(() {
        _search.clearFocus();
        final sel = _selected ??= {};
        if (!sel.remove(id)) sel.add(id);
      });

  void _details(BookEntry b) {
    _search.clearFocus();
    Navigator.push(context, MaterialPageRoute(builder: (_) => DetailsPage(id: b.id)));
  }

  /// The stories of `books` that the search and filters leave, in the chosen order.
  List<BookEntry> _shown(List<BookEntry> books) {
    final q = _search.text.trim().toLowerCase();
    final shown = books.where((b) => bookMatches(b, q) && shelfKeeps(_picked, b)).toList();
    sortShelf(shown, AppScope.of(context).librarySort);
    return shown;
  }

  /// Order and filters, with only the values `books` have; each choice applies at once.
  void _openFilters(List<BookEntry> books) {
    _search.clearFocus();
    final app = AppScope.of(context);
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      useSafeArea: true,
      backgroundColor: Palette.of(context).surface, // as the Find page's filters
      builder: (_) => DraggableScrollableSheet(
        expand: false,
        initialChildSize: 0.9,
        maxChildSize: 0.95,
        builder: (_, controller) => StatefulBuilder(builder: (sheet, redraw) {
          final t = Palette.of(sheet);
          void set(VoidCallback change) {
            setState(change);
            redraw(() {});
          }

          Widget part(String label, List<Widget> chips) => Padding(
                padding: const EdgeInsets.only(top: 16),
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text(label, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.muted)),
                  const SizedBox(height: 6),
                  Wrap(spacing: 6, runSpacing: 6, children: chips),
                ]),
              );
          final found = _shown(books).length;
          return Column(children: [
            Expanded(
              child: ListView(controller: controller, padding: const EdgeInsets.fromLTRB(20, 0, 20, 24), children: [
                Row(children: [
                  Expanded(child: Text('Filters', style: TextStyle(fontSize: 22, fontWeight: FontWeight.bold, color: t.text))),
                  if (_picked.isNotEmpty) TextButton(onPressed: () => set(_picked.clear), child: const Text('Clear all')),
                ]),
                part('Sort by', [
                  for (final (label, value) in shelfSorts)
                    ChoiceChip(label: Text(label), selected: app.librarySort == value, onSelected: (_) => set(() => app.setLibrarySort(value))),
                ]),
                for (final f in Facet.values)
                  if (f.choices(books) case final choices when choices.isNotEmpty)
                    part(f.label, [
                      for (final (v, n) in choices)
                        FilterChip(
                          label: Text('${v.characters.length > 32 ? '${v.characters.take(31)}…' : v} · $n'),
                          selected: _picked.contains((f, v)),
                          onSelected: (on) => set(() => on ? _picked.add((f, v)) : _picked.remove((f, v))),
                        ),
                    ]),
              ]),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 8, 20, 16),
              child: SizedBox(
                width: double.infinity,
                child: FilledButton(onPressed: () => Navigator.pop(sheet), child: Text('Show $found ${found == 1 ? 'story' : 'stories'}')),
              ),
            ),
          ]);
        }),
      ),
    );
  }

  /// Replaces the title row while selecting: count, select all, and the bulk actions.
  Widget _selectionBar(List<BookEntry> shown) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final sel = _selected!;
    final picked = app.books.where((b) => sel.contains(b.id)).toList();
    final all = shown.every((b) => sel.contains(b.id));
    final on = t.onSecondaryContainer;
    return Container(
      padding: const EdgeInsets.fromLTRB(4, 4, 8, 4),
      decoration: BoxDecoration(color: t.secondaryContainer, borderRadius: BorderRadius.circular(t.r(20))),
      child: Row(children: [
        IconButton(tooltip: 'Done selecting', onPressed: () => setState(() => _selected = null), icon: AppIcon(Ic.x, size: 20, color: on)),
        Expanded(
          // Shrinks instead of wrapping at large font sizes.
          child: FittedBox(
            fit: BoxFit.scaleDown,
            alignment: Alignment.centerLeft,
            child: Text(picked.isEmpty ? 'Select stories' : '${picked.length} selected', style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold, color: on)),
          ),
        ),
        // An icon, so the count stays readable next to the group, update and delete buttons.
        IconButton(
          tooltip: all ? 'Select none' : 'Select all',
          onPressed: () => setState(() => _selected = all ? {} : {...sel, ...shown.map((b) => b.id)}),
          icon: AppIcon(all ? Ic.checkCircle : Ic.check, size: 20, color: on),
        ),
        if (picked.isNotEmpty)
          IconButton(
            tooltip: 'Add to group',
            onPressed: () => pickGroups(context, [for (final b in picked) b.id]),
            icon: AppIcon(Ic.folder, size: 20, color: on),
          ),
        if (picked.any((b) => b.sourceUrl != null))
          IconButton(
            tooltip: 'Check for new chapters',
            onPressed: () {
              for (final b in picked) {
                if (b.sourceUrl case final url?) app.startDownload(url, b.title);
              }
              setState(() => _selected = null);
              _snack('Updating in the background. Follow it in Activity.');
            },
            icon: AppIcon(Ic.refresh, size: 20, color: on),
          ),
        if (picked.isNotEmpty)
          IconButton(
            tooltip: 'Delete',
            onPressed: () async {
              if (await confirmDelete(context, picked) && mounted) setState(() => _selected = null);
            },
            icon: AppIcon(Ic.trash, size: 20, color: t.onDangerContainer),
          ),
      ]),
    );
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final group = app.groups.where((g) => g.id == widget.group).firstOrNull; // gone if deleted elsewhere
    final inGroup = widget.group != null;
    if (inGroup && group == null) return const Scaffold();
    // The library: every story. A group: its own.
    final books = group == null ? app.books : app.books.where((b) => group.books.contains(b.id)).toList();
    final q = _search.text.trim().toLowerCase();
    final narrowed = q.isNotEmpty || _picked.isNotEmpty;
    final shown = _shown(books);
    final hero = !inGroup && !narrowed && _selected == null ? books.where((b) => b.progress > 0 && b.progress < 0.995).firstOrNull : null;
    final list = app.libraryList;

    // Back leaves selection first.
    final page = PopScope(
      canPop: _selected == null,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) setState(() => _selected = null);
      },
      child: BackToTop(controller: _scroll, child: CustomScrollView(controller: _scroll, keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag, slivers: [
      SliverPadding(
        padding: EdgeInsets.fromLTRB(20, inGroup ? 0 : 16, 20, 0),
        sliver: SliverList.list(children: [
          if (!inGroup) ...[
            Row(children: [
              AppIcon(Ic.mark, size: 22, color: t.primary),
              const SizedBox(width: 8),
              Expanded(child: Text(app.prefs.name.isEmpty ? 'Fander' : 'Hi, ${app.prefs.name}', style: TextStyle(color: t.muted, fontWeight: FontWeight.w600))),
              TextButton.icon(
                onPressed: () => Navigator.of(context).push(MaterialPageRoute(builder: (_) => const StatsPage())),
                icon: AppIcon(Ic.sparkle, size: 18, color: t.primary),
                label: const Text('Your reading'),
              ),
            ]),
            const SizedBox(height: 12),
          ],
          if (_selected != null) _selectionBar(shown) else Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Expanded(child: LargeTitle(group?.name ?? 'Library', subtitle: '${books.length} ${books.length == 1 ? 'story' : 'stories'}')),
            if (books.isNotEmpty) ...[
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: IconButton.outlined(
                  tooltip: 'Select stories',
                  onPressed: () => setState(() => _selected = {}),
                  icon: AppIcon(Ic.check, size: 22, color: t.primary),
                ),
              ),
              const SizedBox(width: 8),
            ],
            if (group != null)
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: IconButton.filledTonal(
                  tooltip: 'Add stories',
                  onPressed: () => addStories(context, group.id),
                  icon: AppIcon(Ic.plus, size: 22, color: t.onSecondaryContainer),
                ),
              )
            else if (books.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: IconButton.filledTonal(
                  tooltip: 'Import EPUB, HTML or TXT files',
                  onPressed: _importing ? null : _import,
                  icon: _importing
                      ? SizedBox.square(dimension: 20, child: CircularProgressIndicator(strokeWidth: 2, color: t.onSecondaryContainer))
                      : AppIcon(Ic.fileUp, size: 22, color: t.onSecondaryContainer),
                ),
              ),
          ]),
          if (!inGroup && app.prefs.readAloud && !voiceModelInstalled()) ...[const SizedBox(height: 16), const _VoicesCard()],
          if (books.isNotEmpty) ...[
            const SizedBox(height: 16),
            Row(children: [
              Expanded(
                child: TextField(
                  controller: _search,
                  focusNode: _search.focus,
                  onChanged: (_) => setState(() {}),
                  onTapOutside: (_) => _search.clearFocus(),
                  textInputAction: TextInputAction.search,
                  decoration: InputDecoration(
                    hintText: 'Search your stories',
                    prefixIcon: Padding(padding: const EdgeInsets.all(12), child: AppIcon(Ic.search, size: 20, color: t.muted)),
                    suffixIcon: q.isEmpty
                        ? null
                        : IconButton(
                            tooltip: 'Clear search',
                            onPressed: () => setState(_search.clear),
                            icon: AppIcon(Ic.x, size: 18, color: t.muted),
                          ),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              IconButton.filled(
                tooltip: 'Filters',
                style: IconButton.styleFrom(backgroundColor: t.tertiaryContainer),
                onPressed: () => _openFilters(books),
                icon: AppIcon(Ic.funnel, size: 22, color: t.onTertiaryContainer),
              ),
            ]),
            // What is on, each removable without opening the sheet.
            if (_picked.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Wrap(spacing: 6, runSpacing: 6, children: [
                  for (final p in _picked)
                    InputChip(
                      label: ConstrainedBox(constraints: const BoxConstraints(maxWidth: 240), child: Text(p.$2, overflow: TextOverflow.ellipsis)),
                      onDeleted: () => setState(() => _picked.remove(p)),
                      deleteButtonTooltipMessage: 'Remove ${p.$2}',
                    ),
                  TextButton(onPressed: () => setState(_picked.clear), child: const Text('Clear all')),
                ]),
              ),
          ],
          if (hero != null) ...[
            const SectionHeading('Continue reading'),
            _HeroCard(book: hero, onResume: () => _open(hero)),
          ],
          if (books.isNotEmpty)
            Row(children: [
              Expanded(child: SectionHeading(narrowed ? '${shown.length} found' : inGroup ? 'Stories' : 'All stories')),
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: SegmentedButton<bool>(
                  segments: const [ButtonSegment(value: false, label: Text('Gallery')), ButtonSegment(value: true, label: Text('List'))],
                  selected: {list},
                  onSelectionChanged: (v) => app.setLibraryList(v.first),
                ),
              ),
            ]),
        ]),
      ),
      if (!inGroup && books.isEmpty)
        SliverFillRemaining(hasScrollBody: false, child: _EmptyLibrary(onAddStory: widget.onAddStory, onImport: _importing ? null : _import))
      else if (shown.isEmpty)
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(32, 48, 32, 0),
          sliver: SliverToBoxAdapter(
            child: Column(children: [
              AppIcon(narrowed ? Ic.search : Ic.folder, size: 28, color: t.subtle),
              const SizedBox(height: 8),
              Text(
                switch ((q.isEmpty, _picked.isEmpty)) {
                  (true, true) => 'Nothing in this group yet. Tap Add stories to pick some from your library.',
                  (true, false) => 'No stories match these filters.',
                  (false, true) => 'No stories match "$q".',
                  (false, false) => 'No stories match "$q" with these filters.',
                },
                textAlign: TextAlign.center,
                style: TextStyle(color: t.muted),
              ),
            ]),
          ),
        )
      else if (list)
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
          sliver: SliverList.separated(
            itemCount: shown.length,
            separatorBuilder: (_, _) => const SizedBox(height: 12),
            itemBuilder: (context, i) {
              final b = shown[i];
              final updating = b.sourceUrl != null && app.isDownloading(b.sourceUrl!);
              final sel = _selected?.contains(b.id);
              return StoryCard(
                fic: Fic.book(b),
                selected: sel == true,
                onTap: updating && sel == null ? null : () => sel != null ? _toggle(b.id) : _open(b),
                onLongPress: () => _toggle(b.id),
                trailing: updating
                    ? SizedBox.square(dimension: 20, child: CircularProgressIndicator(strokeWidth: 2, color: t.primary))
                    : sel != null
                        ? AppIcon(sel ? Ic.checkCircle : Ic.check, size: 24, color: sel ? t.primary : t.outline)
                        : SizedBox.square(
                            dimension: 32,
                            child: IconButton(
                              tooltip: 'About this story',
                              padding: EdgeInsets.zero,
                              onPressed: () => _details(b),
                              icon: AppIcon(Ic.info, size: 20, color: t.muted),
                            ),
                          ),
              );
            },
          ),
        )
      else
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
          // Cells as tall as their content (cover 2:3, then two title lines, author, stats, chips),
          // so rows don't leave an empty band under each card.
          sliver: SliverLayoutBuilder(builder: (context, c) {
            final cols = (c.crossAxisExtent / 200).ceil();
            final w = (c.crossAxisExtent - (cols - 1) * 16) / cols;
            final textScale = MediaQuery.textScalerOf(context).scale(1);
            return SliverGrid(
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(crossAxisCount: cols, mainAxisSpacing: 24, crossAxisSpacing: 16, mainAxisExtent: w * 1.5 + 122 * textScale),
            delegate: SliverChildBuilderDelegate(
              (context, i) => _BookTile(
                book: shown[i],
                updating: shown[i].sourceUrl != null && app.isDownloading(shown[i].sourceUrl!),
                selected: _selected?.contains(shown[i].id),
                onTap: () => _selected != null ? _toggle(shown[i].id) : _open(shown[i]),
                onLongPress: () => _toggle(shown[i].id),
                onInfo: () => _details(shown[i]),
              ),
              childCount: shown.length,
            ),
          );
          }),
        ),
      ])),
    );
    if (group == null) return page;
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(tooltip: 'Back', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.arrowLeft, color: t.text)),
        actions: [
          IconButton(
            tooltip: 'Options for ${group.name}',
            onPressed: () => manageGroup(context, group, onDeleted: () => Navigator.pop(context)),
            icon: AppIcon(Ic.more, color: t.text),
          ),
        ],
      ),
      body: page,
    );
  }
}

/// Search text plus its focus. Dropping focus (not just hiding the keyboard) keeps dialogs and
/// sheets from handing focus back to the field, which reopened the keyboard after they closed.
class _Search extends TextEditingController {
  final focus = FocusNode();
  void clearFocus() => focus.unfocus();

  @override
  void dispose() {
    focus.dispose();
    super.dispose();
  }
}

class _HeroCard extends StatelessWidget {
  const _HeroCard({required this.book, required this.onResume});
  final BookEntry book;
  final VoidCallback onResume;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    // Brutalist's primary container is the button's own color, so its hero takes the secondary one.
    final brutal = t.look == Look.brutalist;
    final on = brutal ? t.onSecondaryContainer : t.onPrimaryContainer;
    return Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(color: brutal ? t.secondaryContainer : t.primaryContainer, borderRadius: BorderRadius.circular(t.r(28)), border: t.outlined),
      child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Cover.fic(Fic.book(book), width: 92, progress: book.progress),
        const SizedBox(width: 18),
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(book.title, maxLines: 3, overflow: TextOverflow.ellipsis, style: TextStyle(fontFamily: t.titleFont, fontSize: 20, fontWeight: FontWeight.bold, height: 1.15, color: on)),
            const SizedBox(height: 4),
            Text(book.author, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14, color: on.withValues(alpha: 0.75))),
            const SizedBox(height: 12),
            ClipRRect(
              borderRadius: BorderRadius.circular(3),
              child: LinearProgressIndicator(value: book.progress, minHeight: 6, color: brutal ? on : t.primary, backgroundColor: on.withValues(alpha: 0.14)),
            ),
            const SizedBox(height: 6),
            Text(
              'Chapter ${book.chapter + 1} of ${book.chapters < 1 ? 1 : book.chapters} · ${percentLabel(book.progress)}',
              style: TextStyle(fontSize: 13, fontWeight: FontWeight.w500, color: on),
            ),
            const SizedBox(height: 12),
            FilledButton.icon(onPressed: onResume, icon: AppIcon(Ic.play, size: 18, color: t.onPrimary), label: const Text('Resume')),
          ]),
        ),
      ]),
    );
  }
}

class _BookTile extends StatelessWidget {
  const _BookTile({required this.book, required this.updating, required this.selected, required this.onTap, required this.onLongPress, required this.onInfo});
  final BookEntry book;
  final bool updating;
  final bool? selected; // null: not selecting
  final VoidCallback onTap, onLongPress, onInfo;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final b = book;
    final status = switch (b.status) {
      'Complete' => StatusBadge('Complete', container: t.tertiaryContainer, on: t.onTertiaryContainer),
      'In progress' => StatusBadge('WIP', container: t.secondaryContainer, on: t.onSecondaryContainer),
      _ => null,
    };
    final sel = selected;
    return Semantics(
      button: true,
      selected: sel,
      hint: sel == null ? 'Long-press to select' : null,
      child: GestureDetector(
        onTap: updating && sel == null ? null : onTap,
        onLongPress: onLongPress,
        child: LayoutBuilder(
          builder: (context, c) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Stack(clipBehavior: Clip.none, children: [
              Cover.fic(Fic.book(b), width: c.maxWidth, progress: b.progress, bandKudos: false), // the info button sits there
              if (updating)
                Positioned.fill(
                  child: Container(
                    decoration: BoxDecoration(color: t.bg.withValues(alpha: 0.72), borderRadius: BorderRadius.circular(t.r(12))),
                    child: Column(mainAxisAlignment: MainAxisAlignment.center, children: [
                      SizedBox.square(dimension: 28, child: CircularProgressIndicator(strokeWidth: 3, color: t.primary)),
                      const SizedBox(height: 8),
                      Text('Updating…', style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: t.text)),
                    ]),
                  ),
                ),
              if (sel == true)
                Positioned.fill(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: t.primary.withValues(alpha: 0.16),
                      border: Border.all(color: t.primary, width: 4),
                      borderRadius: BorderRadius.circular(t.r(12)),
                    ),
                  ),
                ),
              if (sel != null)
                Positioned(
                  top: 8,
                  left: 8,
                  child: Container(
                    width: 28,
                    height: 28,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: sel ? t.primary : t.bg.withValues(alpha: 0.86),
                      border: sel ? null : Border.all(color: t.outline, width: 2),
                    ),
                    child: sel ? Center(child: AppIcon(Ic.check, size: 16, color: t.onPrimary)) : null,
                  ),
                ),
              // On the cover's author band, so it never hides the fandom label at the top.
              if (sel == null && !updating)
                // Centred in the band, inset like the author name (the 48 px target overhangs).
                Positioned(
                  right: 14 * c.maxWidth / 170 - 14,
                  bottom: (34 * c.maxWidth / 170 - 48) / 2,
                  child: IconButton(
                    tooltip: 'About this story',
                    onPressed: onInfo,
                    icon: AppIcon(Ic.info, size: 20, color: fandomCoverColors(coverLabel(b), b.title).$1),
                  ),
                ),
            ]),
            const SizedBox(height: 10),
            Text(b.title, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontWeight: FontWeight.w600, color: t.text, height: 1.2)),
            const SizedBox(height: 2),
            Text(b.author.isEmpty ? 'Unknown author' : b.author, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.muted)),
            const SizedBox(height: 2),
            Row(children: [
              Expanded(child: Text('${b.chapters} ch · ${compact(b.words)}', style: TextStyle(fontSize: 12, color: t.muted))),
              Text(percentLabel(b.progress), style: TextStyle(fontSize: 12, fontWeight: FontWeight.bold, color: b.progress > 0 ? t.primary : t.muted)),
            ]),
            const SizedBox(height: 6),
            // One row of badges/tags, clipped instead of wrapping.
            ClipRect(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                physics: const NeverScrollableScrollPhysics(),
                child: Row(children: [
                  if (status != null) ...[status, const SizedBox(width: 4)],
                  for (final tag in b.tags.take(2)) ...[TagChip(tag.length > 16 ? '${tag.substring(0, 15)}…' : tag), const SizedBox(width: 4)],
                ]),
              ),
            ),
          ]),
        ),
      ),
    );
  }
}

/// Shown until the voices are installed (desktop's sidebar card): read-aloud needs them.
class _VoicesCard extends StatelessWidget {
  const _VoicesCard();

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final on = t.onTertiaryContainer;
    final pct = app.installing;
    return Container(
      padding: const EdgeInsets.fromLTRB(16, 14, 8, 14),
      decoration: BoxDecoration(color: t.tertiaryContainer, borderRadius: BorderRadius.circular(t.r(16))),
      child: Row(children: [
        AppIcon(Ic.headphones, size: 22, color: on),
        const SizedBox(width: 12),
        Expanded(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text('Offline voices', style: TextStyle(fontSize: 14, fontWeight: FontWeight.bold, color: on)),
            const SizedBox(height: 2),
            Text(
              pct != null
                  ? 'Downloading… $pct%'
                  : app.installError != null
                      ? errorText(app.installError!)
                      : 'For read-aloud. A 130 MB download, once.',
              style: TextStyle(fontSize: 12, color: on),
            ),
            if (pct != null) ...[
              const SizedBox(height: 8),
              ClipRRect(
                borderRadius: BorderRadius.circular(2),
                child: LinearProgressIndicator(value: pct == 0 ? null : pct / 100, minHeight: 4, color: on, backgroundColor: on.withValues(alpha: 0.18)),
              ),
            ],
          ]),
        ),
        if (pct == null)
          TextButton.icon(
            onPressed: app.installVoices,
            style: TextButton.styleFrom(foregroundColor: on),
            icon: AppIcon(Ic.download, size: 18, color: on),
            label: const Text('Download'),
          ),
      ]),
    );
  }
}

class _EmptyLibrary extends StatelessWidget {
  const _EmptyLibrary({required this.onAddStory, required this.onImport});
  final VoidCallback? onAddStory;
  final VoidCallback? onImport;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Padding(
      padding: const EdgeInsets.all(32),
      child: Column(mainAxisAlignment: MainAxisAlignment.center, children: [
        AppIcon(Ic.mark, size: 72, color: t.primary),
        const SizedBox(height: 16),
        Text('Your shelf is empty', style: TextStyle(fontSize: 24, fontWeight: FontWeight.bold, color: t.text)),
        const SizedBox(height: 8),
        Text('Paste a link from AO3 or FanFiction.net, or import EPUB, HTML and TXT files you already have.',
            textAlign: TextAlign.center, style: TextStyle(fontSize: 15, color: t.muted)),
        const SizedBox(height: 20),
        FilledButton.icon(onPressed: onAddStory, icon: AppIcon(Ic.plus, size: 20, color: t.onPrimary), label: const Text('Add a story')),
        const SizedBox(height: 8),
        OutlinedButton.icon(onPressed: onImport, icon: AppIcon(Ic.fileUp, size: 20, color: t.primary), label: const Text('Import files')),
      ]),
    );
  }
}
