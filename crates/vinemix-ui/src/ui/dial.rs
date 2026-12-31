//! The rotary range control with exact numeric entry (`RotaryValueControl`).
//!
//! Drag vertically (240 world units per full range), or use the arrow and
//! Page keys; Shift makes either fine. Home and End go to the ends of the
//! range, Delete or double-click resets, and Escape during a drag puts the
//! value back. A right-click offers − and + for fine steps. Typing a value starts
//! exact entry, which applies on Enter, Tab or focus loss and cancels on
//! Escape; an invalid draft is kept and outlined until fixed.

use crate::ui::widgets::Tip as _;
use std::sync::{Arc, OnceLock};

use eframe::egui::{self, Color32, Id, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use vinemix_model::config::GraphNode;

use super::theme::{self, Weight};

pub type Getter = fn(&GraphNode) -> f64;
pub type Setter = Arc<dyn Fn(&mut GraphNode, f64) + Send + Sync>;

/// How much of the usual change holding Shift leaves, for every control that
/// is dragged or keyed (dials, the EQ plot, the Voice Color pad).
pub const FINE: f32 = 0.2;

/// The share of a change to apply: `FINE` while Shift is held, else all of
/// it. Rounded back to the decimal, so the constant's single precision does
/// not reach saved values.
pub fn fine_factor(shift: bool) -> f64 {
    if shift { round_to(f64::from(FINE), 6) } else { 1.0 }
}

/// Face size of a node's main dials, and of the ones that support them.
pub const FACE_PRIMARY: f32 = 86.0;
pub const FACE_SECONDARY: f32 = 58.0;
/// The title line of a dial that has its name above it.
pub const TILE_TITLE: f32 = 18.0;
/// The exact-value field; the width fits "12.345 kHz" and "-100.0 dBFS".
pub const ENTRY_WIDTH: f32 = 110.0;
pub const ENTRY_HEIGHT: f32 = theme::CONTROL_SMALL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// Label left, dial, entry right (Level, tone dials).
    Row,
    /// Label above, dial, entry below; fixed tile width.
    Tile,
    /// As Tile, but filling its cell (EQ band controls).
    Compact,
}

/// How a value is written, and what its entry field accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readout {
    /// The number and its unit.
    Number,
    /// `80 Hz`, `1.25 kHz` (see [`format_frequency`]).
    Frequency,
    /// `L 50`, `C`, `R 50` for a value from -1 to 1 (see [`format_pan`]).
    Pan,
}

#[derive(Clone)]
pub struct Spec {
    pub key: String,
    pub label: String,
    pub detail: String,
    pub minimum: f64,
    pub maximum: f64,
    pub step: f64,
    pub unit: &'static str,
    pub default: f64,
    pub logarithmic: bool,
    pub integer: bool,
    pub primary: bool,
    pub format: String,
    pub small_change: f64,
    pub large_change: f64,
    pub description: String,
    pub variant: Variant,
    pub readout: Readout,
}

impl std::fmt::Debug for Spec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spec").field("key", &self.key).finish_non_exhaustive()
    }
}

/// `StepFormat`: decimals implied by the step, at least one for dB.
fn step_format(step: f64, unit: &str) -> String {
    let mut decimals = 0usize;
    while decimals < 6 && (step - round_to(step, decimals)).abs() > step * 1e-9 {
        decimals += 1;
    }
    if matches!(unit, "dB" | "dBFS") {
        decimals = decimals.max(1);
    }
    if decimals == 0 { "0".into() } else { format!("0.{}", "0".repeat(decimals)) }
}

fn round_to(value: f64, decimals: usize) -> f64 {
    let factor = 10f64.powi(decimals as i32);
    (value * factor).round() / factor
}

impl Spec {
    #[allow(clippy::too_many_arguments)]
    pub fn new(key: &str, label: &str, minimum: f64, maximum: f64, step: f64, unit: &'static str, default: f64, variant: Variant) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            detail: String::new(),
            minimum,
            maximum,
            step,
            unit,
            default,
            logarithmic: false,
            integer: false,
            primary: false,
            format: step_format(step, unit),
            small_change: step,
            large_change: step * 10.0,
            description: default_description(label),
            variant,
            readout: if unit == "Hz" { Readout::Frequency } else { Readout::Number },
        }
    }

    pub fn logarithmic(mut self, value: bool) -> Self {
        self.logarithmic = value;
        self
    }
    pub fn integer(mut self) -> Self {
        self.integer = true;
        self.step = self.step.round().max(1.0);
        self.small_change = self.small_change.round().max(1.0);
        self.large_change = self.large_change.round().max(1.0);
        self.format = "0".into();
        self
    }
    pub fn primary(mut self, value: bool) -> Self {
        self.primary = value;
        self
    }
    pub fn format(mut self, format: &str) -> Self {
        if !self.integer {
            self.format = format.into();
        }
        self
    }
    pub fn changes(mut self, small: f64, large: f64) -> Self {
        self.small_change = small;
        self.large_change = large;
        self
    }
    pub fn detail(mut self, detail: &str) -> Self {
        self.detail = detail.into();
        self
    }
    pub fn description(mut self, description: &str) -> Self {
        if !description.is_empty() {
            self.description = description.into();
        }
        self
    }
    /// A left-right position: -1 is fully left, 1 fully right.
    pub fn pan(mut self) -> Self {
        self.readout = Readout::Pan;
        self
    }

    pub fn bound(&self, value: f64) -> f64 {
        let value = if value.is_finite() { value } else if self.default.is_finite() { self.default } else { self.minimum };
        let value = if self.integer { value.round() } else { value };
        value.clamp(self.minimum, self.maximum)
    }

    pub fn normalize(&self, value: f64) -> f64 {
        if self.logarithmic {
            (value / self.minimum).ln() / (self.maximum / self.minimum).ln()
        } else {
            (value - self.minimum) / (self.maximum - self.minimum)
        }
    }

    pub fn denormalize(&self, position: f64) -> f64 {
        if self.logarithmic {
            self.minimum * (self.maximum / self.minimum).powf(position)
        } else {
            self.minimum + position * (self.maximum - self.minimum)
        }
    }

    fn with_unit(&self, value: &str) -> String {
        if self.unit.is_empty() {
            value.to_owned()
        } else if self.unit == ":1" {
            format!("{value}{}", self.unit)
        } else {
            format!("{value} {}", self.unit)
        }
    }

    pub fn format_value(&self, value: f64) -> String {
        match self.readout {
            Readout::Number => self.with_unit(&format_number(value, &self.format)),
            Readout::Frequency => format_frequency(value),
            Readout::Pan => format_pan(value),
        }
    }

    /// The concise value when it reads back as the same one, else up to six
    /// decimals: enough for any value a control can set, without the tail
    /// binary fractions leave behind.
    pub fn format_exact(&self, value: f64) -> String {
        const EXACT: &str = "0.######";
        let concise = self.format_value(value);
        if self.read(&concise).is_some_and(|shown| (shown - value).abs() < 1e-6) {
            return concise;
        }
        match self.readout {
            Readout::Number => self.with_unit(&format_number(value, EXACT)),
            Readout::Frequency => format!("{} Hz", format_number(value, EXACT)),
            Readout::Pan => pan_text(value, EXACT),
        }
    }

    /// Reads entry text without checking the range.
    fn read(&self, text: &str) -> Option<f64> {
        match self.readout {
            Readout::Number => parse_number(strip_unit(text, self.unit).map_or(text, str::trim_end)),
            Readout::Frequency => parse_frequency(text),
            Readout::Pan => parse_pan(text),
        }
    }

    /// Parses entry text, accepting the unit suffix and a Unicode minus.
    pub fn parse(&self, text: &str) -> Option<f64> {
        let text = text.replace('−', "-");
        let value = self.read(text.trim())?;
        (value.is_finite() && value >= self.minimum && value <= self.maximum && (!self.integer || value == value.trunc())).then_some(value)
    }

    pub fn range_text(&self) -> String {
        format!("{} to {}", self.format_value(self.minimum), self.format_value(self.maximum))
    }

    pub fn entry_requirement(&self) -> String {
        if self.readout == Readout::Pan {
            return "Enter C for center, or L or R with a number up to 100, such as L 50.".into();
        }
        format!(
            "Enter {} from {} to {}.",
            if self.integer { "a whole number" } else { "a number" },
            self.format_value(self.minimum),
            self.format_value(self.maximum)
        )
    }

    /// What the entry field accepts, for the accessible descriptions.
    fn entry_example(&self) -> &'static str {
        match self.readout {
            Readout::Number => "a number",
            Readout::Frequency => "a frequency such as 1200 or 1.2k",
            Readout::Pan => "a position such as L 50, R 50 or C",
        }
    }

    /// About the longest value the dial shows.
    fn widest_text(&self) -> String {
        if self.readout == Readout::Frequency {
            return "12.345 kHz".into();
        }
        let (low, high) = (self.format_value(self.minimum), self.format_value(self.maximum));
        if low.len() > high.len() { low } else { high }
    }

    /// The fine version of a change. It is still a whole number of steps, so
    /// it always shows and a whole-number dial keeps moving.
    fn fine_change(&self, amount: f64) -> f64 {
        (amount * fine_factor(true) / self.step).round().max(1.0) * self.step
    }

    /// The amount a key press changes the value by.
    fn change_text(&self, change: f64) -> String {
        if self.readout == Readout::Pan { format!("{}%", format_number(change * 100.0, "0")) } else { self.format_value(change) }
    }

    /// Hover help: the control's name and what it does. How to operate a
    /// dial is the same for every dial, so it lives in Help ("Dials &
    /// values") and in the accessible descriptions below, not here.
    pub fn help(&self) -> String {
        format!("{}\n{}", self.label, self.description)
    }

    /// Accessible description of the dial face: purpose, range and operation.
    pub fn face_description(&self, default: f64) -> String {
        format!(
            "{} {}. Drag vertically; Escape cancels the drag. Arrow keys adjust; Page Up and Page Down adjust by {}. Hold Shift for fine adjustment. Home and End go to the lowest and highest value. Type {} to edit the exact value. Delete or double-click resets to {}. Right-click for fine steps.",
            self.description,
            self.range_text(),
            self.change_text(self.large_change),
            self.entry_example(),
            self.format_value(default)
        )
    }

    /// Accessible description of the exact-value entry.
    pub fn entry_description(&self, default: f64) -> String {
        format!(
            "{} {}. Type {}. Enter applies; Tab applies and moves between controls; clicking away applies a valid value. Escape cancels. Double-click resets to {}.",
            self.description,
            self.range_text(),
            self.entry_example(),
            self.format_value(default)
        )
    }
}

fn default_description(label: &str) -> String {
    match label {
        "Level" => "Adjusts the audio level. 0 dB leaves it unchanged.".into(),
        "Low" => "Boosts or cuts bass around the 200 Hz shelf.".into(),
        "Mid" => "Boosts or cuts midrange around 1 kHz.".into(),
        "High" => "Boosts or cuts treble around the 5 kHz shelf.".into(),
        "Frequency" => "Sets the frequency affected by the selected EQ band.".into(),
        "Band gain" => "Boosts or cuts the selected EQ band.".into(),
        "Width / Q" => "Sets the band's width. Higher Q affects a narrower range of frequencies.".into(),
        _ => format!("Adjusts {}.", label.to_lowercase()),
    }
}

/// `text` without `unit` at its end, compared ignoring case. The cut is
/// found in `text` itself: lower-casing can change how many bytes a
/// character takes, so the unit's length does not say where it starts.
fn strip_unit<'a>(text: &'a str, unit: &str) -> Option<&'a str> {
    if unit.is_empty() {
        return None;
    }
    let unit = unit.to_lowercase();
    text.char_indices().map(|(start, _)| start).find(|&start| text[start..].to_lowercase() == unit).map(|start| &text[..start])
}

/// The user's decimal separator (current culture).
pub fn decimal_separator() -> char {
    static SEPARATOR: OnceLock<char> = OnceLock::new();
    *SEPARATOR.get_or_init(|| {
        use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SDECIMAL};
        let mut buffer = [0u16; 8];
        // SAFETY: valid buffer; null locale name means the user default.
        let length = unsafe { GetLocaleInfoEx(windows::core::PCWSTR::null(), LOCALE_SDECIMAL, Some(&mut buffer)) };
        if length > 1 {
            String::from_utf16_lossy(&buffer[..(length as usize - 1)]).chars().next().unwrap_or('.')
        } else {
            '.'
        }
    })
}

fn localize(text: &str) -> String {
    let separator = decimal_separator();
    if separator == '.' { text.to_owned() } else { text.replace('.', &separator.to_string()) }
}

pub fn parse_number(text: &str) -> Option<f64> {
    let separator = decimal_separator();
    let normalized: String = text.trim().chars().map(|c| if c == separator { '.' } else { c }).collect();
    if normalized.is_empty() || normalized.contains(char::is_whitespace) {
        return None;
    }
    normalized.parse::<f64>().ok()
}

/// .NET custom numeric format subset: `0`, `0.0`, `0.###`, `0.0##` …
pub fn format_number(value: f64, format: &str) -> String {
    let (required, optional) = match format.split_once('.') {
        Some((_, fraction)) => (fraction.chars().filter(|&c| c == '0').count(), fraction.chars().filter(|&c| c == '#').count()),
        None => (0, 0),
    };
    let decimals = required + optional;
    let rounded = {
        // Away-from-zero rounding, like .NET formatting.
        let factor = 10f64.powi(decimals as i32);
        let scaled = (value.abs() * factor).round() / factor;
        scaled.copysign(value)
    };
    let mut text = format!("{rounded:.decimals$}");
    if optional > 0 {
        let keep = text.find('.').map_or(text.len(), |dot| dot + 1 + required);
        while text.len() > keep && text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text.starts_with('-') && text[1..].chars().all(|c| c == '0' || c == '.') {
        text.remove(0);
    }
    localize(&text)
}

/// A frequency to the nearest hertz: `80 Hz`, and from 1000 Hz up in
/// kilohertz without trailing zeros, `1.25 kHz`.
pub fn format_frequency(hertz: f64) -> String {
    let rounded = hertz.round();
    if rounded.abs() >= 1000.0 { format!("{} kHz", format_number(rounded / 1000.0, "0.###")) } else { format!("{} Hz", format_number(rounded, "0")) }
}

/// Reads a frequency in hertz (`1200`, `1200 Hz`) or kilohertz (`1.2k`,
/// `1.2 kHz`).
pub fn parse_frequency(text: &str) -> Option<f64> {
    let text = text.trim();
    for unit in ["kHz", "k"] {
        if let Some(number) = strip_unit(text, unit) {
            // The product can miss a whole number of hertz by a rounding error.
            return parse_number(number).map(|kilohertz| round_to(kilohertz * 1000.0, 6));
        }
    }
    parse_number(strip_unit(text, "Hz").unwrap_or(text))
}

fn pan_text(position: f64, format: &str) -> String {
    let percent = format_number(position.abs() * 100.0, format);
    if percent == "0" {
        "C".into()
    } else {
        format!("{} {percent}", if position < 0.0 { "L" } else { "R" })
    }
}

/// A left-right position from -1 to 1 as a side and a percentage: `L 50`,
/// `C`, `R 50`.
pub fn format_pan(position: f64) -> String {
    pan_text(position, "0")
}

/// Reads a left-right position: `C`, a side before or after its percentage
/// (`L 50`, `50L`), or a percentage from -100 (left) to 100 (right).
pub fn parse_pan(text: &str) -> Option<f64> {
    fn side(letter: Option<&str>) -> Option<f64> {
        match letter {
            Some("L" | "l") => Some(-1.0),
            Some("R" | "r") => Some(1.0),
            _ => None,
        }
    }
    let text = text.trim();
    if text.eq_ignore_ascii_case("c") || text.eq_ignore_ascii_case("center") {
        return Some(0.0);
    }
    let last = text.len().saturating_sub(1);
    let (sign, number) = if let Some(sign) = side(text.get(..1)) {
        (Some(sign), &text[1..])
    } else if let Some(sign) = side(text.get(last..)) {
        (Some(sign), &text[..last])
    } else {
        (None, text)
    };
    let number = number.trim();
    let percent = parse_number(number.strip_suffix('%').unwrap_or(number))?;
    // Adding zero turns a negative zero into a plain one.
    match sign {
        Some(sign) => (percent >= 0.0).then_some(sign * percent / 100.0 + 0.0),
        None => Some(percent / 100.0 + 0.0),
    }
}

/// Per-dial interaction state, kept between frames.
#[derive(Clone, Debug, Default)]
pub struct DialState {
    pub dragging: bool,
    drag_position: f64,
    /// The value before the drag, restored when Escape cancels it.
    drag_start: f64,
    pub draft: Option<String>,
    pub invalid: bool,
    entry_had_focus: bool,
    /// The entry took focus from a pointer press that is still held: whether
    /// that was a plain click (select everything) or the start of a drag
    /// selection (keep it) is decided when the button is released.
    select_all_on_release: bool,
    /// Exact entry was started by typing on the dial face: the entry opens
    /// with that text and the caret after it, so the next key continues it.
    continue_typing: bool,
}

/// What happened this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub changed: Option<f64>,
    pub gesture_started: bool,
    pub gesture_ended: bool,
    /// Escape cancelled the drag; `changed` holds the value it began with.
    /// Comes instead of `gesture_ended`.
    pub gesture_cancelled: bool,
    pub editing: bool,
}

/// Paints the dial face (86-unit design scaled into `rect`).
pub fn paint_face(painter: &egui::Painter, rect: Rect, position: f64, default_position: f64, focused: bool, enabled: bool) {
    let s = rect.width() / 86.0;
    let center = rect.center();
    let at = |degrees: f64, radius: f32| {
        let angle = degrees.to_radians();
        Pos2::new(center.x + angle.sin() as f32 * radius * s, center.y - angle.cos() as f32 * radius * s)
    };
    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(theme::DISABLED_OPACITY) };
    let arc = |first: f64, last: f64| -> Vec<Pos2> { (0..=48).map(|i| at(first + (last - first) * f64::from(i) / 48.0, 34.0)).collect() };
    painter.add(egui::Shape::line(arc(-135.0, 135.0), Stroke::new(3.0 * s, fade(theme::dial_track()))));
    let angle = -135.0 + position * 270.0;
    let default_angle = -135.0 + default_position * 270.0;
    if (angle - default_angle).abs() > 0.001 {
        painter.add(egui::Shape::line(arc(default_angle, angle), Stroke::new(3.0 * s, fade(theme::node_audio()))));
    }
    for i in -2..=2 {
        painter.line_segment([at(f64::from(i) * 67.5, 39.0), at(f64::from(i) * 67.5, 42.0)], Stroke::new(s, fade(theme::muted())));
    }
    painter.line_segment([at(default_angle, 39.0), at(default_angle, 42.0)], Stroke::new(s, fade(theme::text())));
    super::widgets::circle(
        painter,
        center,
        27.0 * s,
        fade(theme::button_face()),
        Stroke::new(if focused { 2.0 } else { 1.0 } * s, fade(if focused { theme::focus() } else { theme::node_outline() })),
    );
    let pointer = [at(angle, 13.0), at(angle, 23.0)];
    painter.line_segment(pointer, Stroke::new(2.5 * s, fade(theme::text())));
    painter.circle_filled(pointer[0], 1.25 * s, fade(theme::text()));
    painter.circle_filled(pointer[1], 1.25 * s, fade(theme::text()));
}

/// Interacts with and paints one dial. `face` and `entry` are screen rects;
/// `scale` is the canvas zoom (drag distances are in world units).
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    id: Id,
    spec: &Spec,
    value: f64,
    default: f64,
    state: &mut DialState,
    face: Rect,
    entry: Rect,
    scale: f32,
    enabled: bool,
) -> Outcome {
    let mut outcome = Outcome::default();
    let value = spec.bound(value);
    let default = spec.bound(default);
    let face_id = id.with("face");
    let response = ui.interact(face, face_id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::slider(enabled, value, &spec.label));
    let focused = response.has_focus();
    ui.ctx().accesskit_node_builder(face_id, |node| {
        use egui::accesskit::Action;
        node.set_min_numeric_value(spec.minimum);
        node.set_max_numeric_value(spec.maximum);
        node.set_numeric_value_step(spec.small_change);
        // As shown: a bare 0.5 does not say "R 50", nor 1250 "1.25 kHz".
        node.set_value(spec.format_value(value));
        if enabled {
            node.add_action(Action::SetValue);
            if value < spec.maximum { node.add_action(Action::Increment); }
            if value > spec.minimum { node.add_action(Action::Decrement); }
        }
    });
    if enabled {
        let requested = ui.input(|input| {
            use egui::accesskit::{Action, ActionData};
            let explicit = input.accesskit_action_requests(face_id, Action::SetValue).filter_map(|request| match &request.data {
                Some(ActionData::NumericValue(v)) if v.is_finite() => Some(*v),
                Some(ActionData::Value(text)) => spec.parse(text),
                _ => None,
            }).last();
            let steps = input.num_accesskit_action_requests(face_id, Action::Increment) as f64
                - input.num_accesskit_action_requests(face_id, Action::Decrement) as f64;
            explicit.or_else(|| (steps != 0.0).then_some(value + steps * spec.small_change))
        });
        if let Some(next) = requested.map(|v| spec.bound(v)) && next != value {
            outcome.changed = Some(next);
        }
        if response.double_clicked() {
            state.dragging = false;
            if value != default {
                outcome.changed = Some(default);
            }
            state.draft = None;
            state.invalid = false;
        } else if response.drag_started_by(egui::PointerButton::Primary) {
            // Only the primary button turns a dial: a middle-button drag
            // that begins over one pans the canvas and nothing else.
            response.request_focus();
            state.draft = None;
            state.invalid = false;
            state.dragging = true;
            state.drag_position = spec.normalize(value);
            state.drag_start = value;
            outcome.gesture_started = true;
        }
        // Taking the key keeps the canvas or an open window from also acting
        // on it. The drag stays over until the button is pressed again.
        if state.dragging && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            state.dragging = false;
            outcome.gesture_cancelled = true;
            outcome.changed = (value != state.drag_start).then_some(state.drag_start);
        }
        if state.dragging && response.dragged_by(egui::PointerButton::Primary) {
            let movement = -f64::from(response.drag_delta().y) / f64::from(scale.max(0.01));
            if movement != 0.0 {
                let share = fine_factor(ui.input(|i| i.modifiers.shift));
                state.drag_position = (state.drag_position + movement / 240.0 * share).clamp(0.0, 1.0);
                let next = spec.bound((spec.denormalize(state.drag_position) / spec.step).round() * spec.step);
                if next != value {
                    outcome.changed = Some(next);
                }
            }
        }
        if state.dragging && !ui.input(|i| i.pointer.primary_down()) {
            state.dragging = false;
            outcome.gesture_ended = true;
        }
        if focused {
            // Arrows adjust the value instead of moving focus, and Escape
            // cancels a drag before it leaves the dial.
            ui.memory_mut(|m| m.set_focus_lock_filter(face_id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: state.dragging }));
        }
        if focused && state.draft.is_none() {
            let (key, fine, typed) = ui.input(|i| {
                let steps = [Key::ArrowLeft, Key::ArrowDown, Key::ArrowRight, Key::ArrowUp, Key::PageDown, Key::PageUp];
                let jumps = [Key::Home, Key::End, Key::Delete];
                let fine = i.modifiers.shift_only();
                let key = steps
                    .into_iter()
                    .find(|k| i.key_pressed(*k) && (fine || i.modifiers.is_none()))
                    .or_else(|| jumps.into_iter().find(|k| i.key_pressed(*k) && i.modifiers.is_none()));
                let typed = i.events.iter().find_map(|e| match e {
                    egui::Event::Text(text) if !i.modifiers.ctrl && !i.modifiers.alt => Some(text.clone()),
                    _ => None,
                });
                (key, fine, typed)
            });
            if let Some(key) = key {
                let change = |amount: f64| if fine { spec.fine_change(amount) } else { amount };
                let next = match key {
                    Key::ArrowLeft | Key::ArrowDown => value - change(spec.small_change),
                    Key::ArrowRight | Key::ArrowUp => value + change(spec.small_change),
                    Key::PageDown => value - change(spec.large_change),
                    Key::PageUp => value + change(spec.large_change),
                    Key::Home => spec.minimum,
                    Key::End => spec.maximum,
                    _ => default,
                };
                let next = spec.bound(next);
                if next != value {
                    outcome.changed = Some(next);
                }
            } else if let Some(text) = typed {
                let separator = decimal_separator().to_string();
                let side = spec.readout == Readout::Pan && matches!(text.as_str(), "L" | "l" | "R" | "r" | "C" | "c");
                let direct = side || text.chars().all(|c| c.is_ascii_digit()) || text == "-" || text == "−" || text == separator;
                if direct && !text.is_empty() {
                    state.draft = Some(text);
                    state.invalid = false;
                    state.continue_typing = true;
                    ui.memory_mut(|m| m.request_focus(id.with("entry")));
                    // The entry takes focus within this frame; it must not
                    // insert the same keystroke a second time.
                    ui.input_mut(|i| i.events.retain(|event| !matches!(event, egui::Event::Text(_))));
                }
            }
        }
    }
    if enabled {
        // Fine steps for a pointer alone. It opens under the dial, which
        // stays in view and says what the value is, so the menu needs no words.
        let menu = egui::Popup::context_menu(&response).anchor(face.union(entry)).align(egui::RectAlign::BOTTOM).gap(theme::space::XS);
        menu.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).frame(super::widgets::menu_frame()).show(|ui| {
            let step = super::widgets::value_stepper(ui, &spec.label, &spec.format_exact(value), &spec.widest_text(), value > spec.minimum, value < spec.maximum);
            let next = spec.bound(value + f64::from(step) * spec.fine_change(spec.small_change));
            if step != 0 && next != value {
                outcome.changed = Some(next);
            }
        });
        if outcome.changed.is_some() && response.context_menu_opened() {
            state.draft = None;
            state.invalid = false;
        }
    }
    let shown = outcome.changed.unwrap_or(value);
    paint_face(ui.painter(), face, spec.normalize(shown), spec.normalize(default), focused, enabled);
    if response.hovered() || state.dragging {
        ui.ctx().set_cursor_icon(if state.dragging { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::Default });
    }
    response.tip_described(spec.help(), spec.face_description(default));

    // Exact entry.
    let entry_id = id.with("entry");
    let entry_focused = ui.memory(|m| m.has_focus(entry_id));
    if entry_focused && !state.entry_had_focus && state.draft.is_none() {
        state.draft = Some(spec.format_exact(shown));
        state.invalid = false;
    }
    let mut text = state.draft.clone().unwrap_or_else(|| if entry_focused { spec.format_exact(shown) } else { spec.format_value(shown) });
    let border = if state.invalid {
        theme::mute()
    } else if entry_focused {
        theme::focus()
    } else if ui.rect_contains_pointer(entry) {
        theme::control_border()
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter();
    painter.rect(entry, theme::RADIUS_CONTROL * scale, theme::well(), Stroke::new(scale.max(0.5), border), egui::StrokeKind::Inside);
    let font = theme::font(theme::font_size::MONO * scale, Weight::Mono);
    let mut edit = egui::TextEdit::singleline(&mut text)
        .id(entry_id)
        .font(font)
        .frame(egui::Frame::NONE)
        .align(egui::Align2::CENTER_CENTER)
        .char_limit(24)
        .desired_width(entry.width())
        .min_size(entry.size())
        .text_color(if enabled { theme::text() } else { theme::with_opacity(theme::text(), theme::DISABLED_OPACITY) });
    if !enabled {
        edit = edit.interactive(false);
    }
    let output = edit.show(&mut super::widgets::field_ui(ui, entry));
    let response: egui::Response = output.response.response;
    // A bare text field is anonymous to assistive technology.
    ui.ctx().accesskit_node_builder(entry_id, |node| node.set_label(format!("{} value", spec.label)));
    let selection = output.cursor_range;
    let pointer_down = ui.input(|i| i.pointer.primary_down());
    // Selecting everything makes typing replace the value. It must not fight
    // a drag selection, though: the press that gives the entry focus also
    // sets the selection's anchor, and forcing a range over it mid-gesture
    // collapsed right-to-left drags. So focus from the keyboard (or a click
    // completed within one frame) selects everything at once, while focus
    // from a held press waits for the release and then selects everything
    // only if no selection was dragged (a plain click).
    let mut select_all = false;
    if response.gained_focus() && std::mem::take(&mut state.continue_typing) {
        // Typed on the dial face: keep what was typed and continue after it.
        let mut text_state = output.state.clone();
        let end = egui::text::CCursor::new(text.chars().count());
        text_state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        text_state.store(ui.ctx(), entry_id);
    } else if response.gained_focus() {
        if pointer_down {
            state.select_all_on_release = true;
        } else {
            select_all = true;
        }
    } else if state.select_all_on_release && !pointer_down {
        state.select_all_on_release = false;
        select_all = response.has_focus() && selection.is_none_or(|range| range.primary.index == range.secondary.index);
    }
    if !response.has_focus() {
        state.select_all_on_release = false;
    }
    if select_all {
        let mut text_state = output.state;
        let length = text.chars().count();
        text_state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(length))));
        text_state.store(ui.ctx(), entry_id);
    }
    if response.has_focus() {
        state.draft = Some(text.clone());
        outcome.editing = true;
    }
    let (enter, escape, tab) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape), i.key_pressed(Key::Tab)));
    if response.double_clicked() && enabled {
        if value != default {
            outcome.changed = Some(default);
        }
        state.draft = Some(spec.format_exact(default));
        state.invalid = false;
    }
    if state.entry_had_focus && escape {
        // An open window would close on the same key.
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        state.draft = None;
        state.invalid = false;
        response.surrender_focus();
    } else if response.lost_focus() || (response.has_focus() && enter) {
        if let Some(draft) = state.draft.take() {
            if draft != spec.format_exact(shown) && draft != spec.format_value(shown) {
                match spec.parse(&draft) {
                    Some(parsed) => {
                        state.invalid = false;
                        let parsed = spec.bound(parsed);
                        if parsed != value {
                            outcome.changed = Some(parsed);
                        }
                    }
                    None => {
                        state.invalid = true;
                        state.draft = Some(draft);
                        if enter || tab {
                            response.request_focus();
                        }
                    }
                }
            } else {
                state.invalid = false;
            }
        }
        if enter && !state.invalid {
            response.surrender_focus();
        }
    }
    let response = if state.invalid {
        response.tip(format!("Value not applied\n{}", spec.entry_requirement()))
    } else {
        response.tip_described(spec.help(), spec.entry_description(default))
    };
    state.entry_had_focus = response.has_focus();
    outcome.editing |= state.draft.is_some() || state.invalid;
    outcome
}

/// Height of a dial with its name above and its entry below, for a face
/// `face` high: the title and 2 of space, the face and 1 of space, the entry.
pub const fn tile_height_for(face: f32) -> f32 {
    TILE_TITLE + theme::space::XXS + face + 1.0 + ENTRY_HEIGHT
}

/// Height of a grouped (`compact` or `tile`) dial at scale 1.
pub fn tile_height(spec: &Spec) -> f32 {
    tile_height_for(if spec.primary { FACE_PRIMARY } else { FACE_SECONDARY })
}

/// A grouped dial outside the canvas, `width` wide with its top at `top_left`.
#[allow(clippy::too_many_arguments)]
pub fn tile(ui: &mut Ui, id: Id, spec: &Spec, value: f64, default: f64, state: &mut DialState, top_left: Pos2, width: f32, enabled: bool) -> Outcome {
    let face_size = if spec.primary { FACE_PRIMARY } else { FACE_SECONDARY };
    let title = Rect::from_min_size(top_left, Vec2::new(width, TILE_TITLE));
    let color = if enabled { theme::text() } else { theme::with_opacity(theme::text(), theme::DISABLED_OPACITY) };
    ui.painter().text(title.center(), egui::Align2::CENTER_CENTER, &spec.label, theme::font(theme::font_size::CAPTION, Weight::SemiBold), color);
    let slot_top = title.bottom() + theme::space::XXS;
    let face = Rect::from_center_size(Pos2::new(title.center().x, slot_top + face_size / 2.0), Vec2::splat(face_size));
    let entry_width = ENTRY_WIDTH.min(width);
    let entry = Rect::from_min_size(Pos2::new(title.center().x - entry_width / 2.0, slot_top + face_size + 1.0), Vec2::new(entry_width, ENTRY_HEIGHT));
    show(ui, id, spec, value, default, state, face, entry, 1.0, enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_dotnet() {
        assert_eq!(format_number(12.0, "0.###"), "12");
        assert_eq!(format_number(12.3456, "0.###"), "12.346");
        assert_eq!(format_number(4.0, "0.0##"), "4.0");
        assert_eq!(format_number(-0.04, "0.0"), "0.0");
        assert_eq!(format_number(2.5, "0"), "3");
        assert_eq!(step_format(0.1, "dB"), "0.0");
        assert_eq!(step_format(1.0, "dB"), "0.0");
        assert_eq!(step_format(1.0, "Hz"), "0");
        assert_eq!(step_format(0.01, ""), "0.00");
        let spec = Spec::new("g", "Level", -60.0, 12.0, 0.1, "dB", 0.0, Variant::Row);
        assert_eq!(spec.format_value(-6.0), "-6.0 dB");
        assert_eq!(spec.parse("−6 dB"), Some(-6.0));
        assert_eq!(spec.parse("13"), None);
        let ratio = Spec::new("r", "Ratio", 1.0, 20.0, 0.1, ":1", 4.0, Variant::Tile).format("0.0##");
        assert_eq!(ratio.format_value(4.0), "4.0:1");
        assert_eq!(ratio.format_exact(4.123_45), "4.12345:1");
    }

    /// N-10: the Kelvin sign lower-cases to a one-byte `k` but takes three
    /// bytes itself, so cutting the unit's byte length off the entry split
    /// that character and panicked.
    #[test]
    fn a_unit_typed_in_another_case_or_width_is_stripped_safely() {
        let spec = Spec::new("f", "Cutoff", 0.0, 20.0, 0.1, "k", 1.0, Variant::Row);
        assert_eq!(spec.parse("5\u{212A}"), Some(5.0));
        assert_eq!(spec.parse("5 K"), Some(5.0));
        assert_eq!(spec.parse("5k"), Some(5.0));
        assert_eq!(spec.parse("\u{212A}"), None);
        let level = Spec::new("g", "Level", -60.0, 12.0, 0.1, "dB", 0.0, Variant::Row);
        assert_eq!(level.parse(" -6.5 DB "), Some(-6.5));
        assert_eq!(level.parse("-6.5"), Some(-6.5));
        assert_eq!(level.parse("-6.5 d"), None);
        assert_eq!(level.parse("dB"), None);
        assert_eq!(strip_unit("5", ""), None);
    }

    fn cutoff() -> Spec {
        Spec::new("f", "Cutoff", 20.0, 20000.0, 1.0, "Hz", 80.0, Variant::Tile).logarithmic(true)
    }

    fn position() -> Spec {
        Spec::new("p", "L / R", -1.0, 1.0, 0.01, "", 0.0, Variant::Tile).pan()
    }

    /// Texts below are written with a point; the user's separator may differ.
    fn local(text: &str) -> String {
        localize(text)
    }

    #[test]
    fn frequencies_read_in_kilohertz_from_a_thousand_hertz() {
        for (hertz, shown) in [
            (20.0, "20 Hz"),
            (80.0, "80 Hz"),
            (999.4, "999 Hz"),
            (999.6, "1 kHz"),
            (1000.0, "1 kHz"),
            (1250.0, "1.25 kHz"),
            (12000.0, "12 kHz"),
            (12345.0, "12.345 kHz"),
            (20000.0, "20 kHz"),
        ] {
            assert_eq!(format_frequency(hertz), local(shown));
            assert_eq!(cutoff().format_value(hertz), local(shown), "dials use the same text");
        }
        for (typed, hertz) in [
            ("1200", 1200.0),
            ("1200 Hz", 1200.0),
            ("1200hz", 1200.0),
            ("1.2k", 1200.0),
            ("1.2 K", 1200.0),
            ("1.2 kHz", 1200.0),
            ("1.2KHZ", 1200.0),
            (" 80 ", 80.0),
        ] {
            assert_eq!(cutoff().parse(&local(typed)), Some(hertz), "{typed:?}");
        }
        for typed in ["", "k", "kHz", "Hz", "1.2 k Hz k", "21k", "19", "1.2m"] {
            assert_eq!(cutoff().parse(&local(typed)), None, "{typed:?}");
        }
        assert_eq!(cutoff().entry_requirement(), "Enter a number from 20 Hz to 20 kHz.");
    }

    #[test]
    fn positions_read_as_a_side_and_a_percentage() {
        for (value, shown) in [(0.0, "C"), (-0.0, "C"), (0.004, "C"), (-0.5, "L 50"), (0.5, "R 50"), (-1.0, "L 100"), (1.0, "R 100"), (0.07, "R 7")] {
            assert_eq!(format_pan(value), shown);
            assert_eq!(position().format_value(value), shown, "dials use the same text");
        }
        for (typed, value) in [
            ("L50", -0.5),
            ("50L", -0.5),
            ("l 50", -0.5),
            ("R 25", 0.25),
            ("25 r", 0.25),
            ("R 25%", 0.25),
            ("C", 0.0),
            ("c", 0.0),
            ("Center", 0.0),
            ("0", 0.0),
            ("L0", 0.0),
            ("-100", -1.0),
            ("−30", -0.3),
            ("100", 1.0),
            ("12.5", 0.125),
        ] {
            let parsed = position().parse(&local(typed));
            assert_eq!(parsed, Some(value), "{typed:?}");
            assert!(parsed.is_some_and(|v| v != 0.0 || v.is_sign_positive()), "{typed:?} is not a negative zero");
        }
        for typed in ["", "L", "R", "L -50", "101", "L 101", "LR 5", "L 5 R", "middle", "é"] {
            assert_eq!(position().parse(&local(typed)), None, "{typed:?}");
        }
    }

    /// What a dial shows can be typed back for the same value, to the
    /// precision shown.
    #[test]
    fn shown_values_read_back() {
        for step in 0..=200 {
            let value = f64::from(step - 100) * 0.01;
            let read = position().parse(&position().format_value(value)).expect("a shown position reads back");
            assert!((read - value).abs() < 1e-9, "{value}: {read}");
        }
        for step in 0..=1000 {
            let hertz = cutoff().denormalize(f64::from(step) / 1000.0).round();
            assert_eq!(cutoff().parse(&cutoff().format_value(hertz)), Some(hertz));
        }
        // Values between two steps show every digit once the entry is open.
        for (spec, value, exact) in [
            (cutoff(), 1234.5, "1234.5 Hz"),
            (cutoff(), 1234.0, "1.234 kHz"),
            (position(), 0.123, "R 12.3"),
            (position(), -0.5, "L 50"),
        ] {
            assert_eq!(spec.format_exact(value), local(exact));
            let read = spec.parse(&spec.format_exact(value)).expect("the exact text reads back");
            assert!((read - value).abs() < 1e-9, "{value}: {read}");
        }
        // Three steps of 0.1 are not exactly 0.3; the entry must not say so.
        let level = Spec::new("g", "Level", -60.0, 12.0, 0.1, "dB", 0.0, Variant::Row);
        assert_eq!(level.format_exact(3.0 * 0.1), local("0.3 dB"));
    }

    #[test]
    fn shift_leaves_exactly_a_fifth_of_a_change() {
        assert_eq!(fine_factor(true), 0.2);
        assert_eq!(fine_factor(false), 1.0);
    }

    #[test]
    fn descriptions_follow_the_readout() {
        let pan = position().face_description(0.0);
        for expected in ["L 100 to R 100", "adjust by 10%", "such as L 50, R 50 or C", "Home and End go to the lowest and highest value", "Delete or double-click resets to C"] {
            assert!(pan.contains(expected), "{expected:?} in {pan}");
        }
        let frequency = cutoff().entry_description(80.0);
        for expected in ["20 Hz to 20 kHz", "such as 1200 or 1.2k", "resets to 80 Hz"] {
            assert!(frequency.contains(expected), "{expected:?} in {frequency}");
        }
    }
}

#[cfg(test)]
#[path = "dial_tests.rs"]
mod interaction_tests;
