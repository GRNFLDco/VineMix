//! Windows contrast themes. While one is on, VineMix draws with its dark
//! palette ([`theme::DARK`]) and this replaces each colour as the finished
//! frame leaves egui, so no surface can be missed.
//!
//! Surfaces take the theme's window colour, text and edges its text colour,
//! and the selection and primary buttons its highlight pair. Colours that
//! carry meaning (cable kinds, meter zones, Mute and warnings) keep their hue
//! and are darkened or lightened until they stand out.

use eframe::egui::{self, Color32};

use super::theme;
use crate::appearance::{self, ContrastTheme};

/// WCAG AA for text.
const READABLE: f32 = 4.5;

#[derive(Debug, Default)]
pub struct ContrastPlugin {
    /// A theme to use whatever Windows says, for tests.
    pub forced: Option<ContrastTheme>,
}

impl egui::Plugin for ContrastPlugin {
    fn debug_name(&self) -> &'static str {
        "Windows contrast theme"
    }

    fn input_hook(&mut self, ctx: &egui::Context, _input: &mut egui::RawInput) {
        theme::sync(ctx);
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        let Some(contrast) = self.forced.or_else(appearance::contrast) else { return };
        for clipped in &mut output.shapes {
            recolor(contrast, &mut clipped.shape);
        }
    }
}

fn recolor(contrast: ContrastTheme, shape: &mut egui::Shape) {
    if let egui::Shape::Vec(shapes) = shape {
        shapes.iter_mut().for_each(|shape| recolor(contrast, shape));
        return;
    }
    // Translucent black is a shadow or a dimmed background as an area, but
    // as a line it is the gap that sets a cable apart from one it crosses.
    let line = matches!(shape, egui::Shape::Path(_) | egui::Shape::LineSegment { .. } | egui::Shape::CubicBezier(_) | egui::Shape::QuadraticBezier(_));
    egui::epaint::shape_transform::adjust_colors(shape, move |color| {
        *color = if line && is_shade(*color) { Color32::from_rgba_unmultiplied(contrast.window[0], contrast.window[1], contrast.window[2], color.a()) } else { translate(contrast, *color) };
    });
}

fn is_shade(color: Color32) -> bool {
    !matches!(color.a(), 0 | 255) && color.r() == 0 && color.g() == 0 && color.b() == 0
}

/// The colour behind everything, for the renderer to clear with.
pub fn clear_color() -> [f32; 4] {
    appearance::contrast().map_or(theme::window(), |contrast| translate(contrast, theme::DARK.window)).to_normalized_gamma_f32()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Surface,
    /// Between surface and text, for marks behind the content.
    Quiet,
    Text,
    Highlight,
    HighlightText,
    /// Means something by its hue.
    Accent,
}

const ROLES: &[(Color32, Role)] = &[
    (theme::DARK.brand_action, Role::Highlight),
    (theme::DARK.brand_hover, Role::Highlight),
    (theme::DARK.brand_action_text, Role::HighlightText),
    (theme::DARK.focus, Role::Highlight),
    (theme::DARK.border, Role::Text),
    (theme::DARK.control_border, Role::Text),
    (theme::DARK.border_strong, Role::Text),
    (theme::DARK.node_outline, Role::Text),
    (theme::DARK.button_hover, Role::Quiet),
    (theme::DARK.grid, Role::Quiet),
    (theme::DARK.dial_track, Role::Quiet),
    (theme::DARK.meter_unlit, Role::Quiet),
    (theme::DARK.canvas_overview, Role::Quiet),
    (theme::DARK.header_input, Role::Surface),
    (theme::DARK.header_output, Role::Surface),
    (theme::DARK.header_processor, Role::Surface),
    (theme::DARK.header_utility, Role::Surface),
    (theme::DARK.header_controller, Role::Surface),
    (theme::DARK.node_control, Role::Text),
    (theme::DARK.caption_close, Role::Accent),
];

fn role([r, g, b]: [u8; 3]) -> Role {
    // Fading a colour costs it a little precision.
    let near = |known: Color32| [(r, known.r()), (g, known.g()), (b, known.b())].iter().all(|(x, y)| x.abs_diff(*y) <= 2);
    if let Some((_, role)) = ROLES.iter().find(|(known, _)| near(*known)) {
        return *role;
    }
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    if high < 0x48 {
        Role::Surface
    } else if u32::from(high - low) * 100 / u32::from(high) >= 20 {
        Role::Accent
    } else {
        Role::Text
    }
}

fn translate(contrast: ContrastTheme, color: Color32) -> Color32 {
    let alpha = color.a();
    // egui fills the placeholder in later; shadows and scrims stay dark.
    if alpha == 0 || color == Color32::PLACEHOLDER || is_shade(color) {
        return color;
    }
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    let [red, green, blue] = match role([r, g, b]) {
        Role::Surface => contrast.window,
        Role::Quiet => blend(contrast.window, contrast.text, 0.3),
        Role::Text => contrast.text,
        Role::Highlight => contrast.highlight,
        Role::HighlightText => contrast.highlight_text,
        Role::Accent => readable(contrast, [r, g, b]),
    };
    Color32::from_rgba_unmultiplied(red, green, blue, alpha)
}

/// `color` until it reads on the window: darker on a light one, which keeps
/// its hue in full, and mixed with white on a dark one.
fn readable(contrast: ContrastTheme, color: [u8; 3]) -> [u8; 3] {
    let end = if contrast.is_light() { [0; 3] } else { [255; 3] };
    (0..=20u8)
        .map(|step| blend(color, end, f32::from(step) / 20.0))
        .find(|candidate| ratio(*candidate, contrast.window) >= READABLE)
        .unwrap_or(contrast.text)
}

fn blend(a: [u8; 3], b: [u8; 3], amount: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * amount).round() as u8)
}

/// WCAG contrast ratio, 1 to 21.
pub(super) fn ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let luminance = |color: [u8; 3]| {
        let [r, g, b] = color.map(|channel| {
            let value = f32::from(channel) / 255.0;
            if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows' four themes, and the plain pairs.
    fn themes() -> [ContrastTheme; 6] {
        let theme = |window, text, highlight, highlight_text| ContrastTheme { window, text, highlight, highlight_text };
        [
            ContrastTheme::DARK,
            ContrastTheme::LIGHT,
            theme([0x20, 0x20, 0x20], [255; 3], [0x8E, 0xE3, 0xF0], [0x26, 0x3B, 0x50]),
            theme([0xFF, 0xFA, 0xEF], [0x3D, 0x3D, 0x3D], [0x90, 0x39, 0x09], [0xFF, 0xF5, 0xE3]),
            theme([0x2D, 0x32, 0x36], [255; 3], [0xA1, 0xBF, 0xDE], [0x21, 0x2D, 0x3B]),
            theme([0; 3], [255; 3], [0xD6, 0xB4, 0xFD], [0x2B, 0x2B, 0x2B]),
        ]
    }

    fn shown(contrast: ContrastTheme, color: Color32) -> [u8; 3] {
        let [r, g, b, _] = translate(contrast, color).to_srgba_unmultiplied();
        [r, g, b]
    }

    #[test]
    fn everything_drawn_on_a_surface_reads_in_every_theme() {
        let surfaces = [
            theme::DARK.window, theme::DARK.panel, theme::DARK.well, theme::DARK.button_face, theme::DARK.meter_well,
            theme::DARK.canvas, theme::DARK.header_input, theme::DARK.header_output, theme::DARK.header_processor, theme::DARK.header_utility, theme::DARK.header_controller,
        ];
        let foregrounds = [
            theme::DARK.text, theme::DARK.muted, theme::DARK.alert_text, theme::DARK.accent, theme::DARK.mute, theme::DARK.meter_low, theme::DARK.meter_mid, theme::DARK.meter_high,
            theme::DARK.node_control, theme::DARK.node_sidechain, theme::DARK.node_effect_return, theme::DARK.border, theme::DARK.border_strong, theme::DARK.node_outline,
            theme::DARK.caption_close, theme::DARK.focus,
        ];
        for contrast in themes() {
            for surface in surfaces {
                assert_eq!(shown(contrast, surface), contrast.window, "{surface:?}");
                for foreground in foregrounds {
                    let found = ratio(shown(contrast, foreground), contrast.window);
                    assert!(found >= READABLE, "{foreground:?} on {contrast:?}: {found}");
                }
            }
            assert!(ratio(shown(contrast, theme::DARK.brand_action_text), shown(contrast, theme::DARK.brand_action)) >= READABLE);
            // Dark ink on a lit Mute or Bypass button.
            for lit in [theme::DARK.mute, theme::DARK.meter_mid, theme::DARK.accent] {
                assert!(ratio(shown(contrast, theme::DARK.ink), shown(contrast, lit)) >= READABLE);
            }
        }
    }

    #[test]
    fn the_gap_around_a_cable_takes_the_window_colour() {
        let shade = Color32::from_black_alpha(140);
        for contrast in themes() {
            let mut cable = egui::Shape::Vec(vec![egui::Shape::line_segment([egui::Pos2::ZERO, egui::pos2(9.0, 9.0)], egui::Stroke::new(4.0, shade))]);
            recolor(contrast, &mut cable);
            let egui::Shape::Vec(shapes) = cable else { unreachable!() };
            let egui::Shape::LineSegment { stroke, .. } = &shapes[0] else { unreachable!() };
            let [r, g, b] = contrast.window;
            assert_eq!(stroke.color, Color32::from_rgba_unmultiplied(r, g, b, 140), "{contrast:?}");

            let mut scrim = egui::Shape::rect_filled(egui::Rect::EVERYTHING, 0.0, shade);
            recolor(contrast, &mut scrim);
            let egui::Shape::Rect(scrim) = scrim else { unreachable!() };
            assert_eq!(scrim.fill, shade, "a dimmed background stays dark");
        }
    }

    #[test]
    fn colours_that_mean_something_stay_apart() {
        for contrast in themes() {
            let kinds = [theme::DARK.accent, theme::DARK.mute, theme::DARK.meter_mid, theme::DARK.node_sidechain, theme::DARK.node_effect_return].map(|c| shown(contrast, c));
            for (i, a) in kinds.iter().enumerate() {
                for b in &kinds[i + 1..] {
                    let distance: u32 = (0..3).map(|k| u32::from(a[k].abs_diff(b[k]))).sum();
                    assert!(distance > 40, "{a:?} and {b:?} in {contrast:?}");
                }
            }
            assert_ne!(shown(contrast, theme::DARK.node_selected), shown(contrast, theme::DARK.node_outline), "a selected node");
        }
    }

    #[test]
    fn faded_colours_keep_their_role_and_shadows_stay() {
        let contrast = ContrastTheme::LIGHT;
        let faded = translate(contrast, theme::with_opacity(theme::DARK.text, theme::DISABLED_OPACITY));
        assert_eq!((faded.r(), faded.g(), faded.b()), (0, 0, 0));
        assert!((120..=136).contains(&faded.a()));
        assert_eq!(translate(contrast, theme::DARK.scrim), theme::DARK.scrim);
        assert_eq!(translate(contrast, Color32::PLACEHOLDER), Color32::PLACEHOLDER);
        assert_eq!(translate(contrast, Color32::TRANSPARENT), Color32::TRANSPARENT);
    }

    #[test]
    fn a_finished_frame_is_redrawn_in_the_theme() {
        let draw = |forced: Option<ContrastTheme>| {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            ctx.plugin::<ContrastPlugin>().lock().forced = forced;
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 100.0));
            let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
                ui.painter().rect_filled(screen, 0.0, theme::DARK.panel);
                ui.painter().line_segment([screen.left_top(), screen.right_bottom()], egui::Stroke::new(1.0, theme::DARK.border));
            });
            output.textures_delta.clear();
            let colors = |shape: &egui::Shape| match shape {
                egui::Shape::Rect(rect) => Some(rect.fill),
                egui::Shape::LineSegment { stroke, .. } => Some(stroke.color),
                _ => None,
            };
            output.shapes.iter().filter_map(|s| colors(&s.shape)).collect::<Vec<_>>()
        };
        let plain = draw(None);
        assert!(plain.contains(&theme::DARK.panel) && plain.contains(&theme::DARK.border));
        let light = draw(Some(ContrastTheme::LIGHT));
        assert!(light.contains(&Color32::WHITE) && light.contains(&Color32::BLACK) && !light.contains(&theme::DARK.panel), "{light:?}");
    }
}
