// Shared building blocks, mirroring crates/desktop/src/widgets.rs. Plain Material widgets
// (FilledButton, NavigationBar...) take their look from Palette.toThemeData instead.

import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

import 'src/rust/api/fander.dart';
import 'theme.dart';

/// Phosphor icon names (files in assets/icons, shared with desktop).
abstract final class Ic {
  static const arrowLeft = 'arrow-left', refresh = 'arrows-clockwise', bookOpen = 'book-open';
  static const books = 'books', booksFill = 'books-fill', caretLeft = 'caret-left', caretRight = 'caret-right';
  static const checkCircle = 'check-circle-fill', check = 'check', clipboard = 'clipboard-text';
  static const download = 'download-simple', downloadFill = 'download-simple-fill', mark = 'fander-mark';
  static const fileUp = 'file-arrow-up', folder = 'folder-open', gauge = 'gauge';
  static const gear = 'gear-six', gearFill = 'gear-six-fill', headphones = 'headphones', info = 'info';
  static const link = 'link-simple', list = 'list-bullets', search = 'magnifying-glass', minus = 'minus';
  static const palette = 'palette', pause = 'pause-fill', play = 'play-fill', plus = 'plus';
  static const skipBack = 'skip-back-fill', skipForward = 'skip-forward-fill', sparkle = 'sparkle-fill';
  static const speaker = 'speaker-high', stop = 'stop-fill', textAa = 'text-aa', trash = 'trash';
  static const pulse = 'pulse', user = 'user', warning = 'warning-circle', waveform = 'waveform', x = 'x', translate = 'translate';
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

/// Generated two-tone cover: label (fandom) top, serif title, author band, optional progress strip.
class Cover extends StatelessWidget {
  const Cover({super.key, required this.title, required this.author, required this.label, this.width = 170, this.progress});
  final String title, author, label;
  final double width;
  final double? progress;

  @override
  Widget build(BuildContext context) {
    final (light, deep) = coverColors(title);
    final s = width / 170;
    final p = progress;
    return Container(
      width: width,
      height: width * 1.5,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: light,
        borderRadius: BorderRadius.circular(12 * (s < 0.6 ? 0.6 : s)),
        boxShadow: const [BoxShadow(color: Color(0x22000000), blurRadius: 8, offset: Offset(0, 3))],
      ),
      child: Stack(children: [
        Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          Expanded(
            child: Padding(
              padding: EdgeInsets.all(14 * s),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [
                Text(label, maxLines: 2, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 9.5 * s, fontWeight: FontWeight.bold, color: deep.withValues(alpha: 0.8))),
                Text(title,
                    maxLines: 5,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontFamily: 'PT Serif', fontWeight: FontWeight.bold, fontSize: 18 * s, height: 1.12, color: deep)),
              ]),
            ),
          ),
          Container(
            height: 34 * s,
            color: deep,
            alignment: Alignment.centerLeft,
            padding: EdgeInsets.symmetric(horizontal: 14 * s),
            child: Text(author, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 10 * s, fontWeight: FontWeight.w500, color: light.withValues(alpha: 0.95))),
          ),
        ]),
        if (p != null && p > 0)
          Positioned(
            left: 0,
            right: 0,
            bottom: 0,
            height: 4,
            child: ColoredBox(
              color: const Color(0x40000000),
              child: FractionallySizedBox(alignment: Alignment.centerLeft, widthFactor: p.clamp(0, 1), child: ColoredBox(color: Palette.of(context).primary)),
            ),
          ),
      ]),
    );
  }
}

/// Small tag chip (surface-hi, muted text).
class TagChip extends StatelessWidget {
  const TagChip(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) {
    final t = Palette.of(context);
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(color: t.surfaceHi, borderRadius: BorderRadius.circular(8)),
      child: Text(text, style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: t.muted)),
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
        decoration: BoxDecoration(color: container, borderRadius: BorderRadius.circular(999)),
        child: Text(text, style: TextStyle(fontSize: 12, fontWeight: FontWeight.w600, color: on)),
      );
}

class SectionHeading extends StatelessWidget {
  const SectionHeading(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsets.only(top: 24, bottom: 12),
        child: Text(text, style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold, color: Palette.of(context).text)),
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
      Text(text, style: TextStyle(fontSize: 34, fontWeight: FontWeight.bold, color: t.text)),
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
