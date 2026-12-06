---
version: 1
slug: "crates-desktop-src"
primary_target: "crates/desktop/src"
related_targets: []
---

# Fander desktop app

Scope: every screen of the GPUI desktop app (onboarding, library, add story, reader, settings). Visitor mode: Operate.
Audience and job: fanfic readers in the owner's circle; add a story from a link, read it, listen to it, keep their place over long night sessions.
Constraints: native GPUI (Rust), no web runtime; light and dark themes; user-picked primary and secondary colors; fully offline after setup.

## Direction contract

THESIS: Every screen is about a page being voiced. The category default is a gray reader with one hard accent, Inter and Lucide line icons. This one refuses it with a Material-leaning tonal system in pastel, working equally in light and dark.

OWN-WORLD: Material-style tonal roles generated from the user's pastel seeds: periwinkle primary, blush secondary, mint tertiary. Surfaces are neutrals tinted toward the primary hue, tone 6–24 in dark and 90–99 in light. Components:
- pill buttons and 16-px cards;
- a navigation drawer whose selected item is a secondary-container pill with a filled icon;
- outlined pill segmented buttons with a check;
- a Material switch and a thick-track slider.

Type is Figtree (700 display, 600 titles, 400 body, 600 labels, sentence case); reading faces are PT Serif, Crimson, Atkinson and Figtree. Icons are Phosphor regular, with fill for selected and active states. The brand mark is an authored page whose lines leave as waves.

STORY: Users see their stories as pastel covers, paste a link, see a preview before committing, download, then read while the voice moves through the text with them and never lose their place.

FIRST VIEWPORT:
- Library.
- Left: the navigation drawer, holding the mark and name, a greeting, and three destinations.
- Main column: the "Library" title with a count; on the right, a pill search bar, a tonal Import button and an extended "Add story" FAB.
- Below: a "Continue reading" section heading over a wide tonal card, then a grid of covers.
- Primary action: the Add story FAB.

SIGNATURE: The sentence being spoken wears a translucent secondary tint (32%, so it works on every page color) that steps from sentence to sentence. The player shows a live waveform while the voice speaks; the brand mark echoes the same idea.

MOTION: Arrivals use an emphasized decelerate, 250–350 ms; exits run about 150 ms. Loading uses skeleton pulses, short waits a circular indeterminate spinner, and downloads a linear indeterminate bar. Sheets slide in from the edge. A reduce-motion setting removes movement and keeps fades.

FORM: Material 3 desktop app with standard drawer navigation in its own pastel world. seed: none (pinned).
- World, pinned by the owner: "I'd like it to be a little more material UI with both light and dark theme and with the colors to be more pastel" and "font to choose something more modern and other kind of icons that are not lucide and neither the google ones".
- Surfaces, pinned by the owner: the app's existing screens, restyled, plus the states the owner named, "we lack of loader loadin skeletons and also of loading" and "unslop some details of the onboard icon".

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
