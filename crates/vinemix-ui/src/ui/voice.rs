//! The two-axis voice pad: Warm ↔ Bright across, Natural ↔ Broadcast
//! character upward, neutral at the bottom center.

use crate::ui::widgets::Tip as _;
use eframe::egui::{self, Align2, Key, Pos2, Rect, Sense, Stroke, Vec2};

use super::dial;
use super::node_view::ItemCtx;
use super::theme::{self, Weight};

#[derive(Clone, Debug, Default)]
pub struct VoiceState {
    dragging: bool,
    last: Pos2,
}

fn pad_bounds(size: Vec2) -> Rect {
    let side = (size.x - 30.0).min(size.y - 88.0).max(1.0);
    Rect::from_min_size(Pos2::new((size.x - side - 24.0) / 2.0, (size.y - side - 84.0) / 2.0), Vec2::new(side + 24.0, side + 84.0))
}

fn travel_bounds(size: Vec2) -> Rect {
    let b = pad_bounds(size);
    Rect::from_min_size(Pos2::new(b.left() + 12.0, b.top() + 42.0), Vec2::new(b.width() - 24.0, b.height() - 84.0))
}

pub fn description(tone: f64, ambience: f64) -> String {
    if tone == 0.0 && ambience == 0.0 {
        return "Neutral".into();
    }
    let tone_text = if tone == 0.0 {
        "Balanced".to_owned()
    } else {
        format!("{} {}%", if tone < 0.0 { "Warm" } else { "Bright" }, dial::format_number(tone.abs() * 100.0, "0.#"))
    };
    let character = if ambience == 0.0 { "Natural".to_owned() } else { format!("Broadcast {}%", dial::format_number(ambience * 100.0, "0.#")) };
    format!("{tone_text} · {character}")
}

pub fn show(ctx: &mut ItemCtx<'_, '_>, world: Rect) {
    let s = ctx.s;
    let node = ctx.node;
    let screen = ctx.screen(world);
    let size = world.size();
    let travel = travel_bounds(size);
    let bounds = pad_bounds(size);
    let to_screen = |p: Pos2| screen.min + p.to_vec2() * s;
    let to_local = |p: Pos2| ((p - screen.min) / s).to_pos2();
    let enabled = ctx.env.can_edit;
    let tone = node.voice_color.tone.clamp(-1.0, 1.0);
    let ambience = node.voice_color.ambience.clamp(0.0, 1.0);
    let handle = |tone: f64, ambience: f64| {
        Pos2::new(travel.left() + ((tone + 1.0) * 0.5) as f32 * travel.width(), travel.bottom() - ambience as f32 * travel.height())
    };
    let id = ctx.id.with("voice");
    let response = ctx.ui.interact(screen, id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let adjustment = travel.expand(10.0);
    let mut next: Option<(f64, f64)> = None;
    let mut started = false;
    let mut ended = false;
    let mut cancelled = false;
    let state = &mut ctx.runtime.voice;
    let set = |t: f64, a: f64| -> Option<(f64, f64)> {
        let (t, a) = (t.clamp(-1.0, 1.0), a.clamp(0.0, 1.0));
        (t != tone || a != ambience).then_some((t, a))
    };
    if enabled {
        if response.double_clicked() {
            if response.interact_pointer_pos().is_some_and(|p| adjustment.contains(to_local(p))) {
                if state.dragging {
                    state.dragging = false;
                    ended = true;
                }
                next = set(0.0, 0.0);
            }
        } else if response.is_pointer_button_down_on() && ctx.ui.input(|i| i.pointer.primary_pressed()) {
            if let Some(origin) = ctx.ui.input(|i| i.pointer.press_origin()) {
                let point = to_local(origin);
                if adjustment.contains(point) {
                    response.request_focus();
                    if !state.dragging {
                        started = true;
                    }
                    state.dragging = true;
                    state.last = point;
                    if point.distance(handle(tone, ambience)) > 12.0 {
                        next = set(
                            f64::from((point.x - travel.left()) / travel.width()) * 2.0 - 1.0,
                            f64::from((travel.bottom() - point.y) / travel.height()),
                        );
                    }
                }
            }
        }
        // Taking the key keeps the canvas or an open window from also acting
        // on it. The pad moves again when the button is pressed again.
        if state.dragging && ctx.ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            state.dragging = false;
            cancelled = true;
            next = None;
        }
        if state.dragging {
            if let Some(pointer) = ctx.ui.input(|i| i.pointer.latest_pos()) {
                let point = to_local(pointer);
                let delta = point - state.last;
                state.last = point;
                if delta != Vec2::ZERO {
                    let share = dial::fine_factor(ctx.ui.input(|i| i.modifiers.shift));
                    let (t, a) = next.unwrap_or((tone, ambience));
                    next = set(t + f64::from(delta.x / travel.width()) * 2.0 * share, a - f64::from(delta.y / travel.height()) * share).or(next);
                }
            }
            if !ctx.ui.input(|i| i.pointer.primary_down()) {
                state.dragging = false;
                ended = true;
            }
        }
        if response.has_focus() {
            // Arrows adjust the pad; without this they would also move focus
            // to a neighboring control after the first step. Escape cancels
            // a drag before it leaves the pad.
            ctx.ui.memory_mut(|m| {
                m.set_focus_lock_filter(id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: state.dragging });
            });
            let (shift, blocked) = ctx.ui.input(|i| (i.modifiers.shift, i.modifiers.ctrl || i.modifiers.alt || i.modifiers.mac_cmd));
            if !blocked {
                let step = 0.01 * dial::fine_factor(shift);
                let pressed = |k: Key| ctx.ui.input(|i| i.key_pressed(k));
                let (t, a) = next.unwrap_or((tone, ambience));
                if pressed(Key::ArrowLeft) {
                    next = set(t - step, a);
                } else if pressed(Key::ArrowRight) {
                    next = set(t + step, a);
                } else if pressed(Key::ArrowDown) {
                    next = set(t, a - step);
                } else if pressed(Key::ArrowUp) {
                    next = set(t, a + step);
                } else if pressed(Key::Home) {
                    next = set(0.0, 0.0);
                }
            }
        }
    }
    let dragging = state.dragging;
    let (shown_tone, shown_ambience) = next.unwrap_or((tone, ambience));
    let painter = ctx.ui.painter().clone();
    let focused = response.has_focus();
    painter.rect(
        Rect::from_min_max(to_screen(bounds.min), to_screen(bounds.max)),
        theme::RADIUS_CONTROL * s,
        theme::well(),
        Stroke::new(if focused { 1.5 } else { 1.0 } * s, if focused { theme::focus() } else { theme::control_border() }),
        egui::StrokeKind::Middle,
    );
    let dim = if node.bypass || !enabled { theme::DISABLED_OPACITY } else { 1.0 };
    for fraction in [0.25f32, 0.5, 0.75] {
        let x = travel.left() + travel.width() * fraction;
        let y = travel.top() + travel.height() * fraction;
        let color = theme::with_opacity(theme::control_border(), if fraction == 0.5 { 0.9 } else { 0.55 } * dim);
        painter.line_segment([to_screen(Pos2::new(x, travel.top())), to_screen(Pos2::new(x, travel.bottom()))], Stroke::new(s, color));
        painter.line_segment([to_screen(Pos2::new(travel.left(), y)), to_screen(Pos2::new(travel.right(), y))], Stroke::new(s, color));
    }
    painter.rect_stroke(
        Rect::from_min_max(to_screen(travel.min), to_screen(travel.max)),
        0.0,
        Stroke::new(s, theme::with_opacity(theme::control_border(), 0.45 * dim)),
        egui::StrokeKind::Middle,
    );
    let handle_point = handle(shown_tone, shown_ambience);
    let neutral = Pos2::new(travel.center().x, travel.bottom());
    if handle_point.distance(neutral) >= 23.0 {
        let n = to_screen(neutral);
        let color = theme::with_opacity(theme::muted(), 0.7 * dim);
        let d = 3.0 * s;
        painter.add(egui::Shape::closed_line(
            vec![n + Vec2::new(0.0, -d), n + Vec2::new(d, 0.0), n + Vec2::new(0.0, d), n + Vec2::new(-d, 0.0)],
            Stroke::new(s, color),
        ));
    }
    let h = to_screen(handle_point);
    painter.line_segment([to_screen(Pos2::new(handle_point.x, travel.bottom())), h], Stroke::new(s, theme::with_opacity(theme::accent(), 0.3 * dim)));
    super::widgets::circle(&painter, h, 9.0 * s, theme::with_opacity(theme::well(), dim), Stroke::new(2.0 * s, theme::with_opacity(theme::accent(), dim)));
    painter.circle_filled(h, 3.0 * s, theme::with_opacity(theme::accent(), dim));
    // The ends of the two axes, each as far from the field as the others.
    let ends = [
        (travel.center_top() - Vec2::new(0.0, 14.0), Align2::CENTER_BOTTOM, "Broadcast"),
        (travel.left_bottom() + Vec2::new(0.0, 14.0), Align2::LEFT_TOP, "Warm"),
        (travel.center_bottom() + Vec2::new(0.0, 14.0), Align2::CENTER_TOP, "Natural"),
        (travel.right_bottom() + Vec2::new(0.0, 14.0), Align2::RIGHT_TOP, "Bright"),
    ];
    for (at, align, label) in ends {
        painter.text(to_screen(at), align, label, theme::font(theme::font_size::CAPTION * s, Weight::Regular), theme::muted());
    }
    // A painted control has no semantics of its own: give assistive
    // technology its name, its current character as the value and how to
    // operate it. (The Tone and Character dials below set the same values
    // one axis at a time.)
    response.widget_info(|| egui::WidgetInfo {
        current_text_value: Some(description(shown_tone, shown_ambience)),
        ..egui::WidgetInfo::labeled(egui::accesskit::Role::Slider, enabled, "Voice Color pad")
    });
    let response = response.tip_described(
        format!("Voice Color\nAcross · Warm to Bright. Up · Natural to Broadcast.\n{}", description(shown_tone, shown_ambience)),
        "Two-axis control. Left and Right arrows move Tone from warm to bright; Up and Down arrows move Character from natural to broadcast. Hold Shift for fine steps. Home returns to Neutral. Escape cancels a drag.",
    );
    if response.hovered() && enabled {
        ctx.ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    if dragging {
        ctx.runtime.editing = true;
    }
    if started {
        ctx.begin_gesture();
    }
    if cancelled {
        ctx.cancel_gesture();
    }
    if let Some((t, a)) = next {
        ctx.edit(move |n| {
            n.voice_color.tone = t;
            n.voice_color.ambience = a;
        });
    }
    if ended {
        ctx.end_gesture();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph;
    use crate::ui::node_view::layout_tests::Stage;

    /// The pad and its handle at the neutral position, on screen.
    fn neutral(stage: &Stage) -> Pos2 {
        let pad = stage.rect_of("Voice Color pad");
        pad.min + travel_bounds(pad.size()).center_bottom().to_vec2()
    }

    fn drag(stage: &mut Stage, from: Pos2) {
        stage.press(from);
        for distance in [20.0, 40.0, 60.0] {
            stage.move_to(from + Vec2::new(distance, -distance));
        }
    }

    #[test]
    fn escape_cancels_a_drag_of_the_pad() {
        let mut stage = Stage::new(graph::new_node("voiceColor", 0.0, 0.0));
        let (before, from) = (stage.node.clone(), neutral(&stage));
        drag(&mut stage, from);
        assert!(stage.node.voice_color.tone > 0.0 && stage.node.voice_color.ambience > 0.0, "the drag is live");
        stage.key(Key::Escape);
        assert_eq!(stage.node, before);
        stage.move_to(from + Vec2::new(90.0, -90.0));
        stage.release(from);
        assert_eq!(stage.node, before, "further movement is ignored");
        assert_eq!(stage.gestures(), (1, 1));
    }

    #[test]
    fn shift_makes_the_pad_fine() {
        let color = |modifiers: egui::Modifiers| {
            let mut stage = Stage::new(graph::new_node("voiceColor", 0.0, 0.0));
            let from = neutral(&stage);
            stage.harness.set_modifiers(modifiers);
            drag(&mut stage, from);
            stage.release(from + Vec2::new(60.0, -60.0));
            let dragged = stage.node.voice_color;
            stage.key(Key::ArrowRight);
            (dragged.tone, dragged.ambience, stage.node.voice_color.tone - dragged.tone)
        };
        let (whole, fine) = (color(egui::Modifiers::NONE), color(egui::Modifiers::SHIFT));
        assert!((fine.0 - whole.0 * 0.2).abs() < 1e-6 && (fine.1 - whole.1 * 0.2).abs() < 1e-6, "{fine:?} of {whole:?}");
        assert!((whole.2 - 0.01).abs() < 1e-9 && (fine.2 - 0.002).abs() < 1e-9, "keys: {fine:?} of {whole:?}");
    }

    /// The names of the axes' ends are captions, not a title over the pad.
    #[test]
    fn axis_labels_sit_evenly_around_the_field() {
        let stage = Stage::new(graph::new_node("voiceColor", 0.0, 0.0));
        let pad = stage.rect_of("Voice Color pad");
        let field = travel_bounds(pad.size()).translate(pad.min.to_vec2());
        let label = |name: &str| stage.harness.text_rect(name).unwrap_or_else(|| panic!("{name} is shown"));
        let broadcast = label("Broadcast");
        assert!((field.top() - broadcast.bottom() - 14.0).abs() <= 1.0, "{broadcast:?} above {field:?}");
        for name in ["Warm", "Natural", "Bright"] {
            assert!((label(name).top() - field.bottom() - 14.0).abs() <= 1.0, "{name} below {field:?}");
            assert_eq!(label(name).height(), broadcast.height(), "{name}: the same size");
        }
    }
}
