//! The palettes, IBM Plex fonts and egui visuals.
//!
//! Every color the interface draws comes from the [`Palette`] in use, read
//! through the function of the same name (`theme::text()`). The dark palette
//! is the 0.5 console's (`Theme.xaml`, `ConsoleTheme`). The light one is the
//! same design on paper: vinemix.app's page, ink and dots, with every color
//! that means something made deeper.

use std::cell::Cell;
use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};

use crate::appearance::{self, ColorMode};

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const fn black(alpha: u8) -> Color32 {
    Color32::from_black_alpha(alpha)
}

/// One row per color, one column per palette. Another palette is another
/// column.
macro_rules! palettes {
    ($($(#[$doc:meta])* $name:ident: $dark:expr, $light:expr;)*) => {
        #[derive(Debug, PartialEq, Eq)]
        pub struct Palette {
            /// Dark marks on light surfaces.
            pub is_light: bool,
            $($(#[$doc])* pub $name: Color32,)*
        }

        pub static DARK: Palette = Palette { is_light: false, $($name: $dark,)* };
        pub static LIGHT: Palette = Palette { is_light: true, $($name: $light,)* };

        $($(#[$doc])* pub fn $name() -> Color32 { palette().$name })*
    };
}

palettes! {
    // name: dark, light;
    brand_action: hex(0x2D6A4F), hex(0x2D6A4F);
    brand_action_text: hex(0xF5F8F6), hex(0xF5F8F6);
    brand_hover: hex(0x347B5B), hex(0x22543E);
    window: hex(0x0C0D0F), hex(0xFAFBF8);
    /// Nodes, menus and dialogs.
    panel: hex(0x15181E), hex(0xFFFFFD);
    text: hex(0xE8EBF2), hex(0x0B1512);
    muted: hex(0xA5ADBA), hex(0x545D57);
    /// Dividing lines inside a surface.
    border: hex(0x303744), hex(0xD5D9D1);
    control_border: hex(0x343D49), hex(0xC3C9C0);
    /// The outline of surfaces and controls: 3:1 against the window, the
    /// contrast WCAG asks of control edges.
    border_strong: hex(0x56606F), hex(0x7F8882);
    well: hex(0x080A0C), hex(0xEEF0EA);
    button_face: hex(0x242A32), hex(0xE9ECE5);
    button_hover: hex(0x303B40), hex(0xDAE1D9);
    /// Green text and marks: things that are on or ready.
    accent: hex(0x78BE98), hex(0x0F6C4A);
    /// Mute, Quit and other choices that silence or stop something.
    mute: hex(0xD57370), hex(0xB83B3A);
    /// The face of a Bypass button that is on.
    bypass: hex(0xE6BB5A), hex(0xDDA534);
    /// Marks on `bypass`.
    bypass_ink: hex(0x08110D), hex(0x0B1512);
    alert_text: hex(0xF1AAA4), hex(0x9C2A28);
    focus: hex(0xDCE5EF), hex(0x1B2B27);
    /// Marks on `accent`, `mute`, `meter_high` and a selected EQ point.
    ink: hex(0x08110D), hex(0xFFFFFF);
    meter_well: hex(0x050607), hex(0xE3E7DE);
    meter_unlit: hex(0x20262B), hex(0xD2D8CF);
    meter_low: hex(0x65B88B), hex(0x238D66);
    meter_mid: hex(0xE6BB5A), hex(0xC98A12);
    meter_high: hex(0xE56F70), hex(0xC03234);
    canvas: hex(0x000000), hex(0xF3F4EE);
    /// The dots of the canvas.
    grid: hex(0x343B45), hex(0xBCC3B9);
    node_outline: hex(0x3E4651), hex(0xB1B9AF);
    node_selected: hex(0xDCE5EF), hex(0x1B2B27);
    /// Nodes in the minimap.
    canvas_overview: hex(0x4A5058), hex(0xA9B1A8);
    /// The Equalizer's 0 dB line, among lines in `control_border`.
    plot_zero: hex(0x303744), hex(0x9AA39A);
    node_audio: hex(0x78BE98), hex(0x15805A);
    node_control: hex(0xA0A8B3), hex(0x5F6A72);
    node_sidechain: hex(0xB8A0D8), hex(0x7A52B3);
    node_effect_return: hex(0x8EC8E8), hex(0x1D78A3);
    header_input: hex(0x583747), hex(0xE2B8D4);
    header_output: hex(0x4A2D34), hex(0xF2C3B4);
    header_processor: hex(0x40365B), hex(0xCEC0EC);
    header_utility: hex(0x294650), hex(0xAED5E4);
    header_controller: hex(0x374D3C), hex(0xB7D9BD);
    /// A dial's unlit track: visible against the node body (1.57:1).
    dial_track: hex(0x343B45), hex(0xCDD3CA);
    /// The canvas selection box.
    selection_fill: Color32::from_rgba_premultiplied(24, 24, 24, 28), black(16);
    /// The Windows caption Close button on hover (with a white glyph).
    caption_close: hex(0xC42B1C), hex(0xC42B1C);
    /// The layer that dims the workspace behind every modal window.
    scrim: black(150), black(90);
    /// Dims the window while VineMix quits.
    quit_scrim: black(80), black(50);
    /// Under the nodes: only on the light canvas, where the panels are
    /// nearly as bright as what they lie on.
    node_shade: black(0), black(40);
    popup_shade: black(120), black(46);
    dialog_shade: black(160), black(64);
}

/// Group frame tints over the accent color: body, header band and edge.
pub const GROUP_BODY_ALPHA: u8 = 44;
pub const GROUP_HEADER_ALPHA: u8 = 34;
pub const GROUP_EDGE_ALPHA: u8 = 190;
/// Disabled controls and their text, on every surface.
pub const DISABLED_OPACITY: f32 = 0.5;

thread_local! {
    // Only the window's thread draws, and every test has its own.
    static MODE: Cell<ColorMode> = const { Cell::new(ColorMode::System) };
    static PALETTE: Cell<&'static Palette> = const { Cell::new(&DARK) };
}

/// The palette the current frame is drawn with.
pub fn palette() -> &'static Palette {
    PALETTE.get()
}

/// Uses `mode` from the next frame on. [`install`] comes first.
pub fn choose(ctx: &egui::Context, mode: ColorMode) {
    if MODE.replace(mode) != mode {
        ctx.request_repaint();
    }
}

/// Picks the palette for the frame about to start, so a frame never mixes
/// two. Windows' contrast themes recolor the dark one.
pub(super) fn sync(ctx: &egui::Context) {
    let light = appearance::contrast().is_none() && MODE.get().is_light();
    let next = if light { &LIGHT } else { &DARK };
    if palette() != next {
        PALETTE.set(next);
        apply(ctx);
    }
}

/// The spacing scale, in points. 4 separates items in a group, 8 related
/// controls, 12 rows, 16 sections, 24 a window's margin and its footer.
pub mod space {
    pub const XXS: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// The type scale, in points. Labels are `BODY` SemiBold and section labels
/// `CAPTION` SemiBold in the muted colour.
pub mod font_size {
    /// Every window title (SemiBold).
    pub const TITLE: f32 = 20.0;
    /// Topic, release and item headings (SemiBold).
    pub const HEADING: f32 = 15.0;
    pub const BODY: f32 = 13.0;
    /// Secondary text, notes and footer messages.
    pub const CAPTION: f32 = 12.0;
    /// Scale ticks only.
    pub const MICRO: f32 = 11.0;
    pub const MONO: f32 = 12.0;
}

/// Buttons, fields, hover fills and keycaps.
pub const RADIUS_CONTROL: f32 = 3.0;
/// Windows, menus, dropdowns, tooltips and nodes.
pub const RADIUS_SURFACE: f32 = 6.0;

/// Title bar, toolbar and inline buttons.
pub const CONTROL_SMALL: f32 = 26.0;
/// Buttons in windows and banners.
pub const CONTROL: f32 = 32.0;

pub fn popup_shadow() -> egui::Shadow {
    egui::Shadow { offset: [0, 4], blur: 12, spread: 0, color: popup_shade() }
}

/// The fill of a flat button, or a row that acts as one, while it is pressed.
/// Windows contrast themes draw `control_border` like text, which would hide
/// the label.
pub fn pressed_fill() -> Color32 {
    if crate::appearance::contrast().is_some() { button_hover() } else { control_border() }
}

/// The shadow of a node at canvas zoom `scale`.
pub fn node_shadow(scale: f32) -> egui::Shadow {
    egui::Shadow { offset: [0, (3.0 * scale).round() as i8], blur: (10.0 * scale).round() as u8, spread: 0, color: node_shade() }
}

pub fn dialog_shadow() -> egui::Shadow {
    egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: dialog_shade() }
}

/// A group's color in the palette in use.
pub fn group_color(color: &crate::frames::FrameColor) -> Color32 {
    let [red, green, blue] = if palette().is_light { color.accent_on_light } else { color.accent };
    Color32::from_rgb(red, green, blue)
}

/// The mark that reads on a button or point filled with `fill`.
pub fn ink_on(fill: Color32) -> Color32 {
    if fill == bypass() { bypass_ink() } else { ink() }
}

pub fn header_color(header: crate::graph::catalog::Header) -> Color32 {
    use crate::graph::catalog::Header;
    match header {
        Header::Input => header_input(),
        Header::Output => header_output(),
        Header::Processor => header_processor(),
        Header::Utility => header_utility(),
        Header::Controller => header_controller(),
    }
}

/// Socket colour (`SocketBrushKey`).
pub fn socket_color(kind: &str, output: bool, port: &str, node_kind: Option<&str>) -> Color32 {
    match kind {
        "control" => node_control(),
        "sidechain" => node_sidechain(),
        _ if output && port == "wet" && matches!(node_kind, Some("reverb" | "echo")) => node_effect_return(),
        _ => node_audio(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    SemiBold,
    Mono,
}

pub fn family(weight: Weight) -> FontFamily {
    match weight {
        Weight::Regular => FontFamily::Proportional,
        Weight::Medium => FontFamily::Name("plex-medium".into()),
        Weight::SemiBold => FontFamily::Name("plex-semibold".into()),
        Weight::Mono => FontFamily::Monospace,
    }
}

/// A font at `size` points. Sizes are quantised to quarter points so a
/// continuously zoomed canvas reuses a bounded set of glyph rasterisations.
pub fn font(size: f32, weight: Weight) -> FontId {
    FontId::new((size * 4.0).round().max(4.0) / 4.0, family(weight))
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let regular = include_bytes!("../../assets/fonts/IBM-Plex-Sans-Regular.ttf");
    let medium = include_bytes!("../../assets/fonts/IBM-Plex-Sans-Medium.ttf");
    let semibold = include_bytes!("../../assets/fonts/IBM-Plex-Sans-SemiBold.ttf");
    let mono = include_bytes!("../../assets/fonts/IBM-Plex-Mono-Regular.ttf");
    fonts.font_data.insert("plex".into(), Arc::new(FontData::from_static(regular)));
    fonts.font_data.insert("plex-medium".into(), Arc::new(FontData::from_static(medium)));
    fonts.font_data.insert("plex-semibold".into(), Arc::new(FontData::from_static(semibold)));
    fonts.font_data.insert("plex-mono".into(), Arc::new(FontData::from_static(mono)));
    // Keep egui's bundled fonts as fallbacks for symbols Plex lacks.
    let fallbacks: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |primary: &str| -> Vec<String> {
        let mut list = vec![primary.to_owned()];
        list.extend(fallbacks.iter().cloned());
        list
    };
    fonts.families.insert(FontFamily::Proportional, with("plex"));
    fonts.families.insert(FontFamily::Name("plex-medium".into()), with("plex-medium"));
    fonts.families.insert(FontFamily::Name("plex-semibold".into()), with("plex-semibold"));
    let mut monospace = vec!["plex-mono".to_owned()];
    monospace.extend(fallbacks.iter().cloned());
    fonts.families.insert(FontFamily::Monospace, monospace);
    ctx.set_fonts(fonts);
    ctx.add_plugin(super::contrast::ContrastPlugin::default());
    ctx.all_styles_mut(|style| {
        use egui::{FontId as F, TextStyle};
        style.text_styles = [
            (TextStyle::Small, F::new(font_size::MICRO, FontFamily::Proportional)),
            (TextStyle::Body, F::new(font_size::BODY, FontFamily::Proportional)),
            (TextStyle::Button, F::new(font_size::BODY, FontFamily::Proportional)),
            (TextStyle::Heading, F::new(font_size::HEADING, family(Weight::SemiBold))),
            (TextStyle::Monospace, F::new(font_size::MONO, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(space::S, space::XS);
        style.spacing.interact_size.y = CONTROL_SMALL;
        // Popups and tooltips share one padding.
        style.spacing.menu_margin = egui::Margin::symmetric(space::M as i8, space::S as i8);
        style.interaction.tooltip_delay = 0.4;
        // Popups size to their content; the window still constrains them.
        style.spacing.default_area_size = egui::vec2(4096.0, 4096.0);
        style.interaction.show_tooltips_only_when_still = false;
    });
    apply(ctx);
}

/// Hands the palette in use to egui and to the window's own frame.
fn apply(ctx: &egui::Context) {
    let is_light = palette().is_light;
    ctx.set_theme(if is_light { egui::Theme::Light } else { egui::Theme::Dark });
    ctx.all_styles_mut(|style| {
        let visuals = &mut style.visuals;
        // The base also decides how the edges of letters are blended.
        *visuals = if is_light { egui::Visuals::light() } else { egui::Visuals::dark() };
        if is_light {
            visuals.text_cursor.stroke.color = focus();
        }
        visuals.override_text_color = Some(text());
        visuals.panel_fill = window();
        // Tooltips and egui popups share the menu surface.
        visuals.window_fill = panel();
        visuals.window_stroke = egui::Stroke::new(1.0, border_strong());
        visuals.popup_shadow = popup_shadow();
        visuals.extreme_bg_color = well();
        visuals.faint_bg_color = panel();
        visuals.code_bg_color = well();
        visuals.selection.bg_fill = accent().gamma_multiply(0.35);
        visuals.selection.stroke = egui::Stroke::new(1.0, focus());
        visuals.hyperlink_color = accent();
        visuals.warn_fg_color = meter_mid();
        visuals.error_fg_color = alert_text();
        visuals.menu_corner_radius = egui::CornerRadius::same(RADIUS_SURFACE as u8);
        visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_SURFACE as u8);
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = panel();
        widgets.noninteractive.weak_bg_fill = panel();
        widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, border());
        widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, text());
        for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
            state.corner_radius = egui::CornerRadius::same(RADIUS_CONTROL as u8);
            state.fg_stroke = egui::Stroke::new(1.0, text());
            state.bg_stroke = egui::Stroke::new(1.0, border_strong());
            state.expansion = 0.0;
        }
        widgets.inactive.weak_bg_fill = button_face();
        widgets.inactive.bg_fill = button_face();
        widgets.hovered.weak_bg_fill = button_hover();
        widgets.hovered.bg_fill = button_hover();
        widgets.hovered.bg_stroke = egui::Stroke::new(1.0, muted());
        widgets.active.weak_bg_fill = well();
        widgets.active.bg_fill = well();
        widgets.open.weak_bg_fill = well();
        widgets.open.bg_fill = well();
    });
}

/// Linear interpolation in sRGB space (WPF `SRgbLinearInterpolation`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()), lerp(a.a(), b.a()))
}

pub fn with_opacity(color: Color32, opacity: f32) -> Color32 {
    color.gamma_multiply(opacity.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::contrast::ratio;

    fn contrast(a: Color32, b: Color32) -> f32 {
        let rgb = |color: Color32| [color.r(), color.g(), color.b()];
        ratio(rgb(a), rgb(b))
    }

    fn check(pairs: &[(&str, Color32, &str, Color32)], least: f32, palette: &Palette) {
        for (name, mark, on, surface) in pairs {
            let found = contrast(*mark, *surface);
            assert!(found >= least, "{name} on {on} (light: {}): {found:.2}, needs {least}", palette.is_light);
        }
    }

    /// WCAG AA: 4.5:1 for words.
    #[test]
    fn words_read_on_every_surface_of_both_palettes() {
        for p in [&DARK, &LIGHT] {
            for (on, surface) in [("window", p.window), ("panel", p.panel), ("well", p.well), ("canvas", p.canvas), ("button", p.button_face), ("hover", p.button_hover)] {
                check(&[("text", p.text, on, surface), ("muted", p.muted, on, surface), ("alert", p.alert_text, on, surface), ("accent", p.accent, on, surface)], 4.5, p);
            }
            for (on, surface) in [("input", p.header_input), ("output", p.header_output), ("processor", p.header_processor), ("utility", p.header_utility), ("controller", p.header_controller)] {
                check(&[("text", p.text, on, surface)], 7.0, p);
            }
            for (on, surface) in [("window", p.window), ("panel", p.panel)] {
                check(&[("quit", p.mute, on, surface), ("node warning", p.meter_high, on, surface)], 4.5, p);
            }
            check(
                &[
                    ("primary button", p.brand_action_text, "brand", p.brand_action),
                    ("primary button", p.brand_action_text, "brand hover", p.brand_hover),
                    ("Muted", p.ink, "mute", p.mute),
                    ("Bypass", p.bypass_ink, "bypass", p.bypass),
                    ("Mono", p.ink, "accent", p.accent),
                    ("band number", p.ink, "selected", p.node_selected),
                ],
                4.5,
                p,
            );
        }
    }

    /// WCAG AA: 3:1 for what a control or graph needs to be understood.
    #[test]
    fn cables_edges_and_marks_stand_out_in_both_palettes() {
        for p in [&DARK, &LIGHT] {
            for (on, surface) in [("canvas", p.canvas), ("panel", p.panel)] {
                check(
                    &[
                        ("audio", p.node_audio, on, surface),
                        ("control", p.node_control, on, surface),
                        ("sidechain", p.node_sidechain, on, surface),
                        ("effect return", p.node_effect_return, on, surface),
                        ("selection", p.node_selected, on, surface),
                        ("focus", p.focus, on, surface),
                    ],
                    3.0,
                    p,
                );
            }
            check(&[("edge", p.border_strong, "window", p.window), ("low", p.meter_low, "meter", p.meter_well), ("high", p.meter_high, "meter", p.meter_well)], 2.9, p);
            // Cable kinds stay apart from each other.
            let kinds = [p.node_audio, p.node_control, p.node_sidechain, p.node_effect_return];
            for (i, a) in kinds.iter().enumerate() {
                for b in &kinds[i + 1..] {
                    let distance: u32 = (0..3).map(|k| u32::from(a[k].abs_diff(b[k]))).sum();
                    assert!(distance > 60, "{a:?} and {b:?}");
                }
            }
        }
        for color in &crate::frames::PALETTE {
            let [r, g, b] = color.accent_on_light;
            assert!(contrast(Color32::from_rgb(r, g, b), LIGHT.canvas) >= 3.0, "group {}", color.name);
        }
    }

    #[test]
    fn a_chosen_mode_starts_with_the_next_whole_frame() {
        let ctx = egui::Context::default();
        install(&ctx);
        choose(&ctx, ColorMode::Dark);
        let frame = || {
            let mut seen = None;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let before = palette().is_light;
                choose(ui.ctx(), ColorMode::Light);
                assert_eq!(palette().is_light, before, "a frame never mixes two palettes");
                seen = Some((palette().is_light, ui.visuals().dark_mode, ui.visuals().panel_fill, ui.ctx().theme()));
            });
            output.textures_delta.clear();
            seen.unwrap()
        };
        assert_eq!(frame(), (false, true, DARK.window, egui::Theme::Dark));
        assert_eq!(frame(), (true, false, LIGHT.window, egui::Theme::Light));
        choose(&ctx, ColorMode::Dark);
        sync(&ctx);
        assert_eq!(palette(), &DARK);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
    }
}
