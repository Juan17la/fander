// Shared building blocks, mirroring crates/desktop/src/widgets.rs. Plain Material widgets
// (FilledButton, NavigationBar...) take their look from Palette.toThemeData instead.

import 'dart:math' as math;

import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

import 'cover_art.dart';
import 'src/rust/api/fander.dart';
import 'theme.dart';

/// Phosphor icon names (files in assets/icons, shared with desktop).
abstract final class Ic {
  static const arrowLeft = 'arrow-left', arrowUp = 'arrow-up', refresh = 'arrows-clockwise', bookOpen = 'book-open';
  static const books = 'books', booksFill = 'books-fill', caretLeft = 'caret-left', caretRight = 'caret-right';
  static const checkCircle = 'check-circle-fill', check = 'check', clipboard = 'clipboard-text';
  static const download = 'download-simple', downloadFill = 'download-simple-fill', mark = 'fander-mark';
  static const fileUp = 'file-arrow-up', folder = 'folder-open', gauge = 'gauge';
  static const gear = 'gear-six', gearFill = 'gear-six-fill', headphones = 'headphones', headphonesFill = 'headphones-fill', info = 'info';
  static const link = 'link-simple', list = 'list-bullets', search = 'magnifying-glass', minus = 'minus';
  static const palette = 'palette', pause = 'pause-fill', play = 'play-fill', plus = 'plus';
  static const skipBack = 'skip-back-fill', skipForward = 'skip-forward-fill', sparkle = 'sparkle-fill';
  static const speaker = 'speaker-high', stop = 'stop-fill', textAa = 'text-aa', trash = 'trash';
  static const heart = 'heart', eye = 'eye', textLeft = 'text-align-left', funnel = 'funnel-simple';
  static const heartFill = 'heart-fill', bookmark = 'bookmark-simple', bookmarkFill = 'bookmark-simple-fill', comment = 'chat-circle';
  static const pulse = 'pulse', user = 'user', warning = 'warning-circle', waveform = 'waveform', x = 'x', translate = 'translate';
  static const lists = 'stack', listsFill = 'stack-fill', clock = 'clock', clockFill = 'clock-fill', history = 'clock-counter-clockwise';
  static const bell = 'bell-simple', bellFill = 'bell-simple-fill', more = 'dots-three-vertical';
}

class AppIcon extends StatelessWidget {
  const AppIcon(this.name, {super.key, this.size = 24, this.color});
  final String name;
  final double size;

  /// Defaults to the ambient IconTheme color, so it works inside buttons and nav bars.
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final c = color ?? IconTheme.of(context).color ?? Palette.of(context).text;
    return SvgPicture.asset('assets/icons/$name.svg', width: size, height: size, colorFilter: ColorFilter.mode(c, BlendMode.srcIn));
  }
}

/// What a message means, which sets its color: red errors, green done, amber "check this", neutral info.
enum Tone { info, success, warn, error }

/// A snack bar in [tone]'s colors, with its icon (port of the desktop toast).
SnackBar toneSnackBar(Palette t, String msg, Tone tone) {
  final (bg, fg, icon) = switch (tone) {
    Tone.info => (t.text, t.bg, Ic.info),
    Tone.success => (t.successContainer, t.onSuccessContainer, Ic.checkCircle),
    Tone.warn => (t.warningContainer, t.onWarningContainer, Ic.warning),
    Tone.error => (t.dangerContainer, t.onDangerContainer, Ic.warning),
  };
  return SnackBar(
    backgroundColor: bg,
    duration: Duration(seconds: tone == Tone.error || tone == Tone.warn ? 6 : 4),
    content: Row(children: [
      AppIcon(icon, size: 18, color: fg),
      const SizedBox(width: 12),
      Expanded(child: Text(msg, style: TextStyle(color: fg))),
    ]),
  );
}

void showTone(BuildContext context, String msg, Tone tone) => ScaffoldMessenger.of(context).showSnackBar(toneSnackBar(Palette.of(context), msg, tone));

/// A button label with a small spinner: AO3 can take several seconds, so show it is working.
class Busy extends StatelessWidget {
  const Busy(this.label, {super.key, this.color});
  final String label;
  final Color? color;

  @override
  Widget build(BuildContext context) => Row(mainAxisSize: MainAxisSize.min, children: [
        SizedBox.square(dimension: 16, child: CircularProgressIndicator(strokeWidth: 2, color: color ?? DefaultTextStyle.of(context).style.color)),
        const SizedBox(width: 10),
        Text(label),
      ]);
}

/// A book's cover: the site's own image when it has one (Wattpad), else a generated two-tone one
/// (port of desktop `widgets::cover`). Generated: the fandom picks the hue and a drawing (covers/ folder), the letter badge says the rating,
/// scattered figures say how loved it is (dots from 100 kudos, sparkles from 1k, a big star from
/// 10k), the band carries the author and the kudos. It also shows while the image loads or fails.
class Cover extends StatelessWidget {
  const Cover({
    super.key,
    required this.title,
    required this.author,
    required this.label,
    this.width = 170,
    this.progress,
    this.rating = '',
    this.likes = 0,
    this.reads = 0,
    this.image = '',
    this.bandKudos = true,
  });

  Cover.fic(Fic f, {Key? key, double width = 170, double? progress, bool bandKudos = true})
      : this(key: key, title: f.title, author: f.author, label: f.coverLabel, width: width, progress: progress, rating: f.rating, likes: f.likes, reads: f.reads, image: f.cover, bandKudos: bandKudos);

  final String title, author, label, rating, image;
  final double width;
  final double? progress;
  final int likes, reads;

  /// The kudos count at the end of the author band; off where a button sits there (library grid).
  final bool bandKudos;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final flat = t.look == Look.minimal || t.look == Look.brutalist;
    final (light, deep) = fandomCoverColors(label, title);
    final s = width / 170, h = width * 1.5, band = 34 * s;
    final p = progress;
    // Same seed and sequence as desktop, so a cover looks the same on both.
    var r = seedHash(title);
    double rand() {
      r = (r * 1103515245 + 12345) & 0xFFFFFFFF;
      return (r >> 8) / (1 << 24);
    }

    final loved = math.max(likes, reads ~/ 20);
    final (count, small, big) = loved < 100
        ? (0, 0.0, 0.0)
        : loved < 1000
            ? (6, 4.0, 9.0)
            : loved < 10000
                ? (5, 10.0, 22.0)
                : (7, 9.0, 20.0);
    final faint = deep.withValues(alpha: 0.16);
    final figures = <Widget>[
      for (var i = 0; i < count; i++)
        () {
          final x = rand() * (width - 12), y = rand() * (h - band - 12), size = (small + rand() * (big - small)) * s;
          return Positioned(
            left: x,
            top: y,
            child: loved < 1000
                ? Container(width: size, height: size, decoration: BoxDecoration(color: faint, shape: BoxShape.circle))
                : AppIcon(Ic.sparkle, size: size, color: faint),
          );
        }(),
      if (loved >= 10000) Positioned(right: -14 * s, top: h * 0.28, child: AppIcon(Ic.sparkle, size: 76 * s, color: deep.withValues(alpha: 0.2))),
    ];
    final letter = ratingHue(rating) != null && rating.trim().isNotEmpty ? rating.trim()[0] : null;
    return Container(
      width: width,
      height: h,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: light,
        borderRadius: BorderRadius.circular(t.r(12 * (s < 0.6 ? 0.6 : s))),
        boxShadow: flat ? null : const [BoxShadow(color: Color(0x22000000), blurRadius: 8, offset: Offset(0, 3))],
      ),
      foregroundDecoration: BoxDecoration(border: t.outlined),
      child: Stack(clipBehavior: Clip.hardEdge, children: [
        Positioned(left: 0, top: 0, right: 0, bottom: band, child: CoverArt(fandom: label, title: title, ink: deep.withValues(alpha: 0.2))),
        ...figures,
        Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Expanded(
            child: Padding(
              padding: EdgeInsets.all(14 * s),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [
                Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Expanded(
                    child: Text(label, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 9.5 * s, fontWeight: FontWeight.bold, color: deep.withValues(alpha: 0.8))),
                  ),
                  if (letter != null)
                    Container(
                      margin: EdgeInsets.only(left: 6 * s),
                      padding: EdgeInsets.symmetric(horizontal: 5 * s),
                      decoration: BoxDecoration(color: deep.withValues(alpha: 0.85), borderRadius: BorderRadius.circular(t.r(5 * s))),
                      child: Text(letter, style: TextStyle(fontSize: 9.5 * s, fontWeight: FontWeight.bold, color: light)),
                    ),
                ]),
                Text(title,
                    maxLines: 5,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontFamily: 'PT Serif', fontWeight: FontWeight.bold, fontSize: 18 * s, height: 1.12, color: deep)),
              ]),
            ),
          ),
          Container(
            height: band,
            color: deep,
            padding: EdgeInsets.symmetric(horizontal: 14 * s),
            child: Row(children: [
              Expanded(child: Text(author, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 10 * s, fontWeight: FontWeight.w500, color: light.withValues(alpha: 0.95)))),
              if (bandKudos && likes > 0 && width >= 90) ...[
                AppIcon(Ic.heartFill, size: 10 * s, color: light.withValues(alpha: 0.95)),
                SizedBox(width: 3 * s),
                Text(compact(likes), style: TextStyle(fontSize: 10 * s, fontWeight: FontWeight.w500, color: light.withValues(alpha: 0.95))),
              ],
            ]),
          ),
        ]),
        if (image.startsWith('https://'))
          Positioned.fill(child: Image.network(image, fit: BoxFit.cover, errorBuilder: (_, _, _) => const SizedBox.shrink())),
        if (p != null && p > 0)
          Positioned(
            left: 0,
            right: 0,
            bottom: 0,
            height: 4,
            child: ColoredBox(
              color: const Color(0x40000000),
              child: FractionallySizedBox(alignment: Alignment.centerLeft, widthFactor: p.clamp(0, 1), child: ColoredBox(color: t.primary)),
            ),
          ),
      ]),
    );
  }
}

/// A tappable card in the current look; `side` replaces its edge (a selected card).
class LookCard extends StatelessWidget {
  const LookCard({super.key, required this.child, this.side});
  final Widget child;
  final BorderSide? side;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return DecoratedBox(
      decoration: t.card(side: side),
      child: Material(type: MaterialType.transparency, borderRadius: BorderRadius.circular(t.r(20)), clipBehavior: Clip.antiAlias, child: child),
    );
  }
}

/// The looks as small previews, each drawn in its own shapes, type and colors.
class LookPicker extends StatelessWidget {
  const LookPicker({super.key, required this.prefs, required this.onPick});
  final Prefs prefs;
  final ValueChanged<Look> onPick;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    Widget tile(Look look) {
      final selected = prefs.look == look;
      final (primary, secondary) = prefs.colorsOf(look);
      final p = Prefs()
        ..look = look
        ..primary = primary
        ..secondary = secondary
        ..appTheme = t.dark ? AppTheme.dark : AppTheme.light;
      final l = Palette.from(p, systemDark: t.dark);
      TextStyle style(double size, Color color, [FontWeight? weight, String? font]) => TextStyle(fontFamily: font ?? l.uiFont, fontSize: size, fontWeight: weight, color: color);
      Widget pill(String s, Color bg, Color fg) => Container(
            padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 3),
            decoration: BoxDecoration(color: bg, borderRadius: BorderRadius.circular(l.ctl), border: l.outlined),
            child: Text(s, style: style(11, fg, FontWeight.w600)),
          );
      return Semantics(
        button: true,
        selected: selected,
        label: look.label,
        excludeSemantics: true,
        child: InkWell(
          borderRadius: BorderRadius.circular(t.r(16)),
          onTap: () => onPick(look),
          child: Container(
            padding: const EdgeInsets.all(4),
            decoration: BoxDecoration(borderRadius: BorderRadius.circular(t.r(16)), border: Border.all(color: selected ? t.primary : Colors.transparent, width: 2)),
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              Container(
                padding: const EdgeInsets.all(8),
                decoration: BoxDecoration(color: l.bg, borderRadius: BorderRadius.circular(t.r(12)), border: Border.all(color: t.border)),
                child: Container(
                  padding: const EdgeInsets.all(10),
                  decoration: l.card(),
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Text('A story', maxLines: 1, overflow: TextOverflow.ellipsis, style: style(15, l.text, FontWeight.bold, l.titleFont)),
                    Text('Chapter 3', maxLines: 1, style: style(11, l.muted)),
                    const SizedBox(height: 8),
                    Wrap(spacing: 4, runSpacing: 4, children: [pill('Read', l.primary, l.onPrimary), pill('New', l.secondaryContainer, l.onSecondaryContainer)]),
                  ]),
                ),
              ),
              const SizedBox(height: 6),
              Row(mainAxisAlignment: MainAxisAlignment.center, children: [
                if (selected) ...[AppIcon(Ic.check, size: 14, color: t.primary), const SizedBox(width: 4)],
                Text(look.label, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600, color: t.text)),
              ]),
              const SizedBox(height: 2),
            ]),
          ),
        ),
      );
    }

    return Column(children: [
      for (var i = 0; i < Look.values.length; i += 2)
        Padding(
          padding: EdgeInsets.only(top: i == 0 ? 0 : 8),
          child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [Expanded(child: tile(Look.values[i])), const SizedBox(width: 8), Expanded(child: tile(Look.values[i + 1]))]),
        ),
    ]);
  }
}

/// Small tag chip (surface-hi, muted text; `strong` for relationships).
class TagChip extends StatelessWidget {
  const TagChip(this.text, {super.key, this.strong = false});
  final String text;
  final bool strong;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(color: t.surfaceHi, borderRadius: BorderRadius.circular(t.r(8))),
      child: Text(text, style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: strong ? t.text : t.muted)),
    );
  }
}

/// A relationship tag: romance ("A/B") and friendship ("A & B") in different tones.
class RelationshipChip extends StatelessWidget {
  const RelationshipChip(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final romance = text.contains('/');
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(color: romance ? t.primaryContainer : t.secondaryContainer, borderRadius: BorderRadius.circular(t.ctl)),
      child: Text(text,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: romance ? t.onPrimaryContainer : t.onSecondaryContainer)),
    );
  }
}

/// Pill badge in a tonal pair (e.g. secondary or tertiary container).
class StatusBadge extends StatelessWidget {
  const StatusBadge(this.text, {super.key, required this.container, required this.on});
  final String text;
  final Color container, on;

  @override
  Widget build(BuildContext context) => Container(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
        decoration: BoxDecoration(color: container, borderRadius: BorderRadius.circular(Palette.of(context).ctl)),
        child: Text(text, style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: on)),
      );
}

class SectionHeading extends StatelessWidget {
  const SectionHeading(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(top: 24, bottom: 12),
        child: Text(text, style: Palette.of(context).sectionStyle),
      );
}

class LargeTitle extends StatelessWidget {
  const LargeTitle(this.text, {super.key, this.subtitle});
  final String text;
  final String? subtitle;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text(
        t.look == Look.brutalist ? text.toUpperCase() : text,
        style: switch (t.look) {
          Look.material || Look.apple => const TextStyle(fontSize: 34, fontWeight: FontWeight.bold),
          Look.samsung => const TextStyle(fontSize: 38, fontWeight: FontWeight.w600),
          Look.minimal => const TextStyle(fontSize: 28, fontWeight: FontWeight.w500),
          Look.brutalist => const TextStyle(fontSize: 40, fontWeight: FontWeight.bold, height: 1.1),
          Look.romantic => const TextStyle(fontSize: 42, fontWeight: FontWeight.bold, height: 1.1),
        }
            .copyWith(fontFamily: t.headFont, color: t.text),
      ),
      if (subtitle != null) Text(subtitle!, style: TextStyle(fontSize: 14, color: t.muted)),
    ]);
  }
}

/// 999 -> "999", 1234 -> "1.2k", 45600 -> "45k", 1234567 -> "1.2M" (as desktop).
String compact(int n) => switch (n) {
      >= 1000000 => '${(n / 1e6).toStringAsFixed(1)}M',
      >= 10000 => '${n ~/ 1000}k',
      >= 1000 => '${(n / 1e3).toStringAsFixed(1)}k',
      _ => '$n',
    };

/// "AO3" is what readers call it; other site names are short already.
String shortSite(String site) => site == 'Archive of Our Own' ? 'AO3' : site;

/// AO3's ratings in a word ("Teen And Up Audiences" -> "Teen"); other sites' as they are.
String shortRating(String r) => switch (r) {
      'General Audiences' => 'General',
      'Teen And Up Audiences' => 'Teen',
      'Not Rated' => 'Not rated',
      _ => r,
    };

/// "2016-03-16" -> "16 Mar 2016"; anything else as it is.
String dayLabel(String ymd) {
  final d = DateTime.tryParse(ymd);
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  return d == null ? ymd : '${d.day} ${months[d.month - 1]} ${d.year}';
}

String coverLabel(BookEntry b) => b.fandoms.isNotEmpty ? b.fandoms.first : b.site;

String percentLabel(double p) => p <= 0
    ? 'New'
    : p >= 0.995
        ? 'Finished'
        : '${(p * 100).round()}%';

/// Rust errors arrive with a backtrace appended; users only need the message.
String errorText(Object e) {
  final s = e.toString().replaceFirst(RegExp(r'^AnyhowException\('), '');
  final cut = s.indexOf('\n\nStack backtrace');
  return (cut >= 0 ? s.substring(0, cut) : s.replaceFirst(RegExp(r'\)$'), '')).trim();
}

/// What a story card and the details page show: a library book or a search result.
class Fic {
  Fic.book(BookEntry b)
      : title = b.title, author = b.author, site = b.site, fandoms = b.fandoms, tags = b.tags, summary = b.summary,
        rating = b.rating, status = b.status, words = b.words, chapters = '${b.chapters}', progress = b.progress, chapter = b.chapter, url = b.sourceUrl,
        likes = b.likes, reads = b.reads, cover = b.cover, more = const [];
  Fic.preview(StoryPreview w)
      : title = w.title, author = w.author, site = w.site, fandoms = w.fandoms, tags = w.tags, summary = w.summary,
        rating = w.rating, status = w.status, words = w.words, chapters = w.chapters, progress = null, chapter = 0, url = w.url,
        likes = w.likes, reads = w.reads, cover = w.cover, more = w.facts;
  final String title, author, site, summary, rating, status, chapters, cover;
  final int likes, reads;
  final List<String> fandoms, tags;
  final int words, chapter;
  final double? progress; // library books only
  final String? url;

  /// Facts after words and chapters: a search result's kudos, hits, last update.
  final List<String> more;

  String get coverLabel => fandoms.isNotEmpty ? fandoms.first : site;

  /// Relationship tags and the rest. Sites list relationships first and write them "A/B" or
  /// "A & B", so they are the leading run of tags shaped like that, up to a trope with a slash.
  /// shortcut: guessed from the tag text since sites don't label them; store the kind if this misfires.
  /// `split_tags` in crates/core/src/library.rs does the same: change both.
  (List<String>, List<String>) get splitTags {
    const tropes = ['hurt/comfort', 'action/adventure', 'alpha/beta/omega', 'dom/sub', 'implied/referenced', 'rape/non-con'];
    final n = tags.takeWhile((t) => (t.contains('/') || t.contains(' & ')) && !tropes.any(t.toLowerCase().contains)).length;
    return (tags.sublist(0, n), tags.sublist(n));
  }

  /// Site, status and rating badges.
  List<Widget> badges(Palette t) => [
        if (site.isNotEmpty) StatusBadge(shortSite(site), container: t.primaryContainer, on: t.onPrimaryContainer),
        if (status == 'Complete')
          StatusBadge('Complete', container: t.tertiaryContainer, on: t.onTertiaryContainer)
        else if (status.isNotEmpty)
          StatusBadge('In progress', container: t.secondaryContainer, on: t.onSecondaryContainer),
        // Green for all ages, amber for Mature, red for Explicit (the cover hues say the same).
        if (rating.isNotEmpty)
          switch (shortRating(rating)) {
            'General' => StatusBadge('General', container: t.successContainer, on: t.onSuccessContainer),
            'Mature' => StatusBadge('Mature', container: t.warningContainer, on: t.onWarningContainer),
            'Explicit' => StatusBadge('Explicit', container: t.dangerContainer, on: t.onDangerContainer),
            final r => StatusBadge(r, container: t.surfaceHi, on: t.muted),
          },
      ];
}

/// Wide card with everything a story can say at a glance: library list rows and search results.
/// `trailing` sits at the top right, `footer` under everything.
class StoryCard extends StatelessWidget {
  const StoryCard({super.key, required this.fic, this.trailing, this.footer, this.onTap, this.onLongPress, this.selected = false});
  final Fic fic;
  final Widget? trailing, footer;
  final VoidCallback? onTap, onLongPress;
  final bool selected;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final f = fic;
    final (rels, tags) = f.splitTags;
    final p = f.progress;
    final facts = ['${compact(f.words)} words', '${f.chapters} ${f.chapters == '1' ? 'chapter' : 'chapters'}', if (p != null) percentLabel(p), ...f.more].join(' · ');
    return LookCard(
      side: selected ? BorderSide(color: t.primary, width: 2) : null,
      child: InkWell(
        onTap: onTap,
        onLongPress: onLongPress,
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Cover.fic(f, width: 64, progress: p),
              const SizedBox(width: 14),
              Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    Expanded(child: Wrap(spacing: 6, runSpacing: 6, children: f.badges(t))),
                    ?trailing,
                  ]),
                  const SizedBox(height: 8),
                  Text(f.title, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontFamily: t.titleFont, fontSize: 18, fontWeight: FontWeight.bold, height: 1.2, color: t.text)),
                  const SizedBox(height: 2),
                  Text(f.author.isEmpty ? 'Unknown author' : 'by ${f.author}', maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, color: t.muted)),
                  if (f.fandoms.isNotEmpty)
                    Text(f.fandoms.join(', '), maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w500, color: t.text)),
                  const SizedBox(height: 4),
                  Text(facts, style: TextStyle(fontSize: 12, color: t.muted)),
                ]),
              ),
            ]),
            if (rels.isNotEmpty) ...[
              const SizedBox(height: 10),
              Text(rels.join(' · '), maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w500, color: t.muted)),
            ],
            if (f.summary.trim().isNotEmpty) ...[
              const SizedBox(height: 8),
              Text(f.summary.replaceAll('\n\n', ' '), maxLines: 3, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14, height: 1.5, color: t.muted)),
            ],
            if (tags.isNotEmpty) ...[
              const SizedBox(height: 10),
              Wrap(spacing: 4, runSpacing: 4, children: [
                for (final tag in tags.take(8)) TagChip(tag),
                if (tags.length > 8) TagChip('+${tags.length - 8} more'),
              ]),
            ],
            if (footer != null) ...[const SizedBox(height: 12), footer!],
          ]),
        ),
      ),
    );
  }
}

/// A search result (FanFiction-app density, Fander's cover and serif): cover beside title, author,
/// fandom and badges; tags in one swipe row; summary; then the numbers readers judge by.
class ResultCard extends StatelessWidget {
  const ResultCard({super.key, required this.result, this.onTap, this.onAuthor, this.footer});
  final StoryPreview result;

  /// `onAuthor` makes "by …" a link (to the author's page).
  final VoidCallback? onTap, onAuthor;
  final Widget? footer;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final w = result;
    final f = Fic.preview(w);
    final (rels, tags) = f.splitTags;
    final wattpad = w.site == 'Wattpad';
    Widget pad(Widget child) => Padding(padding: const EdgeInsets.symmetric(horizontal: 16), child: child);
    // Icon + value, read out with the site's own word ("1.2k kudos", "34k reads").
    Widget stat(String icon, String value, String spoken) => Semantics(
          label: spoken,
          excludeSemantics: true,
          child: Row(mainAxisSize: MainAxisSize.min, children: [
            AppIcon(icon, size: 16, color: t.muted),
            const SizedBox(width: 5),
            Text(value, style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600, color: t.text, fontFeatures: const [FontFeature.tabularFigures()])),
          ]),
        );
    final chapters = w.chapters == '1' ? '1 chapter' : '${w.chapters} chapters';
    return LookCard(
      child: InkWell(
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 16),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            pad(Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Cover.fic(f, width: 80),
              const SizedBox(width: 14),
              Expanded(
                child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  Text(f.title, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontFamily: t.titleFont, fontSize: 18, fontWeight: FontWeight.bold, height: 1.2, color: t.text)),
                  const SizedBox(height: 2),
                  _AuthorLine(author: f.author, onTap: onAuthor),
                  if (f.fandoms.isNotEmpty) ...[
                    const SizedBox(height: 4),
                    Text(f.fandoms.join(', '), maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w500, color: t.text)),
                  ],
                  const SizedBox(height: 8),
                  Wrap(spacing: 6, runSpacing: 6, children: f.badges(t)),
                ]),
              ),
            ])),
            // The first relationships on their own row, so pairings are easy to tell apart.
            if (rels.isNotEmpty) ...[
              const SizedBox(height: 12),
              pad(Row(children: [
                for (final r in rels.take(2)) Flexible(child: Padding(padding: const EdgeInsets.only(right: 6), child: RelationshipChip(r))),
                if (rels.length > 2) Text('+${rels.length - 2}', style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: t.muted)),
              ])),
            ],
            // One row to swipe, so a 60-tag story is no taller than a 3-tag one.
            if (tags.isNotEmpty) ...[
              SizedBox(height: rels.isEmpty ? 12 : 8),
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                padding: const EdgeInsets.symmetric(horizontal: 16),
                child: Row(children: [for (final tag in tags) Padding(padding: const EdgeInsets.only(right: 6), child: TagChip(tag))]),
              ),
            ],
            if (f.summary.trim().isNotEmpty) ...[
              const SizedBox(height: 10),
              pad(Text(f.summary.replaceAll('\n\n', ' '), maxLines: 3, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 14, height: 1.5, color: t.muted))),
            ],
            const SizedBox(height: 12),
            pad(Wrap(spacing: 16, runSpacing: 8, children: [
              stat(Ic.textLeft, compact(w.words), '${compact(w.words)} words'),
              stat(Ic.bookOpen, w.chapters, chapters),
              if (w.likes > 0) stat(Ic.heart, compact(w.likes), '${compact(w.likes)} ${wattpad ? 'votes' : 'kudos'}'),
              if (w.reads > 0) stat(Ic.eye, compact(w.reads), '${compact(w.reads)} ${wattpad ? 'reads' : 'hits'}'),
              if (w.updated.isNotEmpty) stat(Ic.refresh, 'Updated ${dayLabel(w.updated)}', 'Updated ${dayLabel(w.updated)}'),
            ])),
            if (footer != null) ...[const SizedBox(height: 14), pad(footer!)],
          ]),
        ),
      ),
    );
  }
}

/// "by …", in the primary color with a little tap room when it leads somewhere.
class _AuthorLine extends StatelessWidget {
  const _AuthorLine({required this.author, this.onTap});
  final String author;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    final text = Text(author.isEmpty ? 'Unknown author' : 'by $author',
        maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 13, fontWeight: onTap == null ? null : FontWeight.w600, color: onTap == null ? t.muted : t.primary));
    if (onTap == null) return text;
    return Semantics(
      button: true,
      label: 'More by $author',
      excludeSemantics: true,
      child: InkWell(borderRadius: BorderRadius.circular(t.r(8)), onTap: onTap, child: Padding(padding: const EdgeInsets.symmetric(vertical: 4), child: text)),
    );
  }
}

/// `child` (a scroll view on `controller`) with a "Back to top" button that shows after about two screens.
class BackToTop extends StatefulWidget {
  const BackToTop({super.key, required this.controller, required this.child});
  final ScrollController controller;
  final Widget child;

  @override
  State<BackToTop> createState() => _BackToTopState();
}

class _BackToTopState extends State<BackToTop> {
  bool _shown = false;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_check);
  }

  @override
  void dispose() {
    widget.controller.removeListener(_check);
    super.dispose();
  }

  void _check() {
    final p = widget.controller.position;
    final shown = p.pixels > p.viewportDimension * 2;
    if (shown != _shown) setState(() => _shown = shown);
  }

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Stack(children: [
      widget.child,
      Positioned(
        right: 16,
        bottom: 16,
        child: IgnorePointer(
          ignoring: !_shown,
          child: AnimatedScale(
            scale: _shown ? 1 : 0,
            duration: const Duration(milliseconds: 180),
            child: FloatingActionButton.small(
              heroTag: null, // several pages keep one in the same IndexedStack
              backgroundColor: t.primary,
              tooltip: 'Back to top',
              onPressed: () => widget.controller.animateTo(0, duration: const Duration(milliseconds: 450), curve: Curves.easeOutCubic),
              child: AppIcon(Ic.arrowUp, size: 20, color: t.onPrimary),
            ),
          ),
        ),
      ),
    ]);
  }
}
