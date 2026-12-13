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

class AppState extends ChangeNotifier {
  AppState(this.prefs, this.books);

  Prefs prefs;
  List<rust.BookEntry> books;

  static Future<AppState> load() async {
    final s = AppState(await Prefs.load(), await rust.listBooks());
    s.ao3 = ((await rust.getSetting(key: 'ao3_cookie')) ?? '').trim().isNotEmpty;
    s.ao3User = (await rust.getSetting(key: 'ao3_user')) ?? '';
    return s;
  }

  /// An AO3 session is kept, and whose ('' for a session pasted by hand).
  bool ao3 = false;
  String ao3User = '';

  void setAo3(bool loggedIn, [String user = '']) {
    ao3 = loggedIn;
    ao3User = user;
    notifyListeners();
  }

  Future<void> refreshBooks() async {
    books = await rust.listBooks();
    notifyListeners();
  }

  /// Newest first; finished ones stay until dismissed.
  final jobs = <Job>[];

  bool isDownloading(String url) => jobs.any((j) => j.running && j.url == url);

  /// Downloads (or re-downloads) a story in the background; several run at once.
  /// [found] skips the second lookup when the story was already looked up.
  Future<void> startDownload(String url, String title, {rust.Lookup? found}) async {
    if (isDownloading(url)) return;
    final job = Job(url, title, books.any((b) => b.sourceUrl == url));
    jobs
      ..removeWhere((j) => j.url == url)
      ..insert(0, job);
    notifyListeners();
    try {
      job.doneId = await (found?.download() ?? rust.addFromUrl(url: url));
      messenger.currentState?.showSnackBar(SnackBar(content: Text(job.update ? 'Updated "$title".' : '"$title" is in your library.')));
    } catch (e) {
      job.error = errorText(e);
      messenger.currentState?.showSnackBar(SnackBar(content: Text('"$title" failed.')));
    }
    await refreshBooks();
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
