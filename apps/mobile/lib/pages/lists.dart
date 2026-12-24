// Lists: the user's AO3 lists (bookmarks, marked for later, history, subscriptions, collections,
// series and their own profile), the groups they made in the app, and AO3's collection search.
// Lists of works open in list.dart, a group in the Library's group view (library.dart).

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../src/rust/api/fander.dart' as rust;
import '../theme.dart';
import '../widgets.dart';
import 'ao3_account.dart';
import 'author.dart';
import 'groups.dart';
import 'library.dart';
import 'list.dart';

const ao3Site = 'Archive of Our Own';

/// The AO3 calls of the Lists, list, author and story pages, in one place so widget tests and the
/// debug sample data (lists_sample.dart) can stand in for the Rust bridge.
class ListsApi {
  const ListsApi();
  List<ListLink> myLists() => rust.myAo3Lists();
  Future<ListResults> listWorks(String url, int page) => rust.listWorks(url: url, page: page);
  Future<ListHits> userLists(String user, UserListKind kind, int page) => rust.userLists(user: user, kind: kind, page: page);
  Future<AuthorProfile> profile(String author) => rust.authorProfile(author: author);
  Future<SearchResults> authorWorks(String site, String author, int page) => rust.authorWorks(site: site, author: author, page: page);
  Future<List<ListHit>> authorLists(String site, String author) => rust.authorLists(site: site, author: author);
  Future<bool> markForLater(String url, bool later) => rust.ao3MarkForLater(url: url, later: later);
  Future<bool> subscribe(String url, bool on) => rust.ao3Subscribe(url: url, subscribe: on);
}

ListsApi listsApi = const ListsApi();

/// Core's errors for a missing or expired AO3 log-in; those get a Log in button.
bool needsLogIn(String error) => error.contains('log-in has expired') || error.contains('Log in to AO3');

/// "1.2k works" when the site counts the list. AO3 doesn't count the user's own lists: then only
/// what is loaded, once it is all there; never "0 works".
String? listCount(int total, int loaded, {required bool hasMore, bool wattpad = false}) {
  final n = total > 0 ? total : (hasMore ? 0 : loaded);
  if (n == 0) return null;
  return '${compact(n)} ${wattpad ? (n == 1 ? 'story' : 'stories') : (n == 1 ? 'work' : 'works')}';
}

/// What Download all asks before starting (title, text); null for a short list. [count] is null
/// when the site doesn't say how many stories the list has.
(String, String)? downloadAllPrompt(int? count, {required bool wattpad}) {
  if (count != null && count <= 15) return null;
  final site = wattpad ? 'Wattpad' : 'AO3';
  final perStory = wattpad ? 3 : 6; // seconds: the download plus the pause between stories
  final pace = "Fander downloads them one at a time with a short pause in between, so $site doesn't block you for asking too much at once.";
  const keep = 'Keep Fander open meanwhile; you can stop it any time, and what is downloaded stays.';
  if (count == null) return ('Download the whole list?', "$site doesn't say how many stories this list has. $pace Each one takes about $perStory seconds. $keep");
  final minutes = (count * perStory / 60).ceil();
  return ('Download all $count stories?', '$pace That takes about ${minutes < 2 ? 'a minute' : '$minutes minutes'}. $keep');
}

/// A list of works with nothing to show.
String emptyListText(String kind, int total) => switch (kind) {
      'History' || 'Marked for later' => 'Nothing here yet. AO3 keeps this list only while history is turned on in your AO3 preferences.',
      _ when total > 0 => "This list's works are hidden from guests or can't be downloaded.",
      _ => 'Nothing in this list yet.',
    };

/// Marks a story for later or subscribes (or undoes it) on AO3 and says how it went. Returns the
/// new state, or null when nothing changed (logged out, or AO3 failed). Logged out, it says so as
/// kudos does; a session pasted by hand counts as logged in.
Future<bool?> ao3Toggle(BuildContext context, {required bool on, required Future<bool> Function(bool on) send, required String loggedOut, required String done, required String undone}) async {
  if (!AppScope.of(context).ao3) {
    showTone(context, loggedOut, Tone.warn);
    return null;
  }
  try {
    await send(on); // false only means it already was so
    if (context.mounted) showTone(context, on ? done : undone, Tone.success);
    return on;
  } catch (e) {
    if (context.mounted) showTone(context, errorText(e), Tone.error);
    return null;
  }
}

void _logIn(BuildContext context) => Navigator.push(context, MaterialPageRoute(builder: (_) => const Ao3AccountPage()));

/// A list that failed to load: why, Try again, and Log in when the log-in is missing or expired.
class LoadError extends StatelessWidget {
  const LoadError(this.message, {super.key, required this.onRetry});
  final String message;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Container(
      margin: const EdgeInsets.only(top: 12),
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(color: t.dangerContainer, borderRadius: BorderRadius.circular(20)),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(message, style: TextStyle(fontSize: 14, color: t.onDangerContainer)),
        const SizedBox(height: 10),
        Wrap(spacing: 8, runSpacing: 8, children: [
          if (needsLogIn(message)) FilledButton(onPressed: () => _logIn(context), child: const Text('Log in')),
          FilledButton.tonal(onPressed: onRetry, child: const Text('Try again')),
        ]),
      ]),
    );
  }
}

/// Rows in one card: an icon, a label, and a caret or [trailing].
class _Rows extends StatelessWidget {
  const _Rows(this.rows);
  final List<_Row> rows;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Material(
      color: t.surface,
      borderRadius: BorderRadius.circular(20),
      clipBehavior: Clip.antiAlias,
      child: Column(children: [
        for (final (i, r) in rows.indexed) ...[
          if (i > 0) Divider(height: 1, indent: 56, color: t.border),
          ListTile(
            minTileHeight: 56,
            leading: AppIcon(r.icon, size: 22, color: t.primary),
            title: Text(r.label, style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
            subtitle: r.subtitle == null ? null : Text(r.subtitle!, style: TextStyle(fontSize: 13, color: t.muted)),
            trailing: r.trailing ?? AppIcon(Ic.caretRight, size: 18, color: t.muted),
            onTap: r.onTap,
            onLongPress: r.onLongPress,
          ),
        ],
      ]),
    );
  }
}

class _Row {
  const _Row(this.icon, this.label, this.onTap, {this.subtitle, this.trailing, this.onLongPress});
  final String icon, label;
  final VoidCallback onTap;
  final String? subtitle;
  final Widget? trailing;
  final VoidCallback? onLongPress;
}

class ListsPage extends StatelessWidget {
  const ListsPage({super.key, required this.onSearchCollections});

  /// Opens Find in its Lists mode.
  final VoidCallback onSearchCollections;

  Future<void> _newGroup(BuildContext context) async {
    final app = AppScope.of(context);
    final name = await askGroupName(context);
    if (name == null) return;
    final id = await createGroup(name: name);
    await app.refreshBooks();
    if (context.mounted) openGroup(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final user = app.ao3User;
    // Bookmarks, Marked for later, History and Subscriptions; empty when logged out.
    final mine = user.isEmpty ? const <ListLink>[] : listsApi.myLists();
    _Row? mineRow(String kind, String icon) => switch (mine.where((l) => l.kind == kind).firstOrNull) {
          final l? => _Row(icon, kind, () => openList(context, l.url, kind, ao3Site, name: kind, personal: true)),
          null => null,
        };
    void push(Widget page) => Navigator.push(context, MaterialPageRoute(builder: (_) => page));
    final side = ((MediaQuery.sizeOf(context).width - 840) / 2).clamp(20.0, double.infinity);
    return ListView(
      padding: EdgeInsets.fromLTRB(side, 16, side, 32),
      children: [
        const LargeTitle('Lists'),
        const SectionHeading('Your AO3'),
        if (mine.isEmpty)
          Container(
            padding: const EdgeInsets.all(20),
            decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text('Log in to AO3 to see your bookmarks, history and subscriptions here.', style: TextStyle(fontSize: 15, color: t.text)),
              const SizedBox(height: 12),
              FilledButton(onPressed: () => _logIn(context), child: const Text('Log in')),
            ]),
          )
        else
          _Rows([
            ?mineRow('Bookmarks', Ic.bookmark),
            ?mineRow('Marked for later', Ic.clock),
            ?mineRow('History', Ic.history),
            if (mine.where((l) => l.kind == 'Subscriptions').firstOrNull case final l?)
              _Row(Ic.bell, 'Subscriptions', () => push(_SubscriptionsPage(user: user, url: l.url))),
            _Row(Ic.folder, 'Collections', () => push(UserListsPage(user: user, kind: UserListKind.collections))),
            _Row(Ic.list, 'Series', () => push(UserListsPage(user: user, kind: UserListKind.series))),
            _Row(Ic.user, 'Your profile', () => push(AuthorPage(site: ao3Site, author: user))),
          ]),
        Row(children: [
          const Expanded(child: SectionHeading('Your groups')),
          Padding(
            padding: const EdgeInsets.only(top: 12),
            child: TextButton.icon(onPressed: () => _newGroup(context), icon: AppIcon(Ic.plus, size: 18, color: t.primary), label: const Text('New group')),
          ),
        ]),
        if (app.groups.isEmpty)
          Text('Groups are your own shelves. Put a story in as many as you like.', style: TextStyle(fontSize: 14, color: t.muted))
        else
          _Rows([
            for (final g in app.groups)
              _Row(
                Ic.folder,
                g.name,
                () => openGroup(context, g.id),
                subtitle: '${g.books.length} ${g.books.length == 1 ? 'story' : 'stories'}',
                onLongPress: () => manageGroup(context, g),
                trailing: IconButton(tooltip: 'Options for ${g.name}', onPressed: () => manageGroup(context, g), icon: AppIcon(Ic.more, size: 20, color: t.muted)),
              ),
          ]),
        const SectionHeading('More lists'),
        _Rows([_Row(Ic.search, 'Search AO3 collections', onSearchCollections)]),
        Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Text('Have a link to a collection, series or bookmarks page? Paste it in Find stories to open it here.', style: TextStyle(fontSize: 13, color: t.muted)),
        ),
      ],
    );
  }
}

/// A group's stories in the Library's group view; Back returns to where it was opened.
void openGroup(BuildContext context, int id) => Navigator.push(context, MaterialPageRoute(builder: (_) => LibraryPage(group: id)));

/// Subscriptions in three parts: stories, series and authors.
class _SubscriptionsPage extends StatelessWidget {
  const _SubscriptionsPage({required this.user, required this.url});
  final String user, url;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    void push(Widget page) => Navigator.push(context, MaterialPageRoute(builder: (_) => page));
    final side = ((MediaQuery.sizeOf(context).width - 840) / 2).clamp(20.0, double.infinity);
    return Scaffold(
      appBar: AppBar(leading: IconButton(tooltip: 'Back', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.arrowLeft, color: t.text))),
      body: ListView(padding: EdgeInsets.fromLTRB(side, 0, side, 32), children: [
        const LargeTitle('Subscriptions'),
        const SizedBox(height: 16),
        _Rows([
          _Row(Ic.bookOpen, 'Stories', () => openList(context, url, 'Subscriptions', ao3Site, name: 'Subscriptions', personal: true)),
          _Row(Ic.list, 'Series', () => push(UserListsPage(user: user, kind: UserListKind.subscribedSeries))),
          _Row(Ic.user, 'Authors', () => push(UserListsPage(user: user, kind: UserListKind.subscribedAuthors))),
        ]),
      ]),
    );
  }
}

/// The user's series or collections, or the series or authors they subscribe to.
class UserListsPage extends StatefulWidget {
  const UserListsPage({super.key, required this.user, required this.kind});
  final String user;
  final UserListKind kind;

  @override
  State<UserListsPage> createState() => _UserListsPageState();
}

class _UserListsPageState extends State<UserListsPage> {
  final _hits = <ListHit>[];
  int? _next = 1; // the page Load more asks; null at the end
  bool _loading = false;
  String? _error;

  /// Subscriptions are asked fresh each time, so they can be refreshed; the rest AO3 keeps a while.
  bool get _personal => widget.kind == UserListKind.subscribedSeries || widget.kind == UserListKind.subscribedAuthors;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load({bool refresh = false}) async {
    setState(() {
      _loading = true;
      _error = null;
      if (refresh) {
        _hits.clear();
        _next = 1;
      }
    });
    try {
      final found = await listsApi.userLists(widget.user, widget.kind, _next ?? 1);
      _hits.addAll(found.lists);
      _next = found.nextPage;
    } catch (e) {
      _error = errorText(e);
    }
    if (mounted) setState(() => _loading = false);
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final (title, empty) = switch (widget.kind) {
      UserListKind.series => ('Series', "You haven't made any series yet."),
      UserListKind.collections => ('Collections', "You don't run any collections with works in them yet."),
      UserListKind.subscribedSeries => ('Subscribed series', "You don't subscribe to any series yet."),
      UserListKind.subscribedAuthors => ('Subscribed authors', "You don't subscribe to any authors yet."),
    };
    final side = ((MediaQuery.sizeOf(context).width - 840) / 2).clamp(20.0, double.infinity);
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(tooltip: 'Back', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.arrowLeft, color: t.text)),
        actions: [
          if (_personal) IconButton(tooltip: 'Refresh', onPressed: _loading ? null : () => _load(refresh: true), icon: AppIcon(Ic.refresh, color: t.text)),
        ],
      ),
      body: ListView(padding: EdgeInsets.fromLTRB(side, 0, side, 32), children: [
        LargeTitle(title),
        const SizedBox(height: 4),
        for (final h in _hits) Padding(padding: const EdgeInsets.only(top: 8), child: ListHitCard(hit: h)),
        if (_error case final msg?)
          LoadError(msg, onRetry: _load)
        else if (_loading)
          const Padding(padding: EdgeInsets.symmetric(vertical: 24), child: Center(child: CircularProgressIndicator()))
        else if (_hits.isEmpty)
          Padding(padding: const EdgeInsets.only(top: 16), child: Text(empty, style: TextStyle(fontSize: 14, color: t.muted)))
        else if (_next != null)
          Padding(padding: const EdgeInsets.only(top: 12), child: OutlinedButton(onPressed: _load, child: const Text('Load more'))),
      ]),
    );
  }
}
