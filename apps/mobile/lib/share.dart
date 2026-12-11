// Story links shared to Fander from other apps (Android share sheet -> MainActivity -> here),
// and links Fander opens in the browser.

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// The latest shared link, until the shell takes it.
final incomingLink = ValueNotifier<String?>(null);

const _channel = MethodChannel('fander/share');

Future<void> initShare() async {
  _channel.setMethodCallHandler((call) async {
    if (call.method == 'shared') _receive(call.arguments as String?);
  });
  _receive(await _channel.invokeMethod<String>('initial'));
}

/// Opens a link in the phone's browser; throws a PlatformException if there is none.
Future<void> openInBrowser(String url) => _channel.invokeMethod('open', url);

void _receive(String? text) {
  final url = firstUrl(text);
  if (url != null) incomingLink.value = url;
}

/// Browsers often share "Page title https://..." or the title and link on two lines.
String? firstUrl(String? text) => RegExp(r'https?://[^\s<>"]+').firstMatch(text ?? '')?.group(0);
