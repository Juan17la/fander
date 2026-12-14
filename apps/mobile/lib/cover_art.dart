// Generated-cover art: a fandom's own hue and drawings from the repo's covers/ folder, read
// through core so desktop and mobile show the same cover. Adding a fandom: covers/README.md.

import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

import 'src/rust/api/fander.dart';

// shortcut: one entry per (fandom, title) shown, never evicted; fine at library sizes, add an LRU if that grows.
final _art = <(String, String), CoverArtView>{};

/// The drawing and colors for a story, from core (cached: covers rebuild often).
CoverArtView artFor(String fandom, String title) => _art.putIfAbsent((fandom, title), () => coverArt(fandom: fandom, title: title));

/// (light, deep) cover colors: the fandom's hue, a little lighter or darker per title.
(Color, Color) fandomCoverColors(String fandom, String title) {
  final a = artFor(fandom, title);
  Color hsl(double h, double s, double l) => HSLColor.fromAHSL(1, h % 360, s, l).toColor();
  return (hsl(a.hue, 0.62, 0.74 + a.shade * 0.07), hsl(a.hue + 8, 0.5, 0.22 + a.shade * 0.05));
}

/// The story's drawing, stretched over the cover above its band, all in `ink`.
class CoverArt extends StatelessWidget {
  const CoverArt({super.key, required this.fandom, required this.title, required this.ink});
  final String fandom, title;
  final Color ink;

  @override
  Widget build(BuildContext context) {
    final svg = artFor(fandom, title).svg;
    if (svg.isEmpty) return const SizedBox.shrink();
    return SvgPicture.string(svg, fit: BoxFit.fill, colorFilter: ColorFilter.mode(ink, BlendMode.srcIn), excludeFromSemantics: true);
  }
}
