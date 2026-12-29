// The AO3 account page: log in with a user name and password (sent once to AO3, never kept), or
// see who is logged in and log out. Pasting a session cookie waits under "Trouble logging in?".
// Opened from Settings and from Find's "Logged out of AO3" note; a successful log-in goes back.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../src/rust/api/fander.dart';
import '../theme.dart';
import '../widgets.dart';
import 'details.dart';

class Ao3AccountPage extends StatefulWidget {
  const Ao3AccountPage({super.key});

  @override
  State<Ao3AccountPage> createState() => _Ao3AccountPageState();
}

class _Ao3AccountPageState extends State<Ao3AccountPage> {
  // The password is sent once and cleared, never kept.
  final _login = TextEditingController(), _password = TextEditingController(), _cookie = TextEditingController();
  bool _busy = false, _showPassword = false;

  /// Why the last try failed, shown in the form.
  String? _error;

  @override
  void dispose() {
    for (final c in [_login, _password, _cookie]) {
      c.dispose();
    }
    super.dispose();
  }

  /// Says `text` on the page underneath, then goes back to it.
  void _done(String text) {
    final messenger = ScaffoldMessenger.of(context);
    Navigator.pop(context);
    messenger.showSnackBar(SnackBar(content: Text(text)));
  }

  Future<void> _logIn() async {
    final login = _login.text.trim(), password = _password.text;
    if (login.isEmpty || password.isEmpty) return setState(() => _error = 'Type your AO3 user name and password.');
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final user = await logInAo3(login: login, password: password);
      _password.clear();
      forgetAo3Session();
      if (!mounted) return;
      AppScope.of(context).setAo3(true, user);
      _done('Logged in to AO3 as $user.');
    } catch (e) {
      if (mounted) setState(() => _error = errorText(e));
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _logOut() async {
    await logOutAo3();
    forgetAo3Session();
    if (!mounted) return;
    AppScope.of(context).setAo3(false);
    ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Logged out of AO3.')));
  }

  Future<void> _saveCookie() async {
    final text = _cookie.text.trim();
    if (text.isEmpty) return;
    // Accept a bare value or a full "name=value" cookie string.
    final cookie = text.contains('=') ? text : '_otwarchive_session=$text';
    await setSetting(key: 'ao3_cookie', value: cookie);
    // A pasted session belongs to no name Fander knows.
    await setSetting(key: 'ao3_user', value: '');
    forgetAo3Session();
    if (!mounted) return;
    AppScope.of(context).setAo3(true);
    _cookie.clear();
    _done('AO3 session saved.');
  }

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    final side = ((MediaQuery.sizeOf(context).width - 600) / 2).clamp(20.0, double.infinity);
    Widget label(String text) => Padding(
          padding: const EdgeInsets.only(top: 16, bottom: 6),
          child: Text(text, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.muted)),
        );
    Widget card(List<Widget> children) => Container(
          padding: const EdgeInsets.all(20),
          decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(t.r(24))),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: children),
        );
    final muted = TextStyle(fontSize: 14, height: 1.5, color: t.muted);

    return Scaffold(
      appBar: AppBar(leading: IconButton(tooltip: 'Back', onPressed: () => Navigator.pop(context), icon: AppIcon(Ic.arrowLeft, color: t.text))),
      body: ListView(
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
        padding: EdgeInsets.fromLTRB(side, 0, side, 32),
        children: [
          const LargeTitle('AO3 account'),
          const SizedBox(height: 6),
          Text(app.ao3 ? "You're logged in, so Fander also finds AO3 works that are for members only." : 'Log in and Fander also finds AO3 works that are for members only.', style: muted),
          const SizedBox(height: 20),
          if (app.ao3)
            card([
              Row(children: [
                CircleAvatar(
                  radius: 24,
                  backgroundColor: t.primaryContainer,
                  child: AppIcon(Ic.user, size: 24, color: t.onPrimaryContainer),
                ),
                const SizedBox(width: 14),
                Expanded(
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Text(app.ao3User.isEmpty ? 'Using a pasted session' : app.ao3User, style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold, color: t.text)),
                    Text('Logged in on this phone', style: TextStyle(fontSize: 13, color: t.muted)),
                  ]),
                ),
              ]),
              const SizedBox(height: 16),
              OutlinedButton(onPressed: _logOut, child: const Text('Log out')),
            ])
          else ...[
            card([
              AutofillGroup(
                child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
                  Text('Log in', style: TextStyle(fontSize: 20, fontWeight: FontWeight.bold, color: t.text)),
                  label('User name or email'),
                  TextField(
                    controller: _login,
                    autocorrect: false,
                    autofillHints: const [AutofillHints.username],
                    textInputAction: TextInputAction.next,
                    onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
                  ),
                  label('Password'),
                  TextField(
                    controller: _password,
                    obscureText: !_showPassword,
                    autocorrect: false,
                    enableSuggestions: false,
                    autofillHints: const [AutofillHints.password],
                    onSubmitted: (_) => _logIn(),
                    onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
                    decoration: InputDecoration(
                      suffixIcon: IconButton(
                        tooltip: _showPassword ? 'Hide password' : 'Show password',
                        isSelected: _showPassword,
                        onPressed: () => setState(() => _showPassword = !_showPassword),
                        icon: AppIcon(Ic.eye, size: 20, color: _showPassword ? t.primary : t.muted),
                      ),
                    ),
                  ),
                ]),
              ),
              if (_error case final error?)
                Container(
                  margin: const EdgeInsets.only(top: 12),
                  padding: const EdgeInsets.all(12),
                  decoration: BoxDecoration(color: t.dangerContainer, borderRadius: BorderRadius.circular(t.r(12))),
                  child: Text(error, style: TextStyle(fontSize: 13, color: t.onDangerContainer)),
                ),
              const SizedBox(height: 20),
              SizedBox(
                height: 48,
                child: FilledButton(
                  onPressed: _busy ? null : _logIn,
                  child: _busy
                      ? Row(mainAxisSize: MainAxisSize.min, children: [
                          SizedBox.square(dimension: 18, child: CircularProgressIndicator(strokeWidth: 2, color: t.muted)),
                          const SizedBox(width: 10),
                          const Text('Logging in…'),
                        ])
                      : const Text('Log in'),
                ),
              ),
              const SizedBox(height: 14),
              Text("Your password goes only to AO3 and isn't kept. The session stays on this phone until you log out.", style: TextStyle(fontSize: 13, height: 1.5, color: t.muted)),
            ]),
            const SizedBox(height: 8),
            ExpansionTile(
              tilePadding: const EdgeInsets.symmetric(horizontal: 4),
              shape: const Border(),
              collapsedShape: const Border(),
              title: Text('Trouble logging in?', style: TextStyle(fontWeight: FontWeight.w600, color: t.text)),
              // Phosphor's caret instead of Material's arrow.
              trailing: RotatedBox(quarterTurns: 1, child: AppIcon(Ic.caretRight, size: 18, color: t.muted)),
              expandedCrossAxisAlignment: CrossAxisAlignment.stretch,
              childrenPadding: const EdgeInsets.fromLTRB(4, 0, 4, 8),
              children: [
                Text(
                  'Log in to archiveofourown.org in a browser, copy the value of its _otwarchive_session cookie and paste it here. '
                  'It is stored only on this phone.',
                  style: muted,
                ),
                const SizedBox(height: 12),
                Row(children: [
                  Expanded(
                    child: TextField(
                      controller: _cookie,
                      obscureText: true,
                      autocorrect: false,
                      enableSuggestions: false,
                      decoration: const InputDecoration(hintText: '_otwarchive_session value', isDense: true),
                      onSubmitted: (_) => _saveCookie(),
                      onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
                    ),
                  ),
                  const SizedBox(width: 8),
                  FilledButton.tonal(onPressed: _saveCookie, child: const Text('Save')),
                ]),
              ],
            ),
          ],
        ],
      ),
    );
  }
}
