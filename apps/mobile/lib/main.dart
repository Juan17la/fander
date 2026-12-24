
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'app_state.dart';
import 'media.dart';
import 'share.dart';
import 'pages/activity.dart';
import 'pages/find.dart';
import 'pages/library.dart';
import 'pages/lists.dart';
import 'pages/lists_sample.dart';
import 'pages/onboarding.dart';
import 'pages/settings.dart';
import 'pages/stats.dart';
import 'src/rust/api/fander.dart';
import 'src/rust/frb_generated.dart';
import 'theme.dart';
import 'update_check.dart';
import 'widgets.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  await openLibrary(dataDir: (await getApplicationSupportDirectory()).path);
  await initMedia();
  await initShare();
  final state = await AppState.load();
  if (sampleAo3) {
    listsApi = SampleListsApi();
    state.ao3 = true;
    state.ao3User = sampleUser;
  }
  runApp(FanderApp(state: state));
}

/// The bottom bar's and rail's destinations: icon, selected icon, label.
const shellTabs = [
  (Ic.books, Ic.booksFill, 'Library'),
  (Ic.search, Ic.search, 'Find'),
  (Ic.lists, Ic.listsFill, 'Lists'),
  (Ic.pulse, Ic.pulse, 'Activity'),
  (Ic.gear, Ic.gearFill, 'Settings'),
];
const _activityTab = 3;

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

/// Bottom navigation on phones; on tablets (600dp and wider) a side rail that opens into the
/// labelled drawer, like the desktop sidebar.
class Shell extends StatefulWidget {
  const Shell({super.key, this.initialTab = 0});
  final int initialTab;

  @override
  State<Shell> createState() => ShellState();
}

class ShellState extends State<Shell> {
  late int _tab = widget.initialTab;
  bool _railOpen = false;
  final _find = GlobalKey<FindPageState>();
  late final AppLifecycleListener _resume;

  @override
  void initState() {
    super.initState();
    incomingLink.addListener(_openSharedLink);
    // A link shared before the shell existed (app launched by the share, or during onboarding).
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _openSharedLink();
      showRewindIfDue(context); // every January, last year's Rewind, once
      checkForUpdate();
    });
    // Back in the app after a while: look again (at most every 12 hours).
    _resume = AppLifecycleListener(onResume: checkForUpdate);
  }

  @override
  void dispose() {
    _resume.dispose();
    incomingLink.removeListener(_openSharedLink);
    super.dispose();
  }

  /// A link shared from another app: close whatever is open and look it up in Find.
  void _openSharedLink() {
    final url = incomingLink.value;
    if (url == null || !mounted) return;
    incomingLink.value = null;
    Navigator.of(context).popUntil((r) => r.isFirst);
    goTo(1);
    _find.currentState?.lookUpShared(url);
  }

  /// Lets pages switch tabs (e.g. "Add a story" from an empty library goes to Find).
  void goTo(int tab) => setState(() => _tab = tab);

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final running = AppScope.of(context).jobs.where((j) => j.running).length;
    NavigationDestination dest(String icon, String selected, String label, {int count = 0}) => NavigationDestination(
      icon: Badge(
        isLabelVisible: count > 0,
        label: Text('$count'),
        child: AppIcon(icon, color: t.muted),
      ),
      selectedIcon: Badge(
        isLabelVisible: count > 0,
        label: Text('$count'),
        child: AppIcon(selected, color: t.onSecondaryContainer),
      ),
      label: label,
    );
    const pages = shellTabs;
    final wide = MediaQuery.sizeOf(context).width >= 600;
    Widget badged(int i, Widget icon) => Badge(isLabelVisible: i == _activityTab && running > 0, label: Text('$running'), child: icon);
    final body = IndexedStack(
      index: _tab,
      children: [
        LibraryPage(onAddStory: () => goTo(1)),
        FindPage(key: _find),
        ListsPage(onSearchCollections: () {
          goTo(1);
          _find.currentState?.showLists();
        }),
        ActivityPage(onAddStory: () => goTo(1)),
        const SettingsPage(),
      ],
    );
    // Back from another tab returns to Library instead of leaving the app.
    return PopScope(
      canPop: _tab == 0,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop && _tab != 0) goTo(0);
      },
      child: Scaffold(
        body: SafeArea(
          bottom: false,
          child: !wide
              ? body
              : Row(
                  children: [
                    // Scrolls on short screens (landscape phones) instead of overflowing.
                    LayoutBuilder(
                      builder: (context, c) => SingleChildScrollView(
                        child: ConstrainedBox(
                          constraints: BoxConstraints(minHeight: c.maxHeight),
                          child: IntrinsicHeight(
                            child: NavigationRail(
                              extended: _railOpen,
                              selectedIndex: _tab,
                              onDestinationSelected: goTo,
                              labelType: _railOpen ? NavigationRailLabelType.none : NavigationRailLabelType.all,
                              leading: IconButton(
                                tooltip: _railOpen ? 'Collapse menu' : 'Expand menu',
                                onPressed: () => setState(() => _railOpen = !_railOpen),
                                icon: AppIcon(_railOpen ? Ic.caretLeft : Ic.caretRight, color: t.muted),
                              ),
                              destinations: [
                                for (final (i, (icon, selected, label)) in pages.indexed)
                                  NavigationRailDestination(
                                    icon: badged(i, AppIcon(icon, color: t.muted)),
                                    selectedIcon: badged(i, AppIcon(selected, color: t.onSecondaryContainer)),
                                    label: Text(label),
                                  ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                    Expanded(child: body),
                  ],
                ),
        ),
        bottomNavigationBar: wide
            ? null
            : NavigationBar(
                selectedIndex: _tab,
                onDestinationSelected: goTo,
                destinations: [for (final (i, (icon, selected, label)) in pages.indexed) dest(icon, selected, label, count: i == _activityTab ? running : 0)],
              ),
      ),
    );
  }
}
