// App-wide state: preferences and the library list, shared through AppScope.
// shortcut: plain ChangeNotifier + InheritedNotifier; move to a state package only if screens outgrow it.

import 'package:material_ui/material_ui.dart';

import 'src/rust/api/fander.dart' as rust;
import 'theme.dart';

class AppState extends ChangeNotifier {
  AppState(this.prefs, this.books);

  Prefs prefs;
  List<rust.BookEntry> books;

  static Future<AppState> load() async => AppState(await Prefs.load(), await rust.listBooks());

  Future<void> refreshBooks() async {
    books = await rust.listBooks();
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
