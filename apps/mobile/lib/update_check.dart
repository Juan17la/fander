// Is a newer Fander out on GitHub? Shared by the start-up check, coming back to the app, and
// Settings > About.

import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:package_info_plus/package_info_plus.dart';

import 'app_state.dart';
import 'share.dart';

DateTime? _lastCheck;

/// Offers the newest GitHub release when it is newer than this build. Automatic checks run at
/// most every 12 hours and only speak up when there is one; `manual` always answers.
Future<void> checkForUpdate({bool manual = false}) async {
  final now = DateTime.now();
  if (!manual && _lastCheck != null && now.difference(_lastCheck!) < const Duration(hours: 12)) return;
  _lastCheck = now;
  void say(String msg, {SnackBarAction? action}) => messenger.currentState
      ?.showSnackBar(SnackBar(content: Text(msg), duration: Duration(seconds: action == null ? 4 : 12), action: action));
  try {
    final client = HttpClient()..connectionTimeout = const Duration(seconds: 15);
    final req = await client.getUrl(Uri.parse('https://api.github.com/repos/Juan17la/fander/releases/latest'));
    req.headers.set('User-Agent', 'fander-update-check');
    final json = jsonDecode(await (await req.close()).transform(utf8.decoder).join()) as Map<String, dynamic>;
    client.close();
    final latest = (json['tag_name'] as String).replaceFirst('v', '');
    final current = (await PackageInfo.fromPlatform()).version;
    if (isNewer(latest, current)) {
      say('Fander $latest is out', action: SnackBarAction(label: 'Update', onPressed: () => openInBrowser(json['html_url'] as String)));
    } else if (manual) {
      say('You have the latest version ($current).');
    }
  } catch (_) {
    if (manual) say("Couldn't check for updates. Check your connection and try again.");
  }
}

/// Dotted numeric versions; a pre-release suffix ("-beta") is ignored (as core `is_newer`).
bool isNewer(String latest, String current) {
  List<int> nums(String v) => v.split(RegExp(r'[.\-+]')).map(int.tryParse).takeWhile((n) => n != null).cast<int>().toList();
  final (a, b) = (nums(latest), nums(current));
  for (var i = 0; i < a.length || i < b.length; i++) {
    final (x, y) = (i < a.length ? a[i] : 0, i < b.length ? b[i] : 0);
    if (x != y) return x > y;
  }
  return false;
}
