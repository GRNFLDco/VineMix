//! Shared painted widgets: buttons, selectors with dropdowns, search fields,
//! menus, hover help and elided text.

use eframe::egui::{self, Align2, Color32, FontId, Id, Key, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

use super::theme::{self, Weight};

/// Paints single-line text, elided with `…` to `max_width`.
pub fn text_elided(painter: &egui::Painter, pos: Pos2, align: Align2, text: &str, font: FontId, color: Color32, max_width: f32) -> Rect {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping { max_width: max_width.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = painter.layout_job(job);
    let rect = align.anchor_size(pos, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// Paints wrapped text in `rect.width()`, returning its height.
pub fn text_wrapped(painter: &egui::Painter, rect: Rect, text: &str, font: FontId, color: Color32, align: egui::Align) -> f32 {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, color));
    job.wrap.max_width = rect.width().max(1.0);
    job.halign = align;
    let galley = painter.layout_job(job);
    let x = match align {
        egui::Align::Min => rect.left(),
        egui::Align::Center => rect.center().x,
        egui::Align::Max => rect.right(),
    };
    let height = galley.size().y;
    painter.galley(Pos2::new(x, rect.top()), galley, color);
    height
}

/// A circle whose outline ends at `radius`: egui draws a circle's stroke
/// outside the radius it is given.
pub fn circle(painter: &egui::Painter, center: Pos2, radius: f32, fill: Color32, stroke: Stroke) {
    painter.circle(center, (radius - stroke.width / 2.0).max(0.0), fill, stroke);
}

/// The single-line width of `text`, for auto-sized buttons.
pub fn text_width(ctx: &egui::Context, text: &str, font: FontId) -> f32 {
    ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x)
}

/// Height of wrapped text in `width`.
pub fn wrapped_height(ctx: &egui::Context, text: &str, font: FontId, width: f32) -> f32 {
    ctx.fonts_mut(|fonts| fonts.layout(text.to_owned(), font, Color32::WHITE, width.max(1.0)).size().y)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonStyle {
    pub fill: Color32,
    pub text: Color32,
    pub border: Color32,
    pub border_width: f32,
    pub font_size: f32,
    pub weight: Weight,
    /// Keep the fill on hover (state buttons) and only brighten the border.
    pub keep_fill: bool,
    /// Transparent face with a hover fill only (toolbar and quiet buttons).
    pub flat: bool,
    /// Corner radius at 100%; the window caption buttons are square.
    pub radius: f32,
}

impl ButtonStyle {
    /// The secondary button: a filled face with a visible edge.
    pub fn console(font_size: f32) -> Self {
        Self {
            fill: theme::button_face(),
            text: theme::text(),
            border: theme::border_strong(),
            border_width: 1.0,
            font_size,
            weight: Weight::Regular,
            keep_fill: false,
            flat: false,
            radius: theme::RADIUS_CONTROL,
        }
    }

    /// The quiet button (title bar, toolbar, minor actions): transparent
    /// until hovered.
    pub fn toolbar(font_size: f32) -> Self {
        Self { fill: Color32::TRANSPARENT, border: Color32::TRANSPARENT, border_width: 0.0, flat: true, ..Self::console(font_size) }
    }

    /// A quiet button for a destructive choice.
    pub fn danger(font_size: f32) -> Self {
        Self { text: theme::mute(), ..Self::toolbar(font_size) }
    }

    /// The one filled button of a toolbar (Add).
    pub fn toolbar_primary(font_size: f32) -> Self {
        Self { border: Color32::TRANSPARENT, flat: true, ..Self::primary(font_size) }
    }

    pub fn primary(font_size: f32) -> Self {
        Self { fill: theme::brand_action(), text: theme::brand_action_text(), border: theme::brand_action(), ..Self::console(font_size) }
    }

    pub fn state(on: bool, on_fill: Color32, on_text: Color32, font_size: f32) -> Self {
        if on {
            Self { fill: on_fill, text: on_text, border: on_fill, keep_fill: true, ..Self::console(font_size) }
        } else {
            Self { keep_fill: true, ..Self::console(font_size) }
        }
    }
}

/// A console button in `rect` (screen space). `scale` scales strokes,
/// corner radius and font.
pub fn button(ui: &mut Ui, id: Id, rect: Rect, label: &str, style: ButtonStyle, enabled: bool, scale: f32) -> Response {
    let response = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    // For screen readers; icon buttons label themselves.
    if !label.is_empty() {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, enabled, label));
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let mut fill = style.fill;
    let mut border = style.border;
    let primary = style.fill == theme::brand_action();
    if style.flat {
        if enabled && response.is_pointer_button_down_on() {
            if primary {
                border = theme::brand_action_text();
            } else {
                fill = theme::pressed_fill();
            }
        } else if enabled && response.hovered() {
            fill = if primary { theme::brand_hover() } else { theme::button_hover() };
        }
    } else if enabled && response.is_pointer_button_down_on() {
        if style.keep_fill {
            fill = fill.gamma_multiply(0.8);
        } else if primary {
            // The label is drawn for the green face, so the edge shows the press.
            border = theme::brand_action_text();
        } else {
            fill = theme::well();
        }
    } else if enabled && response.hovered() {
        if style.keep_fill {
            border = theme::text();
        } else if primary {
            fill = theme::brand_hover();
        } else {
            fill = theme::button_hover();
        }
    }
    let opacity = if enabled { 1.0 } else { theme::DISABLED_OPACITY };
    let painter = ui.painter();
    let radius = style.radius * scale;
    let border_width = if style.flat && primary { 1.0 } else { style.border_width };
    painter.rect(
        rect,
        radius,
        theme::with_opacity(fill, opacity),
        Stroke::new(border_width * scale, theme::with_opacity(border, opacity)),
        egui::StrokeKind::Inside,
    );
    text_elided(
        painter,
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::font(style.font_size * scale, style.weight),
        theme::with_opacity(style.text, opacity),
        rect.width() - 6.0 * scale,
    );
    if response.has_focus() {
        // On a colored face the ring is drawn like the label, which reads there.
        let colored = primary || (style.keep_fill && style.fill != theme::button_face());
        let ring = if colored { style.text } else { theme::focus() };
        painter.rect_stroke(rect.shrink(2.0 * scale), 2.0 * scale, Stroke::new(scale.max(1.0), ring), egui::StrokeKind::Inside);
    }
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Whether Enter was pressed in the single-line field `response` this frame.
/// egui gives up a field's focus as it handles Enter, so `has_focus` alone
/// never sees the key.
pub fn enter_pressed(ui: &Ui, response: &Response) -> bool {
    (response.has_focus() || response.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter))
}

/// A child `Ui` exactly covering `rect` for an inline text field on the
/// canvas: the theme's minimum interactive height is lifted so the field
/// fits the scaled box at every zoom.
pub fn field_ui(ui: &mut Ui, rect: Rect) -> Ui {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.spacing_mut().interact_size = Vec2::ZERO;
    child
}

/// One dropdown entry.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// Stable identity of the entry (endpoint ID, process identity, fixed
    /// option name). An open list tracks its highlight by this key, never by
    /// position: live inventories shrink and reorder between frames.
    pub key: String,
    pub label: String,
    pub enabled: bool,
    pub help: String,
}

impl Choice {
    /// An always-enabled entry of a fixed list, identified by its label.
    pub fn fixed(label: &str) -> Self {
        Self { key: label.to_owned(), label: label.to_owned(), enabled: true, help: String::new() }
    }
}

/// The entry an open list highlights: the remembered key if that entry still
/// exists, otherwise the current selection (if it is in range).
fn resolve_highlight(choices: &[Choice], key: Option<&str>, selected: Option<usize>) -> Option<usize> {
    key.and_then(|key| choices.iter().position(|c| c.key == key)).or(selected.filter(|&i| i < choices.len()))
}

/// The next enabled entry from `from` (or from the matching end), skipping
/// disabled entries; `None` when there is none in that direction.
fn next_enabled(choices: &[Choice], from: Option<usize>, forward: bool) -> Option<usize> {
    let count = choices.len();
    let mut index = from.filter(|&i| i < count);
    for _ in 0..count {
        let candidate = match (index, forward) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(i), true) => (i + 1).min(count - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        if Some(candidate) == index {
            return None;
        }
        if choices[candidate].enabled {
            return Some(candidate);
        }
        index = Some(candidate);
    }
    None
}

/// The box people type in to filter a list, covering `rect`: one design for
/// Find node and the node library.
pub fn search_field(ui: &mut Ui, rect: Rect, id: Id, query: &mut String, hint: &'static str) -> Response {
    let edit = egui::TextEdit::singleline(query)
        .id(id)
        .hint_text(hint)
        .desired_width(rect.width())
        .min_size(rect.size())
        .margin(egui::Margin::symmetric(theme::space::S as i8, theme::space::XS as i8))
        .align(Align2::LEFT_CENTER)
        .font(theme::font(theme::font_size::BODY, Weight::Regular));
    field_ui(ui, rect).add(edit)
}

/// Whether Enter was pressed in the search box `response`. The key is taken,
/// and the box keeps the keyboard that egui makes it give up: a search that
/// stays open must not hand the next key to what is behind it.
pub fn search_entered(ui: &Ui, response: &Response) -> bool {
    if !enter_pressed(ui, response) {
        return false;
    }
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
    response.request_focus();
    // As the field itself asks for while it has the keyboard; without it an
    // arrow key in the very next frame would move the focus.
    let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(response.id, arrows));
    true
}

/// How many rows Down and Up move a list's highlight while its search box
/// `field` has the keyboard. Call it before the box is drawn: the keys are
/// taken here so the text cursor does not also move.
pub fn take_row_steps(ui: &Ui, field: Id) -> isize {
    if !ui.memory(|m| m.has_focus(field)) {
        return 0;
    }
    ui.input_mut(|i| {
        let down = i.count_and_consume_key(egui::Modifiers::NONE, Key::ArrowDown);
        let up = i.count_and_consume_key(egui::Modifiers::NONE, Key::ArrowUp);
        down as isize - up as isize
    })
}

/// The row `steps` away from `current` in a list of `count` rows, stopping
/// at both ends.
pub fn stepped_row(current: usize, steps: isize, count: usize) -> usize {
    current.saturating_add_signed(steps).min(count.saturating_sub(1))
}

/// Width of an open list: at least the selector face at the current zoom,
/// widened to the longest label at the list's fixed text size so entries stay
/// readable when the canvas is zoomed out, and never wider than the window.
fn popup_width(ui: &Ui, face_width: f32, choices: &[Choice]) -> f32 {
    let widest = choices
        .iter()
        .map(|c| ui.fonts_mut(|f| f.layout_no_wrap(c.label.clone(), theme::font(theme::font_size::BODY, Weight::Regular), theme::text()).size().x))
        .fold(0.0f32, f32::max);
    let limit = (ui.ctx().content_rect().width() - 2.0 * theme::space::S).max(64.0);
    face_width.max(widest + 2.0 * theme::space::S + POPUP_CHROME).min(limit)
}

/// A selector face with a dropdown. Returns the index the user picked this
/// frame, if any. `text_color` lets availability warnings recolor only the
/// selected text.
#[allow(clippy::too_many_arguments)]
pub fn selector(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    selected: Option<usize>,
    selected_text: &str,
    choices: &[Choice],
    enabled: bool,
    scale: f32,
    text_color: Color32,
    help: &str,
) -> (Response, Option<usize>) {
    let response = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo {
        current_text_value: Some(selected_text.to_owned()),
        ..egui::WidgetInfo::labeled(egui::accesskit::Role::ComboBox, enabled, help.lines().next().unwrap_or(""))
    });
    let popup_id = id.with("popup");
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let opacity = if enabled { 1.0 } else { theme::DISABLED_OPACITY };
    let fill = if open {
        theme::well()
    } else if enabled && response.hovered() {
        theme::button_hover()
    } else {
        theme::button_face()
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        theme::RADIUS_CONTROL * scale,
        theme::with_opacity(fill, opacity),
        Stroke::new(scale, theme::with_opacity(theme::border_strong(), opacity)),
        egui::StrokeKind::Inside,
    );
    text_elided(
        painter,
        Pos2::new(rect.left() + theme::space::S * scale, rect.center().y),
        Align2::LEFT_CENTER,
        selected_text,
        theme::font(theme::font_size::BODY * scale, Weight::Regular),
        theme::with_opacity(text_color, opacity),
        rect.width() - 36.0 * scale,
    );
    // Chevron.
    let c = Pos2::new(rect.right() - 12.0 * scale, rect.center().y);
    let w = 4.0 * scale;
    painter.add(egui::Shape::line(
        vec![Pos2::new(c.x - w, c.y - w * 0.5), Pos2::new(c.x, c.y + w * 0.5), Pos2::new(c.x + w, c.y - w * 0.5)],
        Stroke::new(1.2 * scale.max(0.5), theme::with_opacity(theme::text(), opacity)),
    ));
    if response.has_focus() || open {
        painter.rect_stroke(rect, theme::RADIUS_CONTROL * scale, Stroke::new(scale.max(1.0), theme::focus()), egui::StrokeKind::Inside);
    }
    let mut picked = None;
    // Only pointer clicks toggle the list; Enter is handled below
    // (egui otherwise reports Enter on a focused widget as a click).
    if enabled && response.clicked_by(egui::PointerButton::Primary) {
        egui::Popup::toggle_id(ui.ctx(), popup_id);
        response.request_focus();
    }
    // Arrows (and Escape while open) act on the selector, not focus movement.
    if response.has_focus() {
        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: open })
        });
    }
    // Keyboard: closed, Up/Down change the selection and
    // Alt+Down / Alt+Up / F4 open; open, arrows move the highlight, Enter
    // chooses and Escape closes. Disabled entries are skipped.
    //
    // The highlight is remembered by entry key and resolved against this
    // frame's list, so an inventory that shrank or reordered while the list
    // was open can neither index out of range nor point at a different entry.
    let highlight_id = id.with("highlight");
    let selected = selected.filter(|&i| i < choices.len());
    let key_of = |index: Option<usize>| index.and_then(|i| choices.get(i)).map(|c| c.key.clone());
    let remembered = |ui: &Ui| ui.data(|d| d.get_temp::<Option<String>>(highlight_id)).flatten();
    let open_now = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if enabled && response.has_focus() && !choices.is_empty() {
        let (up, down, enter, escape, alt, f4, home, end) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Escape),
                i.modifiers.alt,
                i.key_pressed(Key::F4),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
            )
        });
        if open_now {
            let current = resolve_highlight(choices, remembered(ui).as_deref(), selected);
            let mut highlight = current;
            if alt && (up || down) || f4 {
                egui::Popup::close_id(ui.ctx(), popup_id);
            } else if down {
                highlight = next_enabled(choices, current, true).or(current);
            } else if up {
                highlight = next_enabled(choices, current, false).or(current);
            } else if home {
                highlight = next_enabled(choices, None, true);
            } else if end {
                highlight = next_enabled(choices, None, false);
            }
            if enter {
                if let Some(index) = highlight.filter(|&i| choices.get(i).is_some_and(|c| c.enabled)) {
                    if Some(index) != selected {
                        picked = Some(index);
                    }
                }
                egui::Popup::close_id(ui.ctx(), popup_id);
            }
            if escape {
                egui::Popup::close_id(ui.ctx(), popup_id);
                // The list closes; Escape must not also close a host dialog.
                ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
            }
            if enter {
                ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
            }
            ui.data_mut(|d| d.insert_temp(highlight_id, key_of(highlight)));
        } else if alt && (up || down) || f4 {
            ui.data_mut(|d| d.insert_temp(highlight_id, key_of(selected)));
            egui::Popup::open_id(ui.ctx(), popup_id);
        } else if up || down || home || end {
            let target = if home {
                next_enabled(choices, None, true)
            } else if end {
                next_enabled(choices, None, false)
            } else {
                next_enabled(choices, selected, down)
            };
            if let Some(index) = target.filter(|&i| Some(i) != selected) {
                picked = Some(index);
            }
        }
    }
    if !open_now && response.clicked_by(egui::PointerButton::Primary) {
        ui.data_mut(|d| d.insert_temp(highlight_id, key_of(selected)));
    }
    // List geometry is only needed while the list is open: a closed selector
    // measures nothing (there can be one per node, every frame).
    if egui::Popup::is_id_open(ui.ctx(), popup_id) {
        let highlight = remembered(ui).and_then(|key| choices.iter().position(|c| c.key == key));
        let width = popup_width(ui, rect.width(), choices);
        egui::Popup::from_response(&response)
            .id(popup_id)
            .open_memory(None)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .gap(0.0)
            .width(width)
            .frame(popup_frame())
            .show(|ui| {
                // `Popup::width` is only the area's default: an open area
                // keeps its remembered size. Pin both bounds every frame so
                // the list follows its selector when the canvas zooms out as
                // well as in.
                ui.set_width((width - POPUP_CHROME).max(1.0));
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    for (index, choice) in choices.iter().enumerate() {
                        let is_selected = selected == Some(index);
                        let (row, row_response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), MENU_ROW), Sense::click());
                        let row_response = if choice.enabled { row_response } else { ui.interact(row, row_response.id, Sense::hover()) };
                        let pointer_moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
                        if choice.enabled && row_response.hovered() && pointer_moved {
                            ui.data_mut(|d| d.insert_temp(highlight_id, Some(choice.key.clone())));
                        }
                        let highlighted = choice.enabled && (highlight == Some(index) || (highlight.is_none() && is_selected));
                        if highlighted || is_selected {
                            ui.painter().rect_filled(row, theme::RADIUS_CONTROL, if highlighted { theme::button_hover() } else { theme::button_face() });
                        }
                        if is_selected {
                            selection_bar(ui.painter(), row);
                        }
                        if highlighted && !ui.is_rect_visible(row.shrink(4.0)) {
                            ui.scroll_to_rect(row, None);
                        }
                        text_elided(
                            ui.painter(),
                            Pos2::new(row.left() + theme::space::S, row.center().y),
                            Align2::LEFT_CENTER,
                            &choice.label,
                            theme::font(theme::font_size::BODY, Weight::Regular),
                            if choice.enabled { theme::text() } else { theme::with_opacity(theme::text(), theme::DISABLED_OPACITY) },
                            row.width() - 2.0 * theme::space::S,
                        );
                        let row_response = if choice.help.is_empty() { row_response } else { row_response.tip(&choice.help).disabled_tip(&choice.help) };
                        if choice.enabled && row_response.clicked() {
                            if !is_selected {
                                picked = Some(index);
                            }
                            egui::Popup::close_id(ui.ctx(), popup_id);
                        }
                    }
                });
            });
    }
    // The selector's help yields to its open list.
    let response = if help.is_empty() || egui::Popup::is_id_open(ui.ctx(), popup_id) { response } else { response.tip(help) };
    (response, picked)
}

/// The width [`segments`] needs at 100%: equal buttons, as wide as the longest
/// label asks.
pub fn segments_width(ctx: &egui::Context, choices: &[&str]) -> f32 {
    let font = theme::font(theme::font_size::BODY, Weight::Regular);
    let widest = choices.iter().map(|label| text_width(ctx, label, font.clone())).fold(0.0, f32::max);
    (widest + 2.0 * theme::space::M).ceil() * choices.len() as f32
}

/// One button of [`segments`], to focus it.
pub fn segment_id(id: Id, index: usize) -> Id {
    id.with(index)
}

/// Joined buttons for a setting with two to four short choices, all in view:
/// the one in use is filled. Tab stops once, at the one in use; Left and Right
/// move along the buttons and Enter or Space picks. Returns the index picked
/// this frame, if it is another one. `name` is the setting, for screen
/// readers. Longer lists use [`selector`].
#[allow(clippy::too_many_arguments)]
pub fn segments(ui: &mut Ui, id: Id, rect: Rect, name: &str, selected: usize, choices: &[&str], enabled: bool, scale: f32, help: &str) -> Option<usize> {
    let opacity = if enabled { 1.0 } else { theme::DISABLED_OPACITY };
    let faded = |color| theme::with_opacity(color, opacity);
    let painter = ui.painter().clone();
    let radius = theme::RADIUS_CONTROL * scale;
    let edge = Stroke::new(scale, faded(theme::border_strong()));
    let ppp = ui.ctx().pixels_per_point();
    let split = |index: usize| ((rect.left() + rect.width() * index as f32 / choices.len() as f32) * ppp).round() / ppp;
    let cell = |index: usize| Rect::from_x_y_ranges(split(index)..=split(index + 1), rect.y_range());
    let last = choices.len().saturating_sub(1);
    // The plain buttons are drawn as one shape on either side of the one in
    // use, so nothing shows through it when it is faded.
    let around = |shape: egui::Shape| {
        for side in [rect.with_max_x(split(selected)), rect.with_min_x(split(selected + 1))] {
            if side.width() > 0.0 {
                painter.with_clip_rect(painter.clip_rect().intersect(side)).add(shape.clone());
            }
        }
    };
    around(egui::Shape::rect_filled(rect, radius, faded(theme::button_face())));
    // A ring after a mouse click would only be noise.
    let clicked = id.with("clicked");
    let mut focus = (0..choices.len()).find(|&index| ui.memory(|m| m.has_focus(segment_id(id, index))));
    if let Some(index) = focus {
        // The arrows stay here instead of looking for the nearest control,
        // which could be one behind the menu.
        let filter = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(segment_id(id, index), filter));
        let (left, right) = ui.input(|i| (i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight)));
        let next = stepped_row(index, isize::from(right) - isize::from(left), choices.len());
        if next != index {
            ui.memory_mut(|m| m.request_focus(segment_id(id, next)));
            focus = Some(next);
        }
        if left || right {
            // The lock starts a frame after a button gets focus, so a quick
            // second press needs egui's own move cancelled too.
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            ui.data_mut(|d| d.remove::<usize>(clicked));
        }
    } else {
        ui.data_mut(|d| d.remove::<usize>(clicked));
    }
    let mut picked = None;
    for (index, label) in choices.iter().enumerate() {
        let on = index == selected;
        let mut sense = if enabled { Sense::CLICK } else { Sense::hover() };
        if enabled && index == focus.unwrap_or(selected) {
            sense |= Sense::FOCUSABLE;
        }
        let response = ui.interact(cell(index), segment_id(id, index), sense);
        response.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::RadioButton, enabled, on, format!("{name}: {label}")));
        let (left, right) = (if index == 0 { radius } else { 0.0 }, if index == last { radius } else { 0.0 });
        let corners = egui::epaint::CornerRadiusF32 { nw: left, sw: left, ne: right, se: right };
        if on {
            painter.rect_filled(cell(index), corners, faded(theme::brand_action()));
        } else if enabled && response.hovered() {
            let fill = if response.is_pointer_button_down_on() { theme::well() } else { theme::button_hover() };
            painter.rect_filled(cell(index), corners, fill);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() && !on {
            picked = Some(index);
        }
        if response.clicked_by(egui::PointerButton::Primary) {
            response.request_focus();
            ui.data_mut(|d| d.insert_temp(clicked, index));
        }
        with_help(response, help);
    }
    for index in (1..choices.len()).filter(|&index| index != selected && index != selected + 1) {
        painter.vline(split(index), rect.y_range(), edge);
    }
    around(egui::Shape::rect_stroke(rect, radius, edge, egui::StrokeKind::Inside));
    for (index, label) in choices.iter().enumerate() {
        let color = if index == selected { theme::brand_action_text() } else { theme::text() };
        let font = theme::font(theme::font_size::BODY * scale, Weight::Regular);
        text_elided(&painter, cell(index).center(), Align2::CENTER_CENTER, label, font, faded(color), cell(index).width() - theme::space::S * scale);
    }
    if let Some(index) = focus.filter(|&index| ui.data(|d| d.get_temp(clicked)) != Some(index)) {
        let color = if index == selected { theme::brand_action_text() } else { theme::focus() };
        painter.rect_stroke(cell(index).shrink(2.0 * scale), 2.0 * scale, Stroke::new(scale.max(1.0), color), egui::StrokeKind::Inside);
    }
    picked
}

/// The mark of the current item in a list or menu: a 2 px bar in the text
/// color on the row's left edge. Hover uses the hover fill, keyboard focus
/// the focus ring, and green stays for things that are switched on.
pub fn selection_bar(painter: &egui::Painter, row: Rect) {
    painter.rect_filled(Rect::from_min_size(row.min, Vec2::new(2.0, row.height())), 0.0, theme::text());
}

/// Checkbox-style toggle row for menus and dialogs.
pub fn check_row(ui: &mut Ui, checked: bool, label: &str, help: &str, enabled: bool) -> bool {
    let response = checkbox(ui, checked, label, enabled);
    let response = if help.is_empty() { response } else { response.tip(help) };
    response.clicked()
}

/// Where a checkbox's label starts: text under a checkbox lines up here.
pub const CHECK_LABEL_INSET: f32 = 2.0 + 18.0 + 5.0;

/// A checkbox: a 15 px box (2 px corners, muted border, well fill; brand
/// fill and a 1.6 px tick when checked; text border on hover) in an 18 px
/// column, the label 5 px after it, a 1 px focus edge with 1 px padding, and
/// the shared dimming when disabled.
pub fn checkbox(ui: &mut Ui, checked: bool, label: &str, enabled: bool) -> Response {
    let font = theme::font(theme::font_size::BODY, Weight::Regular);
    let width = CHECK_LABEL_INSET + text_width(ui.ctx(), label, font.clone()).ceil() + 2.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, theme::CONTROL_SMALL), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::CheckBox, enabled, checked, label));
    if ui.is_rect_visible(rect) {
        let opacity = if enabled { 1.0 } else { theme::DISABLED_OPACITY };
        let painter = ui.painter();
        if response.has_focus() {
            painter.rect_stroke(rect, 2.0, Stroke::new(1.0, theme::focus()), egui::StrokeKind::Inside);
        }
        let column = Rect::from_min_size(Pos2::new(rect.left() + 2.0, rect.top()), Vec2::new(18.0, rect.height()));
        let ppp = ui.ctx().pixels_per_point();
        let snap = |v: f32| (v * ppp).round() / ppp;
        let boxed = Rect::from_min_size(Pos2::new(snap(column.center().x - 7.5), snap(column.center().y - 7.5)), Vec2::splat(15.0));
        let border = if enabled && response.hovered() { theme::text() } else { theme::muted() };
        let fill = if checked { theme::brand_action() } else { theme::well() };
        painter.rect(boxed, 2.0, theme::with_opacity(fill, opacity), Stroke::new(1.0, theme::with_opacity(border, opacity)), egui::StrokeKind::Inside);
        if checked {
            // A tick in a 9 x 7 box centered in the 18 px column.
            let origin = Pos2::new(column.center().x - 4.5, column.center().y - 3.5);
            let points = [Pos2::new(0.0, 4.0), Pos2::new(3.0, 7.0), Pos2::new(9.0, 0.0)].map(|p| origin + p.to_vec2());
            painter.add(egui::Shape::line(points.to_vec(), Stroke::new(1.6, theme::with_opacity(theme::brand_action_text(), opacity))));
        }
        painter.text(Pos2::new(column.right() + 5.0, rect.center().y), Align2::LEFT_CENTER, label, font, theme::with_opacity(theme::text(), opacity));
    }
    if response.clicked() {
        response.request_focus();
    }
    response
}

// ── Menus ───────────────────────────────────────────────────────────────────

/// Column for a row's check, radio tick or swatch, in menus that have any.
const MENU_CHECK: f32 = 20.0;
/// Column for a submenu's arrow.
const MENU_ARROW: f32 = 12.0;
/// Height of a row in a menu or dropdown list.
pub const MENU_ROW: f32 = 28.0;
/// Space between a menu's edge and its labels, fields and separators.
pub const MENU_PAD_X: f32 = theme::space::S;
/// A popup's inner margin and edge, both sides together.
const POPUP_CHROME: f32 = 2.0 * (theme::space::XXS + 1.0);

/// The popup surface shared by menus and dropdown lists: panel fill, a
/// strong 1 px edge, surface corners, a soft shadow and 2 px padding.
pub fn popup_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::panel())
        .stroke(Stroke::new(1.0, theme::border_strong()))
        .corner_radius(theme::RADIUS_SURFACE as u8)
        .shadow(theme::popup_shadow())
        .inner_margin(theme::space::XXS as i8)
}

/// The menu popup frame.
pub fn menu_frame() -> egui::Frame {
    popup_frame()
}

/// Where menus and their submenus may be: a margin inside the window, so no
/// menu touches its edge.
pub fn menu_bounds(ctx: &egui::Context) -> Rect {
    ctx.content_rect().shrink(theme::space::S)
}

/// Prepares the content of a menu's area, which is constrained to
/// [`menu_bounds`]: lets the shadow reach past those bounds and the menu grow
/// to their full height. Returns the height left for the menu's content.
pub fn menu_area(ui: &mut Ui) -> f32 {
    let height = menu_bounds(ui.ctx()).height();
    ui.set_clip_rect(ui.ctx().content_rect());
    ui.set_max_height(height);
    (height - POPUP_CHROME).max(MENU_ROW)
}

/// What the rows of one menu need, remembered from frame to frame: each row
/// is drawn before the ones below it are known.
#[derive(Clone, Copy, Debug)]
struct MenuLayout {
    /// The widest row so far this frame, without the mark column.
    widest: f32,
    /// The widest this menu may be; longer labels end in an ellipsis.
    limit: f32,
    /// A row with a check, radio tick or swatch was drawn since the menu
    /// opened. Kept while it is open, so labels stay put as rows come and go.
    marks: bool,
    /// The rows of this frame leave room for marks before their labels.
    gutter: bool,
}

impl Default for MenuLayout {
    fn default() -> Self {
        Self { widest: 0.0, limit: f32::INFINITY, marks: false, gutter: false }
    }
}

impl MenuLayout {
    fn mark_column(&self) -> f32 {
        if self.gutter { MENU_CHECK } else { 0.0 }
    }
}

fn menu_layout_key(ui: &Ui) -> Id {
    Id::unique(("vinemix-menu-layout", ui.layer_id().id))
}

/// Prepares a menu body: no gaps between rows, as wide as its widest row
/// (measured last frame) and at least `min_width`.
pub fn menu_body(ui: &mut Ui, min_width: f32) {
    menu_body_between(ui, min_width, f32::INFINITY);
}

/// [`menu_body`] for a menu whose rows can be long: never wider than
/// `max_width`.
pub fn menu_body_between(ui: &mut Ui, min_width: f32, max_width: f32) {
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let key = menu_layout_key(ui);
    // A measuring pass means the menu just opened, perhaps with other rows
    // than last time.
    let opened = ui.is_sizing_pass();
    if opened {
        set_open_submenu(ui, None);
    }
    let measured = ui.ctx().data_mut(|d| {
        let layout = d.get_temp_mut_or_default::<MenuLayout>(key);
        if opened {
            *layout = MenuLayout::default();
        }
        layout.gutter = layout.marks;
        layout.limit = max_width;
        let widest = std::mem::take(&mut layout.widest);
        if widest > 0.0 { widest + layout.mark_column() } else { 0.0 }
    });
    ui.set_width(min_width.max(measured).min(max_width).max(1.0));
}

/// Adds a row to its menu's layout. `natural` is the row's full width without
/// the mark column. Returns where its label starts, from the row's left edge,
/// and how wide the row must be.
fn measure_row(ui: &Ui, natural: f32, marked: bool) -> (f32, f32) {
    let key = menu_layout_key(ui);
    let measuring = ui.is_sizing_pass();
    let (layout, late) = ui.ctx().data_mut(|d| {
        let layout = d.get_temp_mut_or_default::<MenuLayout>(key);
        let late = marked && !layout.marks && !measuring;
        layout.widest = layout.widest.max(natural);
        layout.marks |= marked;
        if measuring {
            layout.gutter = layout.marks;
        }
        (*layout, late)
    });
    if late {
        // The rows above were drawn without a mark column: draw this frame
        // again instead of showing the labels jump.
        ui.ctx().request_discard("a menu's first marked row");
    }
    let column = layout.mark_column();
    (MENU_PAD_X + column, (natural + column).min(layout.limit))
}

fn open_submenu_key(ui: &Ui) -> Id {
    Id::unique(("vinemix-open-submenu", ui.layer_id().id))
}

fn set_open_submenu(ui: &Ui, row: Option<Id>) {
    let key = open_submenu_key(ui);
    ui.ctx().data_mut(|d| d.insert_temp(key, row));
}

fn open_submenu(ui: &Ui) -> Option<Id> {
    let key = open_submenu_key(ui);
    ui.ctx().data(|d| d.get_temp::<Option<Id>>(key)).flatten()
}

/// A menu row's leading color square.
#[derive(Clone, Copy, Debug)]
pub struct Swatch {
    pub color: Color32,
    pub size: f32,
    pub radius: f32,
}

impl Swatch {
    /// Node-category icon: a 10 px square.
    pub fn category(color: Color32) -> Self {
        Self { color, size: 10.0, radius: 0.0 }
    }

    /// Group-color icon: 12 px with rounded corners.
    pub fn group(color: Color32) -> Self {
        Self { color, size: 12.0, radius: theme::RADIUS_CONTROL }
    }
}

#[derive(Default)]
struct MenuRow<'a> {
    label: &'a str,
    gesture: &'a str,
    enabled: bool,
    /// An on/off setting: an empty box when off, a ticked box when on.
    checkable: bool,
    /// One of several choices: a tick on the chosen one only.
    radio: bool,
    checked: bool,
    arrow: bool,
    /// Muted words in the shape of a row, not a choice that is unavailable.
    caption: bool,
    color: Option<Color32>,
    swatch: Option<Swatch>,
}

fn menu_row(ui: &mut Ui, row: &MenuRow<'_>, highlighted: bool) -> Response {
    let font = theme::font(theme::font_size::BODY, Weight::Regular);
    let gesture_font = theme::font(theme::font_size::MONO, Weight::Mono);
    // Whole points: a sum rounded down by a hair would cut the label short.
    let label_width = text_width(ui.ctx(), row.label, font.clone()).ceil();
    let gesture_width =
        if row.gesture.is_empty() { 0.0 } else { theme::space::M + theme::space::XS + text_width(ui.ctx(), row.gesture, gesture_font.clone()).ceil() };
    let marked = row.checkable || row.radio || row.checked || row.swatch.is_some();
    let (label_inset, desired) = measure_row(ui, MENU_PAD_X * 2.0 + label_width + gesture_width + MENU_ARROW, marked);
    let width = ui.available_width().max(desired);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, MENU_ROW), if row.enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| {
        if row.radio {
            egui::WidgetInfo::selected(egui::accesskit::Role::MenuItemRadio, row.enabled, row.checked, row.label)
        } else if row.checked || row.checkable {
            egui::WidgetInfo::selected(egui::accesskit::Role::MenuItemCheckBox, row.enabled, row.checked, row.label)
        } else {
            egui::WidgetInfo::labeled(egui::accesskit::Role::MenuItem, row.enabled, row.label)
        }
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    if row.enabled && (response.hovered() || highlighted) {
        let fill = if highlighted && !response.hovered() { theme::button_face() } else { theme::button_hover() };
        painter.rect_filled(rect, theme::RADIUS_CONTROL, fill);
    }
    if response.has_focus() {
        painter.rect_stroke(rect, theme::RADIUS_CONTROL, Stroke::new(1.0, theme::focus()), egui::StrokeKind::Inside);
    }
    // Contrast themes draw muted text in full, so there a row that cannot
    // be chosen is faded, as every other disabled control is.
    let faded = !row.caption && crate::appearance::contrast().is_some();
    let foreground = match row.enabled {
        true => row.color.unwrap_or(theme::text()),
        false if faded => theme::with_opacity(theme::text(), theme::DISABLED_OPACITY),
        false => theme::muted(),
    };
    let quiet = if faded && !row.enabled { foreground } else { theme::muted() };
    let inner = rect.shrink2(Vec2::new(MENU_PAD_X, theme::space::XS));
    if row.checkable && row.swatch.is_none() {
        // A 12 px box (1 px edge, 2 px corners) holding the tick when on.
        let ppp = ui.ctx().pixels_per_point();
        let snap = |v: f32| (v * ppp).round() / ppp;
        let boxed = Rect::from_min_size(Pos2::new(snap(inner.left() + 0.5), snap(inner.center().y - 6.0)), Vec2::splat(12.0));
        painter.rect_stroke(boxed, 2.0, Stroke::new(1.0, if row.checked { foreground } else { quiet }), egui::StrokeKind::Inside);
        if row.checked {
            let points = vec![boxed.min + Vec2::new(2.5, 6.0), boxed.min + Vec2::new(5.0, 8.5), boxed.min + Vec2::new(9.5, 3.5)];
            painter.add(egui::Shape::line(points, Stroke::new(1.6, foreground)));
        }
    } else if row.checked {
        // The tick alone, in a 12 x 10 box with a 1 px left margin.
        let origin = Pos2::new(inner.left() + 1.0, inner.center().y - 5.0);
        let points = vec![origin + Vec2::new(1.0, 5.0), origin + Vec2::new(4.5, 8.5), origin + Vec2::new(11.5, 1.0)];
        painter.add(egui::Shape::line(points, Stroke::new(1.8, foreground)));
    } else if let Some(swatch) = row.swatch {
        let square = Rect::from_min_size(Pos2::new(inner.left(), inner.center().y - swatch.size / 2.0), Vec2::splat(swatch.size));
        painter.rect_filled(square, swatch.radius, swatch.color);
    }
    let label_left = rect.left() + label_inset;
    let right = inner.right() - MENU_ARROW;
    let mut label_right = right;
    if !row.gesture.is_empty() {
        let g = painter.text(Pos2::new(right - theme::space::XS, inner.center().y), Align2::RIGHT_CENTER, row.gesture, gesture_font, quiet);
        label_right = g.left() - theme::space::M;
    }
    text_elided(painter, Pos2::new(label_left, inner.center().y), Align2::LEFT_CENTER, row.label, font, foreground, label_right - label_left);
    if row.arrow {
        // A 4 x 8 chevron, right-aligned in the arrow column.
        let tip = Pos2::new(inner.right() - 0.5, inner.center().y);
        let points = vec![tip + Vec2::new(-4.0, -4.0), tip, tip + Vec2::new(-4.0, 4.0)];
        painter.add(egui::Shape::line(points, Stroke::new(1.2, foreground)));
    }
    response
}

fn with_help(response: Response, help: &str) -> Response {
    if help.is_empty() {
        response
    } else {
        response.tip(help).disabled_tip(help)
    }
}

/// A command row; returns true when chosen.
pub fn menu_item(ui: &mut Ui, label: &str, gesture: &str, enabled: bool, help: &str) -> bool {
    menu_item_styled(ui, label, gesture, enabled, help, None, None)
}

/// A command row with an optional foreground color and leading swatch.
pub fn menu_item_styled(ui: &mut Ui, label: &str, gesture: &str, enabled: bool, help: &str, color: Option<Color32>, swatch: Option<Swatch>) -> bool {
    let response = menu_row(ui, &MenuRow { label, gesture, enabled, color, swatch, ..Default::default() }, false);
    if response.hovered() {
        set_open_submenu(ui, None);
    }
    with_help(response, help).clicked()
}

/// A result under a menu's search field. `highlighted` marks the one Enter
/// acts on, as in Find node.
pub fn menu_result(ui: &mut Ui, label: &str, enabled: bool, help: &str, swatch: Swatch, highlighted: bool) -> Response {
    let response = menu_row(ui, &MenuRow { label, enabled, swatch: Some(swatch), ..Default::default() }, highlighted);
    if highlighted {
        selection_bar(ui.painter(), response.rect);
    }
    if response.hovered() {
        set_open_submenu(ui, None);
    }
    with_help(response, help)
}

/// A preference row that is on or off; the menu stays open. Returns true
/// when toggled.
pub fn menu_check(ui: &mut Ui, value: &mut bool, label: &str, enabled: bool, help: &str) -> bool {
    menu_check_with(ui, value, label, enabled, help, None)
}

/// A checkable row with an icon shown while unchecked.
pub fn menu_check_with(ui: &mut Ui, value: &mut bool, label: &str, enabled: bool, help: &str, swatch: Option<Swatch>) -> bool {
    let response = menu_row(ui, &MenuRow { label, enabled, checkable: true, checked: *value, swatch, ..Default::default() }, false);
    if response.hovered() {
        set_open_submenu(ui, None);
    }
    let response = with_help(response, help);
    if enabled && response.clicked() {
        *value = !*value;
        return true;
    }
    false
}

/// One of several choices (a device, a band shape): ticked when chosen and
/// unmarked otherwise. Returns true when picked.
pub fn menu_choice(ui: &mut Ui, selected: bool, label: &str, enabled: bool, help: &str) -> bool {
    let response = menu_row(ui, &MenuRow { label, enabled, radio: true, checked: selected, ..Default::default() }, false);
    if response.hovered() {
        set_open_submenu(ui, None);
    }
    enabled && with_help(response, help).clicked()
}

/// A setting with a value and smaller / larger buttons (Interface size).
/// `widest` is the longest value it can show, so the buttons stay put under
/// the pointer. Returns -1 or 1 when a step was chosen, otherwise 0.
pub fn menu_stepper(ui: &mut Ui, label: &str, value: &str, widest: &str, can_down: bool, can_up: bool, tip: &str) -> i32 {
    let font = theme::font(theme::font_size::BODY, Weight::Regular);
    let label_width = text_width(ui.ctx(), label, font.clone()).ceil();
    let steps = stepper_width(ui, value, widest);
    let (label_inset, desired) = measure_row(ui, MENU_PAD_X * 2.0 + label_width + theme::space::L + steps, false);
    let width = ui.available_width().max(desired);
    let (rect, row) = ui.allocate_exact_size(Vec2::new(width, MENU_ROW), Sense::hover());
    if row.hovered() {
        set_open_submenu(ui, None);
    }
    with_help(row, tip);
    let inner = rect.shrink2(Vec2::new(MENU_PAD_X, theme::space::XXS));
    text_elided(ui.painter(), Pos2::new(rect.left() + label_inset, inner.center().y), Align2::LEFT_CENTER, label, font, theme::text(), label_width + 1.0);
    stepper(ui, Rect::from_min_max(Pos2::new(inner.right() - steps, inner.top()), inner.max), label, value, can_down, can_up)
}

/// A setting with a few choices side by side (Color mode). Returns the index
/// picked this frame, if any.
pub fn menu_segments(ui: &mut Ui, id: Id, label: &str, selected: usize, choices: &[&str], tip: &str) -> Option<usize> {
    let font = theme::font(theme::font_size::BODY, Weight::Regular);
    let label_width = text_width(ui.ctx(), label, font.clone()).ceil();
    let control = segments_width(ui.ctx(), choices);
    let (label_inset, desired) = measure_row(ui, MENU_PAD_X * 2.0 + label_width + theme::space::L + control, false);
    let width = ui.available_width().max(desired);
    let (rect, row) = ui.allocate_exact_size(Vec2::new(width, MENU_ROW), Sense::hover());
    if row.hovered() {
        set_open_submenu(ui, None);
    }
    with_help(row, tip);
    let inner = rect.shrink2(Vec2::new(MENU_PAD_X, theme::space::XXS));
    text_elided(ui.painter(), Pos2::new(rect.left() + label_inset, inner.center().y), Align2::LEFT_CENTER, label, font, theme::text(), label_width + 1.0);
    let control = Rect::from_min_max(Pos2::new(inner.right() - control, inner.top()), inner.max);
    segments(ui, id, control, label, selected, choices, true, 1.0, tip)
}

/// Only −, the value and +, for a popup beside the control it changes.
/// `name` is what screen readers call it. Returns like [`menu_stepper`].
pub fn value_stepper(ui: &mut Ui, name: &str, value: &str, widest: &str, can_down: bool, can_up: bool) -> i32 {
    let size = Vec2::new(stepper_width(ui, value, widest), MENU_ROW - 2.0 * theme::space::XXS);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    stepper(ui, rect, name, value, can_down, can_up)
}

const STEP_BUTTON: f32 = 24.0;

fn stepper_width(ui: &Ui, value: &str, widest: &str) -> f32 {
    let font = theme::font(theme::font_size::BODY, Weight::Regular);
    let value_width = text_width(ui.ctx(), widest, font.clone()).max(text_width(ui.ctx(), value, font)).ceil();
    (STEP_BUTTON + theme::space::XS) * 2.0 + value_width
}

/// The − and + buttons at the ends of `rect`, with the value between them.
fn stepper(ui: &mut Ui, rect: Rect, label: &str, value: &str, can_down: bool, can_up: bool) -> i32 {
    let button_size = Vec2::new(STEP_BUTTON, rect.height());
    let minus = Rect::from_min_size(rect.min, button_size);
    let plus = Rect::from_min_size(Pos2::new(rect.right() - STEP_BUTTON, rect.top()), button_size);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, value, theme::font(theme::font_size::BODY, Weight::Regular), theme::text());
    let mut result = 0;
    for (rect, glyph, name, enabled, direction) in [(minus, "−", "Smaller", can_down, -1), (plus, "+", "Larger", can_up, 1)] {
        let response = button(ui, Id::unique(("menu-stepper", label, direction)), rect, glyph, ButtonStyle::toolbar(theme::font_size::BODY), enabled, 1.0);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, enabled, format!("{name} {}", label.to_lowercase())));
        if response.clicked() {
            result = direction;
        }
    }
    result
}

/// A disabled caption row inside a menu.
pub fn menu_caption(ui: &mut Ui, label: &str) {
    let response = menu_row(ui, &MenuRow { label, caption: true, ..Default::default() }, false);
    if response.hovered() {
        set_open_submenu(ui, None);
    }
}

/// Muted text inside a menu that wraps where the menu may not get wider.
pub fn menu_note(ui: &mut Ui, text: &str) {
    let font = theme::font(theme::font_size::BODY, Weight::Regular);
    let (label_inset, desired) = measure_row(ui, MENU_PAD_X * 2.0 + text_width(ui.ctx(), text, font.clone()).ceil(), false);
    let width = ui.available_width().max(desired);
    // The extra point keeps text that just fits on its line.
    let text_width = width - label_inset - MENU_PAD_X + 1.0;
    let height = wrapped_height(ui.ctx(), text, font.clone(), text_width) + 2.0 * theme::space::XS;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, text));
    let area = Rect::from_min_size(rect.min + Vec2::new(label_inset, theme::space::XS), Vec2::new(text_width, height));
    text_wrapped(ui.painter(), area, text, font, theme::muted(), egui::Align::Min);
}

/// A group heading inside a menu: small, SemiBold, muted and aligned with the
/// row labels, with more space above than below so it groups with the rows
/// under it and does not read as one more (disabled) row.
pub fn menu_heading(ui: &mut Ui, label: &str) {
    let font = theme::font(theme::font_size::CAPTION, Weight::SemiBold);
    let line = theme::space::L;
    let (label_inset, desired) = measure_row(ui, MENU_PAD_X * 2.0 + text_width(ui.ctx(), label, font.clone()).ceil(), false);
    let size = Vec2::new(ui.available_width().max(desired), theme::space::M + line + theme::space::XXS);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Heading, true, label));
    if response.hovered() {
        set_open_submenu(ui, None);
    }
    let at = Pos2::new(rect.left() + label_inset, rect.bottom() - theme::space::XXS - line / 2.0);
    ui.painter().text(at, Align2::LEFT_CENTER, label, font, theme::muted());
}

/// Height of [`menu_separator`].
pub const MENU_SEPARATOR: f32 = 11.0;

/// A 1 px line between groups of rows, inset like their labels.
pub fn menu_separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), MENU_SEPARATOR), Sense::hover());
    let top = rect.top() + (MENU_SEPARATOR - 1.0) / 2.0;
    let line = Rect::from_min_max(Pos2::new(rect.left() + MENU_PAD_X, top), Pos2::new(rect.right() - MENU_PAD_X, top + 1.0));
    ui.painter().rect_filled(line, 0.0, theme::border());
}

/// An expandable group in the same scrolling menu as its children.
pub fn menu_disclosure(ui: &mut Ui, label: &str, help: &str, expanded: &mut bool) {
    let response = menu_row(ui, &MenuRow { label, enabled: true, ..Default::default() }, false);
    if response.clicked() {
        response.request_focus();
        *expanded = !*expanded;
    } else if response.has_focus() {
        if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            *expanded = true;
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            *expanded = false;
        }
    }
    if response.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
    }
    response.ctx.accesskit_node_builder(response.id, |node| node.set_expanded(*expanded));
    let center = Pos2::new(response.rect.right() - MENU_PAD_X - 5.0, response.rect.center().y);
    let offsets = if *expanded { [(-4.0, -2.0), (0.0, 2.0), (4.0, -2.0)] } else { [(-2.0, -4.0), (2.0, 0.0), (-2.0, 4.0)] };
    let points = offsets.into_iter().map(|(x, y)| center + Vec2::new(x, y)).collect();
    ui.painter().add(egui::Shape::line(points, Stroke::new(1.2, theme::text())));
    with_help(response, help);
}

/// A row whose submenu opens to the right on hover, click or Right arrow.
pub fn submenu<R>(ui: &mut Ui, label: &str, enabled: bool, help: &str, content: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    submenu_styled(ui, label, enabled, help, None, content)
}

pub fn submenu_styled<R>(ui: &mut Ui, label: &str, enabled: bool, help: &str, swatch: Option<Swatch>, content: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let row_id = ui.next_auto_id();
    let open = enabled && open_submenu(ui) == Some(row_id);
    let response = menu_row(ui, &MenuRow { label, enabled, arrow: true, swatch, ..Default::default() }, open);
    let opens = enabled && (response.hovered() || response.clicked() || (response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowRight))));
    if opens && !open {
        set_open_submenu(ui, Some(row_id));
    }
    // An open submenu dismisses its row's hover help.
    let response = if open || opens { response } else { with_help(response, help) };
    if !(open || opens) {
        return None;
    }
    // The first row lines up with this one: past the edge and margin above it.
    let anchor = Pos2::new(response.rect.right() + theme::space::XXS, response.rect.top() - POPUP_CHROME / 2.0);
    // Menus drawn at the same place share row ids, so the label tells their
    // submenus apart. Each opening measures first: the rows may have changed.
    let inner = egui::Area::new(row_id.with(("submenu", label)))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .constrain_to(menu_bounds(ui.ctx()))
        .sizing_pass(!open)
        .show(ui.ctx(), |ui| {
            let room = menu_area(ui);
            menu_frame()
                .show(ui, |ui| {
                    menu_body(ui, 206.0);
                    egui::ScrollArea::vertical().max_height(room.min(520.0)).show(ui, content).inner
                })
                .inner
        });
    Some(inner.inner)
}

// ── Hover help ──────────────────────────────────────────────────────────────
//
// Content standard (TWEAK-018): hover help is a short control name and a
// brief purpose or relevant state. How to operate a control (drag, keys,
// ranges, reset) belongs in Help and in the control's accessible
// description, not in the popup. Actionable errors, disabled explanations
// and essential limitations stay.

/// Lays out hover help: several lines are a SemiBold title and the lines
/// under it; a single line is plain text.
pub fn tip_ui(ui: &mut Ui, text: &str) {
    ui.set_max_width(300.0);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let mut lines = text.split('\n').filter(|l| !l.trim().is_empty());
    let multi = text.contains('\n');
    if let Some(first) = lines.next() {
        let weight = if multi { Weight::SemiBold } else { Weight::Regular };
        ui.add(egui::Label::new(egui::RichText::new(first).font(theme::font(theme::font_size::BODY, weight)).color(theme::text())).wrap());
    }
    for line in lines {
        ui.add_space(theme::space::XS);
        ui.add(egui::Label::new(egui::RichText::new(line).font(theme::font(theme::font_size::BODY, Weight::Regular)).color(theme::text())).wrap());
    }
}

/// Keyboard access to hover help: a control reached with the keyboard shows
/// its help after the usual delay, and
/// Ctrl+Shift+F10 shows or hides the focused control's help at once. Any
/// other key, a pointer press or a focus change dismisses it. Showing help
/// never moves focus.
#[derive(Clone, Copy, Debug, Default)]
struct KeyboardHelp {
    focused: Option<Id>,
    /// When the focused control received its focus.
    since: f64,
    /// Focus arrived by keyboard navigation and has not been dismissed.
    by_keyboard: bool,
    /// Explicitly shown with the shortcut.
    forced: bool,
    last_navigation: f64,
    last_pointer: f64,
}

fn keyboard_help_id() -> Id {
    Id::unique("vinemix-keyboard-help")
}

/// Keyboard navigation counts for this long when focus then moves.
const NAVIGATION_WINDOW: f64 = 0.25;

/// Updates keyboard help once per frame, before any control is drawn.
pub fn help_frame(ctx: &egui::Context) {
    let focused = ctx.memory(|m| m.focused());
    let delay = f64::from(ctx.global_style().interaction.tooltip_delay);
    let (now, chord, navigation, other_key, pointer) = ctx.input_mut(|i| {
        let chord = i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, Key::F10);
        let is_navigation = |key: &Key| matches!(key, Key::Tab | Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight);
        let mut navigation = false;
        let mut other_key = false;
        for event in &i.events {
            match event {
                egui::Event::Key { key, pressed: true, .. } if is_navigation(key) => navigation = true,
                egui::Event::Key { pressed: true, .. } | egui::Event::Text(_) => other_key = true,
                _ => {}
            }
        }
        (i.time, chord, navigation, other_key, i.pointer.any_pressed())
    });
    let mut state = ctx.data(|d| d.get_temp::<KeyboardHelp>(keyboard_help_id())).unwrap_or(KeyboardHelp {
        last_navigation: f64::NEG_INFINITY,
        last_pointer: f64::NEG_INFINITY,
        ..KeyboardHelp::default()
    });
    if navigation {
        state.last_navigation = now;
    }
    if pointer {
        state.last_pointer = now;
    }
    if focused != state.focused {
        state.focused = focused;
        state.since = now;
        state.forced = false;
        state.by_keyboard = focused.is_some() && now - state.last_navigation <= NAVIGATION_WINDOW && state.last_navigation > state.last_pointer;
    } else if pointer || other_key || navigation {
        // Typing, adjusting or clicking: get out of the way.
        state.by_keyboard = false;
        state.forced = false;
    }
    if chord && state.focused.is_some() {
        let showing = state.forced || (state.by_keyboard && now - state.since >= delay);
        state.forced = !showing;
        state.by_keyboard = false;
    }
    if state.by_keyboard && !state.forced {
        let remaining = delay - (now - state.since);
        if remaining > 0.0 {
            ctx.request_repaint_after_secs(remaining as f32);
        }
    }
    ctx.data_mut(|d| d.insert_temp(keyboard_help_id(), state));
}

/// Whether keyboard help is currently showing for the control `id`.
pub fn keyboard_help_shown(ctx: &egui::Context, id: Id) -> bool {
    let Some(state) = ctx.data(|d| d.get_temp::<KeyboardHelp>(keyboard_help_id())) else { return false };
    if state.focused != Some(id) {
        return false;
    }
    let delay = f64::from(ctx.global_style().interaction.tooltip_delay);
    state.forced || (state.by_keyboard && ctx.input(|i| i.time) - state.since >= delay)
}

/// The accessible description for hover help: everything after a title line
/// (the title repeats the control's accessible name), or the whole line.
fn description_of(text: &str) -> String {
    let mut lines = text.split('\n').map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or_default();
    let rest: Vec<&str> = lines.collect();
    if rest.is_empty() { first.to_owned() } else { rest.join(" ") }
}

#[cfg(test)]
thread_local! {
    /// Every hover-help text requested on this thread (see `recorded_tips`).
    static RECORDED_TIPS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Hover help is attached to every drawn control whether or not it is
/// hovered, so recording what is attached while the interface is driven
/// through its states yields the application's complete tooltip content.
#[cfg(test)]
fn record_tip(text: &str) {
    RECORDED_TIPS.with(|tips| tips.borrow_mut().push(text.to_owned()));
}

/// Takes the hover-help texts recorded on this thread since the last call.
#[cfg(test)]
pub fn recorded_tips() -> Vec<String> {
    RECORDED_TIPS.with(|tips| std::mem::take(&mut *tips.borrow_mut()))
}

/// Sets a control's accessible description without any hover popup, for
/// content that is already on screen or one activation away.
pub fn describe(response: &Response, description: &str) {
    if !description.is_empty() {
        response.ctx.accesskit_node_builder(response.id, |node| node.set_description(description.to_owned()));
    }
}

/// Hover help on any response.
pub trait Tip: Sized {
    /// Concise hover help, also shown for keyboard focus (see
    /// [`help_frame`]) and exposed as the control's accessible description.
    fn tip(self, text: impl Into<String>) -> Self;
    /// As [`tip`](Tip::tip), with a separate, fuller accessible description
    /// (how to operate the control) that is not shown in the popup.
    fn tip_described(self, text: impl Into<String>, description: impl Into<String>) -> Self;
    /// Hover help placed at `anchor` (a screen rectangle inside a large
    /// owner, such as the hovered point of a cable on the canvas) instead of
    /// at the edge of the owner's whole rectangle.
    fn tip_at(self, anchor: Rect, text: impl Into<String>) -> Self;
    fn disabled_tip(self, text: impl Into<String>) -> Self;
}

impl Tip for Response {
    fn tip(self, text: impl Into<String>) -> Self {
        let text: String = text.into();
        let description = description_of(&text);
        self.tip_described(text, description)
    }

    fn tip_described(self, text: impl Into<String>, description: impl Into<String>) -> Self {
        let text: String = text.into();
        if text.is_empty() {
            return self;
        }
        #[cfg(test)]
        record_tip(&text);
        describe(&self, &description.into());
        if keyboard_help_shown(&self.ctx, self.id) {
            egui::Tooltip::for_widget(&self).show(|ui| tip_ui(ui, &text));
            return self;
        }
        self.on_hover_ui(move |ui| tip_ui(ui, &text))
    }

    fn tip_at(self, anchor: Rect, text: impl Into<String>) -> Self {
        let text: String = text.into();
        if text.is_empty() {
            return self;
        }
        #[cfg(test)]
        record_tip(&text);
        let mut tooltip = egui::Tooltip::for_enabled(&self);
        tooltip.popup = tooltip.popup.anchor(anchor);
        tooltip.show(|ui| tip_ui(ui, &text));
        self
    }

    fn disabled_tip(self, text: impl Into<String>) -> Self {
        let text: String = text.into();
        if text.is_empty() {
            return self;
        }
        #[cfg(test)]
        record_tip(&text);
        describe(&self, &description_of(&text));
        self.on_disabled_hover_ui(move |ui| tip_ui(ui, &text))
    }
}

#[cfg(test)]
#[path = "widgets_tests.rs"]
mod tests;
