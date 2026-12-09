import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'app_state.dart';
import 'media.dart';
import 'share.dart';
import 'pages/activity.dart';
import 'pages/add_story.dart';
import 'pages/find.dart';
import 'pages/library.dart';
import 'pages/onboarding.dart';
import 'pages/settings.dart';
import 'pages/stats.dart';
import 'src/rust/api/fander.dart';
import 'src/rust/frb_generated.dart';
import 'theme.dart';
import 'widgets.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  await openLibrary(dataDir: (await getApplicationSupportDirectory()).path);
  await initMedia();
  await initShare();
  runApp(FanderApp(state: await AppState.load()));
}

class FanderApp extends StatelessWidget {
  const FanderApp({super.key, required this.state});
  final AppState state;

  @override
  Widget build(BuildContext context) {
    return AppScope(
      state: state,
      child: ListenableBuilder(
        listenable: state,
        builder: (context, _) {
          final systemDark = MediaQuery.platformBrightnessOf(context) == Brightness.dark;
          return MaterialApp(
            title: 'Fander',
            debugShowCheckedModeBanner: false,
            scaffoldMessengerKey: messenger,
            theme: Palette.from(state.prefs, systemDark: systemDark).toThemeData(),
            // Onboarding until it's finished; then the Shell, on Add story while the library is empty.
            home: state.prefs.onboarded ? Shell(initialTab: state.books.isEmpty ? 1 : 0) : const OnboardingPage(),
          );
        },
      ),
    );
  }
}

/// Bottom navigation: the phone version of the desktop sidebar.
class Shell extends StatefulWidget {
  const Shell({super.key, this.initialTab = 0});
  final int initialTab;

  @override
  State<Shell> createState() => ShellState();
}

class ShellState extends State<Shell> {
  late int _tab = widget.initialTab;
  final _addStory = GlobalKey<AddStoryPageState>();

  @override
  void initState() {
    super.initState();
    incomingLink.addListener(_openSharedLink);
    // A link shared before the shell existed (app launched by the share, or during onboarding).
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _openSharedLink();
      showRewindIfDue(context); // every January, last year's Rewind, once
    });
  }

  @override
  void dispose() {
    incomingLink.removeListener(_openSharedLink);
    super.dispose();
  }

  /// A link shared from another app: close whatever is open and look it up in Add story.
  void _openSharedLink() {
    final url = incomingLink.value;
    if (url == null || !mounted) return;
    incomingLink.value = null;
    Navigator.of(context).popUntil((r) => r.isFirst);
    goTo(1);
    _addStory.currentState?.lookUpShared(url);
  }

  /// Lets pages switch tabs (e.g. "Add story" from an empty library).
  void goTo(int tab) => setState(() => _tab = tab);

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final running = AppScope.of(context).jobs.where((j) => j.running).length;
    NavigationDestination dest(String icon, String selected, String label, {int count = 0}) => NavigationDestination(
          icon: Badge(isLabelVisible: count > 0, label: Text('$count'), child: AppIcon(icon, color: t.muted)),
          selectedIcon: Badge(isLabelVisible: count > 0, label: Text('$count'), child: AppIcon(selected, color: t.onSecondaryContainer)),
          label: label,
        );
    return Scaffold(
      body: SafeArea(
        bottom: false,
        child: IndexedStack(index: _tab, children: [
          LibraryPage(onAddStory: () => goTo(1)),
          AddStoryPage(key: _addStory, onGoToActivity: () => goTo(3)),
          const FindPage(),
          ActivityPage(onAddStory: () => goTo(1)),
          const SettingsPage(),
        ]),
      ),
      bottomNavigationBar: NavigationBar(
        selectedIndex: _tab,
        onDestinationSelected: goTo,
        destinations: [
          dest(Ic.books, Ic.booksFill, 'Library'),
          dest(Ic.download, Ic.downloadFill, 'Add story'),
          dest(Ic.search, Ic.search, 'Find'),
          dest(Ic.pulse, Ic.pulse, 'Activity', count: running),
          dest(Ic.gear, Ic.gearFill, 'Settings'),
        ],
      ),
    );
  }
}
