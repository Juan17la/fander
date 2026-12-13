import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:package_info_plus/package_info_plus.dart';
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
  final _addStory = GlobalKey<AddStoryPageState>();

  @override
  void initState() {
    super.initState();
    incomingLink.addListener(_openSharedLink);
    // A link shared before the shell existed (app launched by the share, or during onboarding).
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _openSharedLink();
      showRewindIfDue(context); // every January, last year's Rewind, once
      _checkForUpdate();
    });
  }

  /// Offers the newest GitHub release when it is newer than this build; silent when offline.
  Future<void> _checkForUpdate() async {
    try {
      final client = HttpClient()..connectionTimeout = const Duration(seconds: 15);
      final req = await client.getUrl(Uri.parse('https://api.github.com/repos/Juan17la/fander/releases/latest'));
      req.headers.set('User-Agent', 'fander-update-check');
      final json = jsonDecode(await (await req.close()).transform(utf8.decoder).join()) as Map<String, dynamic>;
      client.close();
      List<int> nums(String v) => v.split(RegExp(r'[.\-+]')).map(int.tryParse).takeWhile((n) => n != null).cast<int>().toList();
      final latest = (json['tag_name'] as String).replaceFirst('v', '');
      final current = (await PackageInfo.fromPlatform()).version;
      final (a, b) = (nums(latest), nums(current));
      var newer = false;
      for (var i = 0; i < a.length || i < b.length; i++) {
        final (x, y) = (i < a.length ? a[i] : 0, i < b.length ? b[i] : 0);
        if (x != y) {
          newer = x > y;
          break;
        }
      }
      if (!newer || !mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('Fander $latest is out'),
          duration: const Duration(seconds: 12),
          action: SnackBarAction(label: 'Update', onPressed: () => openInBrowser(json['html_url'] as String)),
        ),
      );
    } catch (_) {}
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
    const pages = [
      (Ic.books, Ic.booksFill, 'Library'),
      (Ic.download, Ic.downloadFill, 'Add story'),
      (Ic.search, Ic.search, 'Find'),
      (Ic.pulse, Ic.pulse, 'Activity'),
      (Ic.gear, Ic.gearFill, 'Settings'),
    ];
    final wide = MediaQuery.sizeOf(context).width >= 600;
    Widget badged(int i, Widget icon) => Badge(isLabelVisible: i == 3 && running > 0, label: Text('$running'), child: icon);
    final body = IndexedStack(
      index: _tab,
      children: [
        LibraryPage(onAddStory: () => goTo(1)),
        AddStoryPage(key: _addStory, onGoToActivity: () => goTo(3)),
        const FindPage(),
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
                destinations: [for (final (i, (icon, selected, label)) in pages.indexed) dest(icon, selected, label, count: i == 3 ? running : 0)],
              ),
      ),
    );
  }
}
