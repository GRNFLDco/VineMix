# VineMix visual identity

Updated 28 October 2026 for the monochrome refresh planned for Beta 6. The
native workspace uses the split VM mark, IBM Plex typography and forest-green
actions. The logo follows the website's single-colour treatment while controls
retain their operational colours.

## Naming

For independent forks, see [Crediting VineMix](../ATTRIBUTION.md). A short text
acknowledgement and original-project link are the requested attribution; keeping
the logo or naming a fork VineMix is not required. The visual conventions below
describe the official product.

Use **VineMix**, without a space, in product copy, accessibility text, release
titles, documentation and the GitHub repository's name. Use `vine-mix` for the
checkout folder. Language-specific names retain their normal syntax, including
`VineMix.UpdateCore` and `VINEMIX_*`. The website remains `vinemix.app`.
[Compatibility identifiers](REBRAND_COMPATIBILITY.md) and historical evidence
retain their original spelling where it is required for accuracy.

## Mark and assets

The symbol consists of a separate V above an M. Their long diagonals share a
45-degree angle; a visible gap separates the pieces. Small corner radii soften
the shape. The application caption pairs the symbol with the approved outlined
**VineMix** wordmark in one foreground colour, with full-width square i dots
aligned to the capital letters and shorter i stems. Both symbol pieces and all
letters share one ink, the interface's text colour.
The reference is the monochrome header on [vinemix.app](https://vinemix.app); the geometry
and existing caption proportions are preserved.
Use **VineMix** consistently in Windows titles, accessible identity and tray commands.

The caption centres the 106 × 20 DIP wide artwork across the full visible header,
with equal space above and below. Its transparent 122 × 20 DIP button leaves the
surrounding caption available for dragging and the native resize border clear.
The button supports keyboard focus and opens
[vinemix.app](https://vinemix.app), with the accessible name **Open VineMix
website**. The lettering comes from the packaged vector, so it needs no font
fallback and retains the approved custom letter shapes.

The website mark stays transparent on hover and press, without a tooltip,
underline or mouse highlight. Its accessible name remains available. A separate
outline appears for keyboard navigation and follows the live theme.

An 8 × 8 DIP connection dot sits at the far left, vertically centred in the same
header, with the current compact release version beside it. Green means the interface is connected to the audio engine and ready to
accept edits; it dims during disconnection or restart. Its hover text and
accessible name expose the current connection status. Warnings occupy the left
half; saved status, Settings and window actions occupy the right without shifting
the central mark.

- [Scalable transparent mark](../crates/vinemix-ui/assets/branding/mark.svg)
- [Scalable transparent wide logo](../crates/vinemix-ui/assets/branding/wordmark.svg)
- [Application icon](../crates/vinemix-ui/assets/branding/app.ico)
- [Tray icon](../crates/vinemix-ui/assets/branding/tray.ico), and [the dark one](../crates/vinemix-ui/assets/branding/tray-dark.ico) for a light taskbar
- [256px icon preview](../crates/vinemix-ui/assets/branding/app.png)

Icons contain 16, 20, 24, 32, 40, 48, 64, 128 and 256px frames. Their backgrounds
are transparent; both pieces use the in-app logo's soft white `#E8EBF2` in the
taskbar, executable/window icon and tray. This follows the maintainer's
28 October refinement of the initial grey icons. On a light taskbar the tray
uses the same mark in `#15181E`, and it changes when Windows does.
Windows Volume Mixer shows **VineMix** and the engine's embedded application icon
for every audio session (`name_session` in `crates/vinemix-wasapi/src/worker.rs`). No background plate is added;
visibility on a light desktop background depends on the background image.
The mark uses 80% of the canvas height, up from 72%, making it about 11% larger
while retaining clear transparent margins at every supplied size.
Shortcuts, Setup and Installed apps inherit the packaged application icon.
The portable SVG artwork is white. Recreate the standalone mark and icons with
`scripts/generate-brand-assets.ps1`. The generator also normalizes the existing
`wordmark.svg` to one ink without changing its custom lettering; the desktop
draws it from `crates/vinemix-ui/src/ui/brand.rs`.

## Typography and colour

Use bundled IBM Plex Sans Regular, Medium and SemiBold for labels, node titles,
menus, search, help and tooltips. Use IBM Plex Mono Regular for exact numeric
entries, detector readouts and menu shortcuts. Keep native symbol fonts for
window/expander glyphs and normal Unicode fallback for user-provided names.
Fonts are process-local; no system installation is required. Source, hashes and
OFL terms are in [font provenance](IBM_PLEX_FONTS.md).

Menu checkmarks use drawn strokes in the shared menu template instead of a font
character, keeping their shape consistent across Settings and other menus.

The selected unreleased 0.5.0 low-detail direction is **Quiet Blocks**:
plain solid charcoal bodies (`#15181E`) and the existing category-coloured header
strips. Below the existing roughly 30% threshold, show no decorative type symbols,
name/control text, miniature controls or audio meters. Retain selection and
device-warning indicators. Preserve header height, node bounds, ports
and connections; full controls reappear when zooming in. Implementation is offline verified and locally
integrated, with maintainer visual follow-up pending. The earlier soft-white and
then dark (`#0B0D11`) vector symbols,
including the 128-DIP/2.6-stroke refinement, are superseded.

| Role | Dark | Light | Meaning |
| --- | --- | --- | --- |
| In-app logo | `#E8EBF2` | `#0B1512` | One foreground for the entire identity |
| Windows icon | `#E8EBF2` | Same | Soft white matching the normal in-app logo |
| Portable SVG logo | `#FFFFFF` | Same | Website-aligned monochrome artwork |
| Primary action / active Mono | `#2D6A4F` | Same | Deliberate interaction |
| Primary action text | `#F5F8F6` | Same | Readable light label |
| Primary action hover | `#347B5B` | `#22543E` | Hover feedback |
| Canvas | `#000000` | `#F3F4EE` | The website's page |
| Window / panels | `#0C0D0F` / `#15181E` | `#FAFBF8` / `#FFFFFD` | Quiet working surfaces |
| Text / secondary text | `#E8EBF2` / `#A5ADBA` | `#0B1512` / `#545D57` | Information hierarchy |
| Audio cable / socket | `#78BE98` | `#15805A` | Audible audio route |
| Sidechain cable / diamond socket | `#B8A0D8` | `#7A52B3` | Detector-only Trigger route |
| Control cable / square socket | `#A0A8B3` | `#5F6A72` | Control connection |

**Settings → Color mode** chooses the palette. Both are columns of one table in
`crates/vinemix-ui/src/ui/theme.rs`, and a further theme is a further column.
Its tests hold words to 4.5:1 and cables and control edges to about 3:1 in every
palette. The light one is the dark design on the website's off-white page, with
the colors that carry a meaning made deeper. Its nodes lie on a soft shadow
(`node_shade`), since their panels are nearly as bright as the canvas; dark needs
none. `--preview --light` and
`--preview --dark` show each without changing a setting.

A setting with two to four short choices shows them all as joined buttons, with
the one in use filled in action green (`segments` in
`crates/vinemix-ui/src/ui/widgets.rs`; `menu_segments` is the same as a menu row).
Longer lists stay dropdowns.

Retain distinct muted category headers, explicit Mute/Bypass labels and
green/amber/red meter zones. Do not reuse action green for warnings or replace
the sidechain role with audio green.

With a Windows contrast theme on, VineMix takes the theme's window, text and
highlight colours and redraws the finished dark frame in them
(`crates/vinemix-ui/src/ui/contrast.rs`). Colours that carry a meaning, such as
Mute, meter zones and cable types, keep their hue and are lightened or darkened
until they read against the theme's window. `--preview --contrast-dark` and
`--preview --contrast-light` show both without changing Windows.

Each menu root owns one help popup for its rows and nested menus. Moving between
rows updates the explanation; entering or leaving a submenu clears the previous
owner's help. Closing the menu also clears the popup and pending help. The shared
handoff policy covers Settings, Add and context menus, while ordinary controls
use the same application-wide ownership rules.

## Branding inventory

Paths are under `crates/vinemix-ui/` unless stated. The inventory of the
retired 0.5 WPF desktop is in this file's Git history.

| Surface | Implementation point |
| --- | --- |
| Caption wide logo and window title/icon | `src/ui/brand.rs`, `src/main.rs` |
| Executable/taskbar icon and product metadata | `build.rs` with `tools/winres.rs`, `assets/branding/` |
| Setup, Installed apps and default shortcuts | `installer/VineMix.iss`, application icon embedded in `VineMix.exe` |
| Tray icon and commands | `src/tray.rs`, `src/appearance.rs` |
| Volume Mixer name and icon | `crates/vinemix-wasapi/src/worker.rs`, `app.ico` embedded in `VineMix.Engine.exe` |
| Fonts and live palette | `src/ui/theme.rs`, `assets/fonts/` |
| Node labels and readouts | `src/ui/node_view.rs` |
| User-facing project copy and screenshots | README, user/node guides, issue template, `docs/images/` |
| Credits and redistributable notices | `THIRD_PARTY_NOTICES.md`, `licenses/`, `scripts/build-rust-release.ps1` |

Beta 1 uses VineMix for executable, assembly, namespace, startup and process
identity. Personal data is copied from the legacy AudioMixer location to
`%LOCALAPPDATA%\VineMix`, preserving originals. Historical reports and intentional
compatibility readers retain their original context.

## Verification

The separate verification build's `--render-design` checks actual embedded fonts and weights, glyph coverage,
numeric alignment, menu/tooltip inheritance, drawn labels, two separate logo
pieces sharing one ink, all icon frames' soft-white colour and transparency,
and high-contrast restoration. Existing suites
continue to cover every creatable node, routing/editing, numeric entry, meters,
search/help, window dimensions, zoom and DPI. See [testing](../TESTING.md).

![The identity in the 0.6.3 workspace](images/workspace.png)
