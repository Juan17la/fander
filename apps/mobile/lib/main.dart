// Phase 1 proof screen (throwaway): proves fander-core works on Android end to end.
// shortcut: no design system or navigation yet; Phase 2 replaces this file with the real pages.

import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'src/rust/api/fander.dart';
import 'src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  await openLibrary(dataDir: (await getApplicationSupportDirectory()).path);
  runApp(const MaterialApp(home: ProofPage()));
}

class ProofPage extends StatefulWidget {
  const ProofPage({super.key});

  @override
  State<ProofPage> createState() => _ProofPageState();
}

class _ProofPageState extends State<ProofPage> {
  final _url = TextEditingController();
  List<BookEntry> _books = [];
  String _status = '';
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    _refresh();
  }

  Future<void> _refresh() async {
    final books = await listBooks();
    setState(() => _books = books);
  }

  Future<void> _run(String label, Future<void> Function() job) async {
    setState(() {
      _busy = true;
      _status = label;
    });
    try {
      await job();
      setState(() => _status = '$label: done');
    } catch (e) {
      setState(() => _status = '$label failed: $e');
    } finally {
      setState(() => _busy = false);
    }
  }

  Future<void> _download() => _run('Downloading', () async {
        await addFromUrl(url: _url.text.trim());
        await _refresh();
      });

  Future<void> _installVoices() => _run('Voice download', () async {
        await for (final p in installVoiceModel()) {
          if (p.total > 0) {
            setState(() => _status = 'Voice download: ${p.done * 100 ~/ p.total}%');
          }
        }
      });

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Fander · core check')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          TextField(controller: _url, decoration: const InputDecoration(labelText: 'AO3 / FFN link')),
          const SizedBox(height: 8),
          Wrap(spacing: 8, children: [
            FilledButton(onPressed: _busy ? null : _download, child: const Text('Download')),
            OutlinedButton(
              onPressed: _busy || voiceModelInstalled() ? null : _installVoices,
              child: Text(voiceModelInstalled() ? 'Voices installed' : 'Install voices'),
            ),
          ]),
          const SizedBox(height: 8),
          Text(_status),
          const Divider(),
          for (final b in _books)
            ListTile(
              title: Text(b.title),
              subtitle: Text('${b.author} · ${b.chapters} ch · ${b.site}'),
              onTap: () => Navigator.push(context, MaterialPageRoute(builder: (_) => ProofReader(entry: b))),
            ),
        ],
      ),
    );
  }
}

class ProofReader extends StatefulWidget {
  const ProofReader({super.key, required this.entry});
  final BookEntry entry;

  @override
  State<ProofReader> createState() => _ProofReaderState();
}

class _ProofReaderState extends State<ProofReader> {
  List<BlockView> _blocks = [];
  String? _error;
  int? _playing;
  Timer? _poll;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final book = await openBook(path: widget.entry.path);
      final blocks = await book.chapter(index: widget.entry.chapter);
      setState(() => _blocks = blocks);
      if (voiceModelInstalled()) await warmUp(voice: 3);
    } catch (e) {
      setState(() => _error = '$e');
    }
  }

  // Speaks the tapped paragraph sentence by sentence; polls the narrator like the desktop does.
  Future<void> _speakFrom(BlockView b) async {
    final items = [for (final s in b.sentences) b.text.substring(s.start, s.end)];
    if (items.isEmpty) return;
    final job = await speak(items: items, voice: 3, speed: 1.0);
    _poll?.cancel();
    _poll = Timer.periodic(const Duration(milliseconds: 150), (_) {
      final s = speakState();
      if (s.job != job) return;
      if (s.error != null) {
        _poll?.cancel();
        setState(() => _error = s.error);
      }
      setState(() => _playing = s.playing);
      if (s.finished) _poll?.cancel();
    });
  }

  @override
  void dispose() {
    _poll?.cancel();
    stopSpeaking();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(widget.entry.title)),
      body: _error != null
          ? Padding(padding: const EdgeInsets.all(16), child: Text(_error!))
          : ListView.builder(
              padding: const EdgeInsets.all(16),
              itemCount: _blocks.length,
              itemBuilder: (_, i) => GestureDetector(
                onTap: voiceModelInstalled() ? () => _speakFrom(_blocks[i]) : null,
                child: Padding(
                  padding: const EdgeInsets.only(bottom: 12),
                  child: Text(_blocks[i].text, style: const TextStyle(fontSize: 18, height: 1.6)),
                ),
              ),
            ),
      bottomNavigationBar: _playing == null ? null : Padding(padding: const EdgeInsets.all(12), child: Text('Speaking sentence ${_playing! + 1}')),
    );
  }
}
