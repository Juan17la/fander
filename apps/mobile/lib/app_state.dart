// App-wide state: preferences and the library list, shared through AppScope.
// shortcut: plain ChangeNotifier + InheritedNotifier; move to a state package only if screens outgrow it.

import 'package:material_ui/material_ui.dart';

import 'src/rust/api/fander.dart' as rust;
import 'theme.dart';
import 'widgets.dart';

/// Shows snackbars from outside a page (background downloads finishing).
final messenger = GlobalKey<ScaffoldMessengerState>();

/// A background download or update (desktop's Activity job).
class Job {
  Job(this.url, this.title, this.update);
  final String url, title;
  final bool update; // re-download of a story already in the library
  int? doneId;
  String? error;
  bool get running => doneId == null && error == null;
}

/// A whole list being downloaded into its group, one story at a time.
class ListDownload {
  ListDownload(this.url, this.name, this.total);
  final String url, name;
  int total, done = 0, failed = 0;
  bool stopping = false, finished = false;
  String? error;

  /// "3 of 40", or "3 so far" when the site doesn't say how many the list has.
  String get progress => total > 0 ? '$done of $total' : '$done so far';
}

class AppState extends ChangeNotifier {
  AppState(this.prefs, this.books, this.groups);

  Prefs prefs;
  List<rust.BookEntry> books;
  List<rust.GroupEntry> groups;

  static Future<AppState> load() async {
    final s = AppState(await Prefs.load(), await rust.listBooks(), await rust.listGroups());
    s.ao3 = ((await rust.getSetting(key: 'ao3_cookie')) ?? '').trim().isNotEmpty;
    s.ao3User = (await rust.getSetting(key: 'ao3_user')) ?? '';
    s.libraryList = await rust.getSetting(key: 'library_view') == 'list';
    s.librarySort = (await rust.getSetting(key: 'library_sort')) ?? '';
    return s;
  }

  /// The Library and its groups as wide rows instead of the cover grid (remembered).
  bool libraryList = false;

  void setLibraryList(bool list) {
    libraryList = list;
    notifyListeners();
    rust.setSetting(key: 'library_view', value: list ? 'list' : 'gallery');
  }

  /// The order of the Library and its groups, a value of `shelfSorts` (remembered).
  String librarySort = '';

  void setLibrarySort(String sort) {
    librarySort = sort;
    notifyListeners();
    rust.setSetting(key: 'library_sort', value: sort);
  }

  /// An AO3 session is kept, and whose ('' for a session pasted by hand).
  bool ao3 = false;
  String ao3User = '';

  void setAo3(bool loggedIn, [String user = '']) {
    ao3 = loggedIn;
    ao3User = user;
    notifyListeners();
  }

  /// Books and groups (deleting a book takes it out of its groups).
  Future<void> refreshBooks() async {
    books = await rust.listBooks();
    groups = await rust.listGroups();
    notifyListeners();
  }

  /// The list download running or last finished (one at a time).
  ListDownload? listJob;

  /// Stops the list download after the story in hand; what is downloaded stays.
  void stopList() {
    listJob?.stopping = true;
    notifyListeners();
  }

  /// Downloads every story of a list into its own group, one at a time with a pause between
  /// stories so AO3 and Wattpad don't start refusing. Pages are fetched as it goes; stories
  /// already in the library are only added to the group, never downloaded again.
  Future<void> downloadList(String url, String name, String site, int total) async {
    if (listJob case final j? when !j.finished) return;
    final job = listJob = ListDownload(url, name, total);
    notifyListeners();
    final pause = Duration(seconds: site == 'Wattpad' ? 1 : 3);
    try {
      final group = await rust.createGroup(name: name, sourceUrl: url);
      await refreshBooks();
      for (var page = 1; !job.stopping; page++) {
        final found = await rust.listWorks(url: url, page: page);
        if (found.total > job.total) job.total = found.total;
        for (final w in found.works) {
          if (job.stopping) break;
          var id = w.existingId ?? books.where((b) => b.sourceUrl == w.url).firstOrNull?.id;
          if (id == null) {
            await startDownload(w.url, w.title, quiet: true);
            id = jobs.where((j) => j.url == w.url).firstOrNull?.doneId;
            if (id == null) job.failed++;
            await Future.delayed(pause);
          }
          if (id != null) await rust.addToGroup(group: group, book: id);
          job.done++;
          notifyListeners();
        }
        if (!found.hasMore) break;
        await Future.delayed(pause);
      }
    } catch (e) {
      job.error = errorText(e);
    }
    job.finished = true;
    await refreshBooks();
    final got = job.done - job.failed;
    _say(
        job.error != null
            ? '"$name" stopped: ${job.error}'
            : '"$name": $got ${got == 1 ? 'story' : 'stories'} in its group${job.failed > 0 ? ', ${job.failed} failed (see Activity)' : ''}.',
        job.error != null || job.failed > 0 ? Tone.error : Tone.success);
  }

  void _say(String msg, Tone tone) {
    final c = messenger.currentContext;
    if (c != null) messenger.currentState?.showSnackBar(toneSnackBar(Palette.of(c), msg, tone));
  }

  /// Newest first; finished ones stay until dismissed.
  final jobs = <Job>[];

  bool isDownloading(String url) => jobs.any((j) => j.running && j.url == url);

  /// Downloads (or re-downloads) a story in the background; several run at once.
  /// [found] skips the second lookup when the story was already looked up.
  /// [quiet] skips the snack bar (a list download says once at the end).
  Future<void> startDownload(String url, String title, {rust.Lookup? found, bool quiet = false}) async {
    if (isDownloading(url)) return;
    final job = Job(url, title, books.any((b) => b.sourceUrl == url));
    jobs
      ..removeWhere((j) => j.url == url)
      ..insert(0, job);
    notifyListeners();
    final before = books.where((b) => b.sourceUrl == url).firstOrNull?.chapters;
    try {
      job.doneId = await (found?.download() ?? rust.addFromUrl(url: url));
      await refreshBooks();
      final after = books.where((b) => b.id == job.doneId).firstOrNull?.chapters;
      if (!quiet) _say(job.update ? updateMessage(title, before, after) : '"$title" is in your library.', Tone.success);
    } catch (e) {
      job.error = errorText(e);
      if (!quiet) _say('"$title" failed: ${job.error}', Tone.error);
      await refreshBooks();
    }
  }

  void dismissJobs(bool Function(Job j) test) {
    jobs.removeWhere((j) => !j.running && test(j));
    notifyListeners();
  }

  /// Voice-model download progress (0..100) while installing; null otherwise.
  int? installing;
  String? installError;

  /// One-time voice download, shared by Settings and the reader's play button. Returns true when installed.
  Future<bool> installVoices() async {
    if (rust.voiceModelInstalled()) return true;
    if (installing != null) return false;
    installing = 0;
    installError = null;
    notifyListeners();
    try {
      await for (final p in rust.installVoiceModel()) {
        if (p.total > 0) {
          installing = p.done * 100 ~/ p.total;
          notifyListeners();
        }
      }
    } catch (e) {
      installError = '$e';
    }
    installing = null;
    notifyListeners();
    return rust.voiceModelInstalled();
  }

  /// Translation model being downloaded: (language code, progress 0..100).
  (String, int)? translationInstalling;

  /// Downloads the model translating into [lang] once. Returns null on success, else the error text.
  Future<String?> installTranslation(String lang) async {
    if (rust.translationInstalled(lang: lang)) return null;
    if (translationInstalling != null) return 'A translation is still downloading';
    translationInstalling = (lang, 0);
    notifyListeners();
    String? error;
    try {
      await for (final p in rust.installTranslation(lang: lang)) {
        if (p.total > 0) {
          translationInstalling = (lang, p.done * 100 ~/ p.total);
          notifyListeners();
        }
      }
    } catch (e) {
      error = '$e';
    }
    translationInstalling = null;
    notifyListeners();
    return error;
  }

  /// Adds or removes a language (one always stays). The voice follows when it no longer fits.
  /// Returns false when [lang] is the last one.
  bool toggleLanguage(String lang) {
    final on = prefs.languages.contains(lang);
    if (on && prefs.languages.length == 1) return false;
    updatePrefs((p) {
      p.languages = on ? [...p.languages.where((l) => l != lang)] : [...p.languages, lang];
      if (!p.languages.contains(rust.voiceLanguage(voice: p.voice))) p.voice = rust.voiceFor(lang: p.languages.first, preferred: p.voice);
    });
    return true;
  }

  /// Applies a change, repaints right away, then persists.
  Future<void> updatePrefs(void Function(Prefs p) change) async {
    change(prefs);
    notifyListeners();
    await prefs.save();
  }
}

class AppScope extends InheritedNotifier<AppState> {
  const AppScope({super.key, required AppState state, required super.child}) : super(notifier: state);

  static AppState of(BuildContext context) => context.dependOnInheritedWidgetOfExactType<AppScope>()!.notifier!;
}

/// What an update brought: "2 new chapters", none, or just "Updated" when it can't tell (as desktop).
String updateMessage(String title, int? before, int? after) {
  if (before == null || after == null || after < before) return 'Updated "$title".';
  final n = after - before;
  return n == 0 ? '"$title" has no new chapters.' : '"$title": $n new ${n == 1 ? 'chapter' : 'chapters'}.';
}
