// Activity: downloads and updates running in the background, then their results
// (read, retry, dismiss). Port of crates/desktop/src/pages/activity.rs.

import 'package:material_ui/material_ui.dart';

import '../app_state.dart';
import '../theme.dart';
import '../widgets.dart';
import 'reader.dart';

class ActivityPage extends StatelessWidget {
  const ActivityPage({super.key, required this.onAddStory});
  final VoidCallback onAddStory;

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    return ListView(
      padding: const EdgeInsets.fromLTRB(20, 16, 20, 32),
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            const Expanded(child: LargeTitle('Activity')),
            if (app.jobs.any((j) => !j.running)) TextButton(onPressed: () => app.dismissJobs((_) => true), child: const Text('Clear finished')),
          ],
        ),
        const SizedBox(height: 4),
        Text(
          'Downloads and updates run here in the background, several at a time. Keep adding stories while they finish.',
          style: TextStyle(fontSize: 15, color: t.muted),
        ),
        const SizedBox(height: 20),
        if (app.jobs.isEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 48),
            child: Column(
              children: [
                AppIcon(Ic.pulse, size: 40, color: t.subtle),
                const SizedBox(height: 12),
                Text('Nothing downloading right now.', style: TextStyle(color: t.muted)),
                const SizedBox(height: 16),
                FilledButton.icon(
                  onPressed: onAddStory,
                  icon: AppIcon(Ic.plus, size: 20, color: t.onPrimary),
                  label: const Text('Add a story'),
                ),
              ],
            ),
          )
        else
          JobList(app.jobs),
      ],
    );
  }
}

/// Job rows in a card; shared with Add story (running ones only).
class JobList extends StatelessWidget {
  const JobList(this.jobs, {super.key});
  final List<Job> jobs;

  @override
  Widget build(BuildContext context) {
    final app = AppScope.of(context);
    final t = Palette.of(context);
    Widget row(Job j) {
      final (lead, status, color) = switch (j) {
        Job(running: true) => (
          SizedBox.square(dimension: 22, child: CircularProgressIndicator(strokeWidth: 2.5, color: t.primary)),
          j.update ? 'Updating…' : 'Downloading…',
          t.muted,
        ),
        Job(error: final String e) => (AppIcon(Ic.warning, size: 22, color: t.onDangerContainer), e, t.onDangerContainer),
        _ => (AppIcon(Ic.checkCircle, size: 22, color: t.primary), j.update ? 'Updated' : 'In your library', t.muted),
      };
      final dismiss = IconButton(
        tooltip: 'Dismiss',
        onPressed: () => app.dismissJobs((x) => x == j),
        icon: AppIcon(Ic.x, size: 18, color: t.muted),
      );
      return Padding(
        padding: const EdgeInsets.fromLTRB(16, 10, 4, 10),
        child: Row(
          children: [
            lead,
            const SizedBox(width: 16),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    j.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontWeight: FontWeight.w600, color: t.text),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    status,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontSize: 13, color: color),
                  ),
                ],
              ),
            ),
            if (j.doneId case final id?) ...[
              TextButton(
                onPressed: () {
                  final entry = app.books.where((b) => b.id == id).firstOrNull;
                  if (entry != null) Navigator.push(context, MaterialPageRoute(builder: (_) => ReaderPage(entry: entry)));
                },
                child: const Text('Read'),
              ),
              dismiss,
            ] else if (j.error != null) ...[
              TextButton(onPressed: () => app.startDownload(j.url, j.title), child: const Text('Retry')),
              dismiss,
            ],
          ],
        ),
      );
    }

    return Container(
      padding: const EdgeInsets.symmetric(vertical: 4),
      decoration: BoxDecoration(color: t.surface, borderRadius: BorderRadius.circular(20)),
      child: Column(children: [for (final j in jobs) row(j)]),
    );
  }
}
