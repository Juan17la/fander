// Library: greeting, totals and the cover grid.
// shortcut: no search, Continue reading card or update/delete yet; the feature/mobile-library branch adds them.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'reader.dart';

class LibraryPage extends StatelessWidget {
  const LibraryPage({super.key, required this.onAddStory});
  final VoidCallback onAddStory;

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final books = app.books;
    final words = books.fold<int>(0, (sum, b) => sum + b.words);
    return CustomScrollView(slivers: [
      SliverPadding(
        padding: const EdgeInsets.fromLTRB(20, 16, 20, 8),
        sliver: SliverToBoxAdapter(
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Row(children: [
              AppIcon(Ic.mark, size: 22, color: t.primary),
              const SizedBox(width: 8),
              Text(app.prefs.name.isEmpty ? 'Fander' : 'Hi, ${app.prefs.name}', style: TextStyle(color: t.muted, fontWeight: FontWeight.w600)),
            ]),
            const SizedBox(height: 12),
            LargeTitle('Library', subtitle: '${books.length} ${books.length == 1 ? 'story' : 'stories'} · ${compact(words)} words'),
          ]),
        ),
      ),
      if (books.isEmpty)
        SliverFillRemaining(
          hasScrollBody: false,
          child: Center(
            child: Column(mainAxisSize: MainAxisSize.min, children: [
              Text('No stories yet', style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold, color: t.text)),
              const SizedBox(height: 4),
              Text('Paste an AO3 or FanFiction.net link to start.', style: TextStyle(color: t.muted)),
              const SizedBox(height: 16),
              FilledButton.icon(onPressed: onAddStory, icon: AppIcon(Ic.plus, size: 20, color: t.onPrimary), label: const Text('Add story')),
            ]),
          ),
        )
      else
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(20, 16, 20, 24),
          sliver: SliverGrid(
            gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(maxCrossAxisExtent: 200, mainAxisSpacing: 20, crossAxisSpacing: 16, childAspectRatio: 0.46),
            delegate: SliverChildBuilderDelegate((context, i) => _BookTile(books[i]), childCount: books.length),
          ),
        ),
    ]);
  }
}

class _BookTile extends StatelessWidget {
  const _BookTile(this.book);
  final BookEntry book;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return GestureDetector(
      onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => ReaderPage(entry: book))),
      child: LayoutBuilder(
        builder: (context, c) => Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Cover(title: book.title, author: book.author, label: coverLabel(book), width: c.maxWidth, progress: book.progress),
          const SizedBox(height: 10),
          Text(book.title, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontWeight: FontWeight.w600, color: t.text, height: 1.2)),
          const SizedBox(height: 2),
          Text(book.author, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.muted)),
          const SizedBox(height: 2),
          Text('${book.chapters} ch · ${compact(book.words)} · ${percentLabel(book.progress)}', style: TextStyle(fontSize: 12, color: t.subtle)),
        ]),
      ),
    );
  }
}
