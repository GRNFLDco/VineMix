//! The graphical equalizer and its band controls.
//!
//! Up to eight bands on a log-frequency, ±24 dB plot with the combined
//! biquad response and the live output spectrum. Points drag (Shift for
//! fine, Escape to cancel), Ctrl-click toggles selection, empty-space drags
//! box-select, double-click adds or resets, and the context menu changes
//! shape.

use crate::ui::widgets::Tip as _;
use std::collections::BTreeSet;

use eframe::egui::{self, Align2, Key, Pos2, Rect, Sense, Stroke, Vec2};
use vinemix_model::config::{EqBand, GraphNode};

use super::dial::{self, Spec, Variant};
use super::node_view::ItemCtx;
use super::theme::{self, Weight};
use super::widgets;
use crate::graph;

pub const MAXIMUM_BANDS: usize = 8;
const MIN_F: f64 = 20.0;
const MAX_F: f64 = 20000.0;
const MIN_G: f64 = -24.0;
const MAX_G: f64 = 24.0;
const POINT_RADIUS: f32 = 10.0;
const HIT_RADIUS: f32 = 15.0;

/// Height of the row of band dials under the plot.
pub const DETAILS_HEIGHT: f32 = dial::tile_height_for(dial::FACE_PRIMARY);

#[derive(Clone, Debug)]
struct BoxSelection {
    origin: Pos2,
    pointer: Pos2,
    additive: bool,
    moved: bool,
    before: BTreeSet<usize>,
    primary_before: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct EqState {
    selection: BTreeSet<usize>,
    selected: Option<usize>,
    hovered: Option<usize>,
    dragged: Option<usize>,
    last_pointer: Pos2,
    selecting: Option<BoxSelection>,
    feedback: Option<String>,
    band_count: usize,
    spectrum: [f32; 128],
    spectrum_frame: u64,
    spectrum_revision: u64,
    spectrum_received: f64,
    spectrum_visible: bool,
    menu_point: Pos2,
    menu_band: Option<usize>,
}

impl Default for EqState {
    fn default() -> Self {
        Self {
            selection: BTreeSet::new(),
            selected: Some(0),
            hovered: None,
            dragged: None,
            last_pointer: Pos2::ZERO,
            selecting: None,
            feedback: None,
            band_count: 0,
            spectrum: [-90.0; 128],
            spectrum_frame: 0,
            spectrum_revision: 0,
            spectrum_received: f64::NEG_INFINITY,
            spectrum_visible: false,
            menu_point: Pos2::ZERO,
            menu_band: None,
        }
    }
}

fn supports_gain(band: &EqBand) -> bool {
    !matches!(band.band_type.as_str(), "lowPass" | "highPass" | "notch")
}

/// The graph inside the plot. Both sides leave room for one scale: gain on
/// the left, the measured level on the right.
pub(crate) fn plot_bounds(size: Vec2) -> Rect {
    const SIDE: f32 = 40.0;
    Rect::from_min_size(Pos2::new(SIDE, 35.0), Vec2::new((size.x - 2.0 * SIDE).max(1.0), (size.y - 72.0).max(1.0)))
}

fn band_to_point(frequency: f64, gain: f64, plot: Rect) -> Pos2 {
    let frequency = if frequency.is_finite() { frequency } else { 1000.0 }.clamp(MIN_F, MAX_F);
    let gain = if gain.is_finite() { gain } else { 0.0 }.clamp(MIN_G, MAX_G);
    Pos2::new(
        plot.left() + ((frequency / MIN_F).ln() / (MAX_F / MIN_F).ln()) as f32 * plot.width(),
        plot.top() + ((MAX_G - gain) / (MAX_G - MIN_G)) as f32 * plot.height(),
    )
}

fn point_to_band(point: Pos2, plot: Rect) -> (f64, f64) {
    let x = f64::from((point.x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0);
    let y = f64::from((point.y - plot.top()) / plot.height().max(1.0)).clamp(0.0, 1.0);
    (MIN_F * (MAX_F / MIN_F).powf(x), MAX_G - y * (MAX_G - MIN_G))
}

/// One band's magnitude response at `frequency` (RBJ cookbook, 48 kHz).
pub fn response_db(band: &EqBand, frequency: f64) -> f64 {
    if !band.enabled || !frequency.is_finite() || !band.frequency_hz.is_finite() || !band.gain_db.is_finite() || !band.q.is_finite() {
        return 0.0;
    }
    let w0 = 2.0 * std::f64::consts::PI * band.frequency_hz.clamp(MIN_F, MAX_F) / 48000.0;
    let (c, s) = (w0.cos(), w0.sin());
    let q = band.q.clamp(0.1, 20.0);
    let alpha = s / (2.0 * q);
    let a = 10f64.powf(band.gain_db.clamp(MIN_G, MAX_G) / 40.0);
    let beta = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = match band.band_type.as_str() {
        "lowShelf" => (
            a * ((a + 1.0) - (a - 1.0) * c + beta),
            2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - beta),
            (a + 1.0) + (a - 1.0) * c + beta,
            -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - beta,
        ),
        "highShelf" => (
            a * ((a + 1.0) + (a - 1.0) * c + beta),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - beta),
            (a + 1.0) - (a - 1.0) * c + beta,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - beta,
        ),
        "highPass" => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
        "lowPass" => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
        "notch" => (1.0, -2.0 * c, 1.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
        _ => (1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a),
    };
    let w = 2.0 * std::f64::consts::PI * frequency.clamp(MIN_F, MAX_F) / 48000.0;
    let nr = b0 + b1 * w.cos() + b2 * (2.0 * w).cos();
    let ni = -b1 * w.sin() - b2 * (2.0 * w).sin();
    let dr = a0 + a1 * w.cos() + a2 * (2.0 * w).cos();
    let di = -a1 * w.sin() - a2 * (2.0 * w).sin();
    let result = 10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di).max(1e-20)).max(1e-12).log10();
    if result.is_finite() { result } else { 0.0 }
}

pub fn combined_response_db(bands: &[EqBand], bypassed: bool, frequency: f64) -> f64 {
    if bypassed { 0.0 } else { bands.iter().map(|b| response_db(b, frequency)).sum() }
}

fn band_effect(band: &EqBand) -> &'static str {
    match band.band_type.as_str() {
        "lowShelf" => "Boosts or cuts frequencies below its center",
        "highShelf" => "Boosts or cuts frequencies above its center",
        "notch" => "Rejects a narrow band around its center",
        "highPass" => "Reduces frequencies below its cutoff",
        "lowPass" => "Reduces frequencies above its cutoff",
        _ => "Boosts or cuts frequencies around its center",
    }
}

fn band_description(bands: &[EqBand], index: usize) -> String {
    let band = &bands[index];
    let frequency = dial::format_frequency(band.frequency_hz);
    let gain = if supports_gain(band) {
        let text = dial::format_number(band.gain_db.abs(), "0.0");
        format!("{}{text} dB", if band.gain_db > 0.0 && text != "0.0" { "+" } else if band.gain_db < 0.0 && text != "0.0" { "-" } else { "" })
    } else if band.band_type == "notch" {
        "notch".into()
    } else {
        "cutoff".into()
    };
    format!(
        "Band {} · {frequency} · {gain} · Q {}{}",
        index + 1,
        dial::format_number(band.q, "0.0###"),
        if band.enabled { "" } else { " · off" }
    )
}

/// Hover help for the EQ plot. With a band under the pointer (or selected):
/// that band's settings, what it does and whether it is in effect. Otherwise
/// what the plot shows — the measured spectrum only where there is one.
pub fn plot_help(node: &GraphNode, shown: &[EqBand], band: Option<usize>, selected: Option<usize>, full: bool, practice: bool) -> String {
    if full {
        return format!("All {MAXIMUM_BANDS} bands are in use\nRemove a band to add another.");
    }
    if let Some(index) = band.filter(|&i| i < shown.len()) {
        let band = &shown[index];
        return format!(
            "{}\n{}\n{}",
            if Some(index) == selected { format!("Selected · {}", band_description(shown, index)) } else { band_description(shown, index) },
            band_effect(band),
            if node.bypass {
                "Bypassed · EQ changes are not applied"
            } else if band.enabled {
                "Enabled"
            } else {
                "Disabled · This band does not affect audio"
            }
        );
    }
    let state = if node.bypass {
        "Bypassed · EQ settings retained".to_owned()
    } else if shown.is_empty() {
        "No bands · Audio passes without EQ changes".to_owned()
    } else {
        format!("{} / {MAXIMUM_BANDS} bands", shown.len())
    };
    if practice {
        format!("Equalizer\nPractice only · Calculated response; no audio is measured or changed.\n{state}")
    } else {
        format!("Equalizer\nLine · EQ response. Shaded · Measured output.\n{state}")
    }
}

/// Where a band started, which is where resetting puts it. Bands from older
/// files have no starting frequency and stay where they are.
fn reset_frequency(band: &EqBand) -> f64 {
    if band.reset_frequency_hz > 0.0 { band.reset_frequency_hz } else { band.frequency_hz }.clamp(MIN_F, MAX_F)
}

/// Puts the bands in `indices` back at their starting frequency and 0 dB.
/// None when they are there already.
fn reset_positions(bands: &[EqBand], indices: &BTreeSet<usize>) -> Option<Vec<EqBand>> {
    let mut next = bands.to_vec();
    for &index in indices {
        if let Some(band) = next.get_mut(index) {
            band.frequency_hz = reset_frequency(band);
            band.gain_db = 0.0;
        }
    }
    (next.as_slice() != bands).then_some(next)
}

/// Gives bands from older files a starting frequency, before an edit moves
/// them away from it.
fn publish_copy(bands: &[EqBand]) -> Vec<EqBand> {
    bands
        .iter()
        .map(|b| {
            let mut copy = b.clone();
            if copy.reset_frequency_hz <= 0.0 {
                copy.reset_frequency_hz = copy.frequency_hz;
            }
            copy
        })
        .collect()
}

impl EqState {
    /// Selects only `index` (or nothing), as a practice reset does.
    pub fn select_only(&mut self, index: Option<usize>, count: usize) {
        self.band_count = count;
        self.selection.clear();
        self.selected = index.filter(|&i| i < count);
        if let Some(i) = self.selected {
            self.selection.insert(i);
        }
        self.dragged = None;
        self.selecting = None;
    }

    /// The active band, if any.
    pub fn active(&self) -> Option<usize> {
        self.selected
    }

    fn reconcile(&mut self, count: usize) {
        if count != self.band_count {
            self.band_count = count;
            self.selection.retain(|&i| i < count);
            self.selected = self.selected.filter(|&i| i < count).or_else(|| (count > 0).then(|| count - 1).filter(|_| self.selected.is_some()));
            if let Some(selected) = self.selected {
                self.selected = Some(selected.min(count.saturating_sub(1)));
            }
            if count == 0 {
                self.selected = None;
            }
        }
        if let Some(selected) = self.selected {
            if selected >= count {
                self.selected = None;
            } else {
                self.selection.insert(selected);
            }
        }
        self.hovered = self.hovered.filter(|&i| i < count);
    }

    fn set_selection(&mut self, indices: BTreeSet<usize>, primary: Option<usize>, count: usize) {
        let indices: BTreeSet<usize> = indices.into_iter().filter(|&i| i < count).collect();
        let primary = match primary {
            Some(p) if indices.contains(&p) => Some(p),
            _ => indices.iter().next().copied(),
        };
        self.feedback = None;
        self.selection = indices;
        self.selected = primary;
    }

    /// Adds a bell band and selects it. With no room for one, says so in the
    /// plot and returns None.
    fn add_band(&mut self, bands: &[EqBand], frequency: f64, gain: f64) -> Option<Vec<EqBand>> {
        if bands.len() >= MAXIMUM_BANDS {
            self.feedback = Some(format!("All {MAXIMUM_BANDS} bands are in use. Remove a band to add another."));
            return None;
        }
        let frequency = frequency.clamp(MIN_F, MAX_F);
        let mut next = bands.to_vec();
        next.push(EqBand::new("peak", true, frequency, gain.clamp(MIN_G, MAX_G), 1.0, frequency));
        self.set_selection([bands.len()].into(), Some(bands.len()), next.len());
        self.band_count = next.len();
        Some(next)
    }

    /// Removes the bands in `removing` and selects the one now at `near`, or
    /// the last.
    fn remove_bands(&mut self, bands: &[EqBand], removing: &BTreeSet<usize>, near: usize) -> Vec<EqBand> {
        let next: Vec<EqBand> = bands.iter().enumerate().filter(|(index, _)| !removing.contains(index)).map(|(_, band)| band.clone()).collect();
        let primary = (!next.is_empty()).then(|| near.min(next.len() - 1));
        self.set_selection(primary.into_iter().collect(), primary, next.len());
        self.band_count = next.len();
        next
    }

    fn select(&mut self, index: Option<usize>, toggle: bool, count: usize) {
        match (index, toggle) {
            (None, _) => self.set_selection(BTreeSet::new(), None, count),
            (Some(i), false) => self.set_selection([i].into(), Some(i), count),
            (Some(i), true) => {
                let mut selection = self.selection.clone();
                if !selection.insert(i) {
                    selection.remove(&i);
                }
                let primary = if selection.contains(&i) { Some(i) } else { self.selected };
                self.set_selection(selection, primary, count);
            }
        }
    }

    fn apply_spectrum(&mut self, bins: Option<&[f32]>, frame: u64, revision: u64, now: f64, fresh: bool) {
        if !fresh || frame == 0 {
            self.spectrum_frame = 0;
            self.spectrum_revision = 0;
        }
        let Some(bins) = bins.filter(|b| fresh && frame != 0 && b.len() == 128 && now.is_finite() && b.iter().all(|v| v.is_finite())) else {
            self.spectrum_visible = false;
            return;
        };
        if revision == self.spectrum_revision && frame <= self.spectrum_frame {
            if now - self.spectrum_received > 0.25 {
                self.spectrum_visible = false;
            }
            return;
        }
        for (target, value) in self.spectrum.iter_mut().zip(bins) {
            *target = value.clamp(-90.0, 0.0);
        }
        self.spectrum_frame = frame;
        self.spectrum_revision = revision;
        self.spectrum_received = now;
        self.spectrum_visible = true;
    }
}

/// Moves the selection by a frequency ratio and gain delta, clamped so no
/// selected band leaves the plot. Returns the new bands when changed.
fn move_selection(bands: &[EqBand], selection: &BTreeSet<usize>, ratio: f64, delta: f64) -> Option<Vec<EqBand>> {
    if selection.is_empty() || !ratio.is_finite() || ratio <= 0.0 || !delta.is_finite() {
        return None;
    }
    let (mut min_ratio, mut max_ratio) = (0.0f64, f64::INFINITY);
    let (mut min_delta, mut max_delta) = (f64::NEG_INFINITY, f64::INFINITY);
    for &index in selection {
        let band = &bands[index];
        min_ratio = min_ratio.max(MIN_F / band.frequency_hz);
        max_ratio = max_ratio.min(MAX_F / band.frequency_hz);
        if supports_gain(band) {
            min_delta = min_delta.max(MIN_G - band.gain_db);
            max_delta = max_delta.min(MAX_G - band.gain_db);
        }
    }
    let ratio = ratio.clamp(min_ratio, max_ratio);
    let delta = delta.clamp(min_delta, max_delta);
    let mut next = bands.to_vec();
    let mut changed = false;
    for &index in selection {
        let band = &mut next[index];
        let frequency = (band.frequency_hz * ratio).clamp(MIN_F, MAX_F);
        let gain = if supports_gain(band) { (band.gain_db + delta).clamp(MIN_G, MAX_G) } else { band.gain_db };
        changed |= frequency != band.frequency_hz || gain != band.gain_db;
        band.frequency_hz = frequency;
        band.gain_db = gain;
    }
    changed.then_some(next)
}

/// Where a frame's drawn spectrum plots are listed (node ids).
pub fn spectrum_viewers_id() -> egui::Id {
    egui::Id::unique("vinemix-spectrum-viewers")
}

/// Takes the EQ nodes whose spectrum plot was drawn since the last call.
pub fn take_spectrum_viewers(ctx: &egui::Context) -> Vec<String> {
    ctx.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<Vec<String>>(spectrum_viewers_id())))
}

#[allow(clippy::too_many_lines)]
pub fn show(ctx: &mut ItemCtx<'_, '_>, plot_world: Rect, details_world: Rect) {
    let s = ctx.s;
    let node = ctx.node;
    let bands = node.eq_bands.clone();
    let count = bands.len();
    let enabled = ctx.env.can_edit;
    let screen = ctx.screen(plot_world);
    let local_size = plot_world.size();
    let plot = plot_bounds(local_size);
    let to_screen = |p: Pos2| screen.min + p.to_vec2() * s;
    let to_local = |p: Pos2| ((p - screen.min) / s).to_pos2();
    let id = ctx.id.with("eq");
    let now = ctx.env.now;
    let running = ctx.status.is_some_and(|st| st.path.state == "Running");
    let full = ctx.runtime.detail() == graph::canvas::DetailLevel::Full;
    // Only a plot that is actually on screen asks the engine to analyse its
    // spectrum (collected by the window after the frame).
    if full && ctx.status.is_some() && ctx.ui.is_rect_visible(screen) {
        let viewer = node.id.clone();
        ctx.ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<String>>(spectrum_viewers_id()).push(viewer));
    }
    let state = &mut ctx.runtime.eq;
    state.reconcile(count);
    let status = ctx.status;
    state.apply_spectrum(
        status.map(|st| st.spectrum_db.as_slice()),
        status.map_or(0, |st| st.spectrum_frame),
        status.map_or(0, |st| st.spectrum_revision),
        now,
        ctx.env.can_edit && running,
    );
    let response = ctx.ui.interact(screen, id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let band_position = |bands: &[EqBand], i: usize| band_to_point(bands[i].frequency_hz, if supports_gain(&bands[i]) { bands[i].gain_db } else { 0.0 }, plot);
    let band_at = |bands: &[EqBand], selected: Option<usize>, point: Pos2| -> Option<usize> {
        if let Some(sel) = selected.filter(|&i| i < bands.len()) {
            if band_position(bands, sel).distance(point) <= HIT_RADIUS {
                return Some(sel);
            }
        }
        let mut result = None;
        let mut nearest = HIT_RADIUS;
        for i in 0..bands.len() {
            let distance = band_position(bands, i).distance(point);
            if distance < nearest {
                result = Some(i);
                nearest = distance;
            }
        }
        result
    };
    let mut published: Option<Vec<EqBand>> = None;
    let mut gesture_started = false;
    let mut gesture_ended = false;
    let mut gesture_cancelled = false;
    let modifiers = ctx.ui.input(|i| i.modifiers);
    if let Some(pointer) = response.hover_pos() {
        if state.dragged.is_none() && state.selecting.is_none() {
            state.hovered = band_at(&bands, state.selected, to_local(pointer));
        }
    } else if state.dragged.is_none() {
        state.hovered = None;
    }
    if enabled {
        let pressed = response.is_pointer_button_down_on() && ctx.ui.input(|i| i.pointer.primary_pressed());
        if response.double_clicked() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let point = to_local(pointer);
                match band_at(&bands, state.selected, point) {
                    Some(index) => {
                        state.select(Some(index), false, count);
                        published = reset_positions(&bands, &[index].into());
                    }
                    None if plot.contains(point) => {
                        let (frequency, gain) = point_to_band(point, plot);
                        published = state.add_band(&bands, frequency, gain);
                    }
                    None => {}
                }
            }
            // The second press of the double-click had begun a drag.
            gesture_ended |= state.dragged.take().is_some();
            state.selecting = None;
        } else if pressed {
            response.request_focus();
            if let Some(pointer) = ctx.ui.input(|i| i.pointer.press_origin()) {
                let point = to_local(pointer);
                match band_at(&bands, state.selected, point) {
                    Some(index) if modifiers.ctrl => state.select(Some(index), true, count),
                    Some(index) => {
                        if state.selection.contains(&index) {
                            let selection = state.selection.clone();
                            state.set_selection(selection, Some(index), count);
                        } else {
                            state.select(Some(index), false, count);
                        }
                        if state.dragged.is_none() {
                            gesture_started = true;
                        }
                        state.dragged = Some(index);
                        state.last_pointer = point;
                    }
                    None if plot.contains(point) => {
                        state.selecting = Some(BoxSelection {
                            origin: point,
                            pointer: point,
                            additive: modifiers.ctrl,
                            moved: false,
                            before: state.selection.clone(),
                            primary_before: state.selected,
                        });
                        if !modifiers.ctrl {
                            state.select(None, false, count);
                        }
                    }
                    None if !modifiers.ctrl => state.select(None, false, count),
                    None => {}
                }
            }
        }
        // Taking the key keeps the canvas or an open window from also acting
        // on it. Nothing drags again until the button is pressed again.
        if (state.dragged.is_some() || state.selecting.is_some()) && ctx.ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            gesture_cancelled = state.dragged.take().is_some();
            if let Some(selecting) = state.selecting.take() {
                state.set_selection(selecting.before, selecting.primary_before, count);
            }
        }
        if let Some(pointer) = ctx.ui.input(|i| i.pointer.latest_pos()) {
            let point = to_local(pointer);
            if let Some(index) = state.dragged {
                if response.dragged() {
                    let delta = point - state.last_pointer;
                    state.last_pointer = point;
                    if delta != Vec2::ZERO && index < count {
                        let scale = if modifiers.shift { dial::FINE } else { 1.0 };
                        let ratio = (MAX_F / MIN_F).powf(f64::from(delta.x * scale / plot.width()).clamp(-1.0, 1.0));
                        let gain = -f64::from(delta.y * scale / plot.height()) * (MAX_G - MIN_G);
                        if let Some(next) = move_selection(&bands, &state.selection, ratio, gain) {
                            published = Some(next);
                        }
                    }
                }
            }
            if let Some(selecting) = state.selecting.as_mut() {
                selecting.pointer = Pos2::new(point.x.clamp(plot.left(), plot.right()), point.y.clamp(plot.top(), plot.bottom()));
                if selecting.moved || selecting.pointer.distance(selecting.origin) >= 3.0 {
                    selecting.moved = true;
                    let area = Rect::from_two_pos(selecting.origin, selecting.pointer);
                    let mut selection = if selecting.additive { selecting.before.clone() } else { BTreeSet::new() };
                    for i in 0..count {
                        if area.contains(band_position(&bands, i)) {
                            selection.insert(i);
                        }
                    }
                    let primary = selecting.primary_before;
                    state.set_selection(selection, primary, count);
                }
            }
        }
        if !ctx.ui.input(|i| i.pointer.primary_down()) {
            if state.dragged.take().is_some() {
                gesture_ended = true;
            }
            state.selecting = None;
        }
        if response.secondary_clicked() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let point = to_local(pointer);
                let index = band_at(&bands, state.selected, point);
                if let Some(i) = index {
                    if state.selection.contains(&i) {
                        let selection = state.selection.clone();
                        state.set_selection(selection, Some(i), count);
                    } else {
                        state.select(Some(i), false, count);
                    }
                }
                state.menu_point = point;
                state.menu_band = index;
            }
        }
        if response.has_focus() {
            // Arrows move the selected bands; without this they would also
            // move focus to a neighboring control after the first step.
            // Escape cancels a drag before it leaves the plot.
            let escape = state_is_editing(state);
            ctx.ui.memory_mut(|m| {
                m.set_focus_lock_filter(id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape });
            });
            let keys = ctx.ui.input(|i| {
                [Key::A, Key::Delete, Key::Backspace, Key::Insert, Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown, Key::Home, Key::PageUp, Key::PageDown]
                    .into_iter()
                    .filter(|k| i.key_pressed(*k))
                    .collect::<Vec<_>>()
            });
            for key in keys {
                let current = published.clone().unwrap_or_else(|| bands.clone());
                let count = current.len();
                match key {
                    Key::A if modifiers.ctrl => {
                        let primary = state.selected.or(Some(0));
                        state.set_selection((0..count).collect(), primary, count);
                    }
                    Key::Delete | Key::Backspace if !modifiers.ctrl => {
                        if let Some(selected) = state.selected {
                            let removing = state.selection.clone();
                            published = Some(state.remove_bands(&current, &removing, selected));
                        }
                    }
                    Key::Insert if !modifiers.ctrl => {
                        if let Some(next) = state.add_band(&current, 1000.0, 0.0) {
                            published = Some(next);
                        }
                    }
                    Key::ArrowLeft | Key::ArrowRight if modifiers.ctrl => {
                        if count > 0 {
                            let next = match state.selected {
                                None => 0,
                                Some(i) => (i + if key == Key::ArrowRight { 1 } else { count - 1 }) % count,
                            };
                            if modifiers.shift {
                                let mut selection = state.selection.clone();
                                selection.insert(next);
                                state.set_selection(selection, Some(next), count);
                            } else {
                                state.select(Some(next), false, count);
                            }
                        }
                    }
                    _ if modifiers.ctrl => {}
                    Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Home | Key::PageUp | Key::PageDown => {
                        if state.selected.is_none() && count > 0 {
                            state.select(Some(0), false, count);
                        }
                        let Some(selected) = state.selected else { continue };
                        let share = dial::fine_factor(modifiers.shift);
                        let frequency_step = 2f64.powf(share / 12.0);
                        let gain_step = 0.5 * share;
                        let next = match key {
                            Key::ArrowLeft => move_selection(&current, &state.selection, 1.0 / frequency_step, 0.0),
                            Key::ArrowRight => move_selection(&current, &state.selection, frequency_step, 0.0),
                            Key::ArrowUp => move_selection(&current, &state.selection, 1.0, gain_step),
                            Key::ArrowDown => move_selection(&current, &state.selection, 1.0, -gain_step),
                            Key::Home => reset_positions(&current, &state.selection),
                            _ => {
                                let mut next = current.clone();
                                let q = (next[selected].q * 1.1f64.powf(if key == Key::PageUp { share } else { -share })).clamp(0.1, 20.0);
                                (q != next[selected].q).then(|| {
                                    next[selected].q = q;
                                    next
                                })
                            }
                        };
                        if let Some(next) = next {
                            published = Some(next);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if response.lost_focus() && state.dragged.take().is_some() {
        gesture_ended = true;
    }

    // Context menu.
    let menu_point = state.menu_point;
    let menu_band = state.menu_band;
    let mut menu_edit: Option<Vec<EqBand>> = None;
    egui::Popup::context_menu(&response).frame(widgets::menu_frame()).show(|ui| {
        widgets::menu_body(ui, 200.0);
        match menu_band.filter(|&i| i < count) {
            Some(index) => {
                widgets::submenu(ui, "Shape", true, "", |ui| {
                    for (kind, label) in [("peak", "Bell"), ("lowShelf", "Low shelf"), ("highShelf", "High shelf"), ("notch", "Notch")] {
                        let chosen = bands[index].band_type == kind;
                        if widgets::menu_choice(ui, chosen, label, true, "") && !chosen {
                            let mut next = bands.clone();
                            next[index].band_type = kind.into();
                            if kind == "notch" {
                                next[index].gain_db = 0.0;
                            }
                            menu_edit = Some(next);
                            ui.close();
                        }
                    }
                });
                widgets::menu_separator(ui);
                if widgets::menu_item(ui, if bands[index].enabled { "Disable band" } else { "Enable band" }, "", true, "") {
                    let mut next = bands.clone();
                    next[index].enabled = !next[index].enabled;
                    menu_edit = Some(next);
                    ui.close();
                }
                if widgets::menu_item(ui, "Reset position", "Double-click", true, "") {
                    menu_edit = reset_positions(&bands, &[index].into());
                    ui.close();
                }
                widgets::menu_separator(ui);
                let removing = if state.selection.contains(&index) { state.selection.clone() } else { [index].into() };
                if widgets::menu_item(ui, if removing.len() > 1 { "Remove selected bands" } else { "Remove band" }, "Delete", true, "") {
                    menu_edit = Some(state.remove_bands(&bands, &removing, index));
                    ui.close();
                }
            }
            None => {
                let full = count >= MAXIMUM_BANDS;
                if widgets::menu_item(ui, if full { "All 8 bands are in use" } else { "Add bell band here" }, "", !full, "") {
                    let (frequency, gain) = point_to_band(menu_point, plot);
                    menu_edit = state.add_band(&bands, frequency, gain);
                    ui.close();
                }
                widgets::menu_separator(ui);
                if widgets::menu_item(ui, "Remove all bands", "", count > 0, "") {
                    menu_edit = Some(state.remove_bands(&bands, &(0..count).collect(), 0));
                    ui.close();
                }
            }
        }
    });
    if menu_edit.is_some() {
        published = menu_edit;
    }

    // Paint.
    let shown = published.clone().unwrap_or_else(|| bands.clone());
    let painter = ctx.ui.painter().clone();
    let focused = response.has_focus();
    painter.rect(
        screen.shrink(0.5 * s),
        theme::RADIUS_CONTROL * s,
        theme::well(),
        Stroke::new(s, if focused { theme::focus() } else { theme::control_border() }),
        egui::StrokeKind::Middle,
    );
    let font = |size: f32| theme::font(size * s, Weight::Regular);
    let caption = state.feedback.clone().unwrap_or_else(|| {
        if shown.is_empty() {
            "Flat EQ · no bands".into()
        } else if node.bypass {
            "Bypassed · band settings retained".into()
        } else if let Some(selected) = state.selected.filter(|&i| i < shown.len()) {
            if state.selection.len() > 1 {
                format!("{} selected · active {}", state.selection.len(), band_description(&shown, selected))
            } else {
                band_description(&shown, selected)
            }
        } else {
            format!("{} / {MAXIMUM_BANDS} bands · select a point", shown.len())
        }
    });
    widgets::text_elided(&painter, to_screen(Pos2::new(plot.center().x, 6.0)), Align2::CENTER_TOP, &caption, font(theme::font_size::BODY), theme::text(), (plot.width() - 16.0) * s);
    let grid = Stroke::new(0.7 * s, theme::control_border());
    let zero = Stroke::new(1.2 * s, theme::plot_zero());
    // The scales: gain on the left, frequency below, the measured level on
    // the right.
    let tick = font(theme::font_size::MICRO);
    let (gain_scale, level_scale) = (plot.left() - 6.0, plot.right() + 6.0);
    let units = plot.top() - theme::space::S;
    for gain in [-24.0, -18.0, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0, 24.0] {
        let y = band_to_point(1000.0, gain, plot).y;
        painter.line_segment([to_screen(Pos2::new(plot.left(), y)), to_screen(Pos2::new(plot.right(), y))], if gain == 0.0 { zero } else { grid });
        let label = if gain > 0.0 { format!("+{gain}") } else { format!("{gain}") };
        painter.text(to_screen(Pos2::new(gain_scale, y)), Align2::RIGHT_CENTER, label, tick.clone(), theme::muted());
    }
    for frequency in [20.0, 30.0, 50.0, 70.0, 100.0, 200.0, 300.0, 500.0, 700.0, 1000.0, 2000.0, 3000.0, 5000.0, 7000.0, 10000.0, 20000.0] {
        let x = band_to_point(frequency, 0.0, plot).x;
        painter.line_segment([to_screen(Pos2::new(x, plot.top())), to_screen(Pos2::new(x, plot.bottom()))], grid);
    }
    let mut last_right = f32::NEG_INFINITY;
    for (frequency, label) in
        [(20.0, "20 Hz"), (50.0, "50"), (100.0, "100"), (200.0, "200"), (500.0, "500"), (1000.0, "1k"), (2000.0, "2k"), (5000.0, "5k"), (10000.0, "10k"), (20000.0, "20 kHz")]
    {
        let galley = painter.layout_no_wrap(label.into(), tick.clone(), theme::muted());
        let width = galley.size().x / s;
        let x = band_to_point(frequency, 0.0, plot).x - width / 2.0;
        if x < last_right + theme::space::XS {
            continue;
        }
        painter.galley(to_screen(Pos2::new(x, plot.bottom() + theme::space::S)), galley, theme::muted());
        last_right = x + width;
    }
    painter.text(to_screen(Pos2::new(gain_scale, units)), Align2::RIGHT_BOTTOM, "dB", tick.clone(), theme::muted());
    let spectrum_visible = state.spectrum_visible && full;
    if spectrum_visible {
        painter.text(to_screen(Pos2::new(level_scale, units)), Align2::LEFT_BOTTOM, "dBFS", tick.clone(), theme::muted());
        for db in [0.0f32, -18.0, -36.0, -54.0, -72.0, -90.0] {
            painter.text(
                to_screen(Pos2::new(level_scale, plot.top() - db / 90.0 * plot.height())),
                Align2::LEFT_CENTER,
                format!("{db}"),
                tick.clone(),
                theme::muted(),
            );
        }
    }
    let clip = painter.with_clip_rect(Rect::from_min_max(to_screen(plot.min), to_screen(plot.max)).intersect(painter.clip_rect()));
    if spectrum_visible {
        let points: Vec<Pos2> = state
            .spectrum
            .iter()
            .enumerate()
            .map(|(i, db)| to_screen(Pos2::new(plot.left() + plot.width() * i as f32 / 127.0, plot.top() + (-db / 90.0).clamp(0.0, 1.0) * plot.height())))
            .collect();
        let mut mesh = egui::Mesh::default();
        let fill = theme::with_opacity(theme::muted(), 0.14);
        let bottom = to_screen(Pos2::new(0.0, plot.bottom())).y;
        for pair in points.windows(2) {
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(pair[0], fill);
            mesh.colored_vertex(pair[1], fill);
            mesh.colored_vertex(Pos2::new(pair[1].x, bottom), fill);
            mesh.colored_vertex(Pos2::new(pair[0].x, bottom), fill);
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base, base + 2, base + 3);
        }
        clip.add(mesh);
        clip.add(egui::Shape::line(points, Stroke::new(s, theme::with_opacity(theme::muted(), 0.48))));
        ctx.ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    let steps = ((plot.width() * s * ctx.ui.ctx().pixels_per_point()).ceil() as usize).clamp(128, 1536);
    let curve: Vec<Pos2> = (0..=steps)
        .map(|sample| {
            let frequency = MIN_F * (MAX_F / MIN_F).powf(sample as f64 / steps as f64);
            to_screen(band_to_point(frequency, combined_response_db(&shown, node.bypass, frequency), plot))
        })
        .collect();
    if node.bypass {
        clip.extend(egui::Shape::dashed_line(&curve, Stroke::new(2.2 * s, theme::muted()), 4.4 * s, 4.4 * s));
    } else {
        clip.add(egui::Shape::line(curve, Stroke::new(2.2 * s, theme::accent())));
    }
    if let Some(selecting) = state.selecting.as_ref().filter(|b| b.moved) {
        let area = Rect::from_two_pos(to_screen(selecting.origin), to_screen(selecting.pointer));
        clip.rect_filled(area, 0.0, theme::with_opacity(theme::node_selected(), 0.15));
        clip.extend(egui::Shape::dashed_line(
            &[area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom(), area.left_top()],
            Stroke::new(s, theme::node_selected()),
            3.0 * s,
            3.0 * s,
        ));
    }
    let mut order: Vec<usize> = (0..shown.len()).filter(|i| !state.selection.contains(i)).collect();
    order.extend(state.selection.iter().copied().filter(|&i| Some(i) != state.selected && i < shown.len()));
    if let Some(selected) = state.selected.filter(|&i| i < shown.len()) {
        order.push(selected);
    }
    for index in order {
        let selected = state.selection.contains(&index);
        let band = &shown[index];
        let point = to_screen(band_position(&shown, index));
        let outline = if selected || state.hovered == Some(index) {
            theme::node_selected()
        } else if band.enabled {
            theme::accent()
        } else {
            theme::muted()
        };
        let fill = if selected {
            theme::node_selected()
        } else if band.enabled {
            theme::accent()
        } else {
            theme::well()
        };
        let number = if selected || band.enabled { theme::ink() } else { theme::muted() };
        super::widgets::circle(&painter, point, POINT_RADIUS * s, fill, Stroke::new(if selected { 2.0 } else { 1.5 } * s, outline));
        if state.selected == Some(index) {
            super::widgets::circle(&painter, point, (POINT_RADIUS + 3.0) * s, egui::Color32::TRANSPARENT, Stroke::new(s, outline));
        }
        painter.text(point, Align2::CENTER_CENTER, format!("{}", index + 1), font(theme::font_size::BODY), number);
        if !band.enabled {
            painter.line_segment([point + Vec2::new(-6.0, 7.0) * s, point + Vec2::new(6.0, -7.0) * s], Stroke::new(s, theme::muted()));
        }
    }
    if shown.is_empty() {
        // Between two grid lines, on the plot's own color so that the
        // vertical ones do not run through the words.
        let galley = painter.layout_no_wrap("Double-click to add a band".into(), font(theme::font_size::BODY), theme::muted());
        let center = Pos2::new(plot.center().x, band_to_point(1000.0, 3.0, plot).y);
        let area = Rect::from_center_size(to_screen(center), galley.size());
        painter.rect_filled(area.expand2(Vec2::new(theme::space::S, theme::space::XS) * s), theme::RADIUS_CONTROL * s, theme::well());
        painter.galley(area.min, galley, theme::muted());
    }
    // A practice lesson edits sample values: nothing is measured or changed,
    // so its help must not describe a measured spectrum.
    let practice = ctx.env.preview && ctx.status.is_none();
    let tip = plot_help(node, &shown, state.hovered.or(state.selected).filter(|&i| i < shown.len()), state.selected, state.feedback.is_some(), practice);
    // The plot is painted: name it, report the band count and the selected
    // band as its value, and describe its keyboard operation.
    let value = match state.selected.filter(|&i| i < shown.len()) {
        Some(index) => format!("{} of {MAXIMUM_BANDS} bands. Selected: {}", shown.len(), band_description(&shown, index)),
        None => format!("{} of {MAXIMUM_BANDS} bands. No band selected", shown.len()),
    };
    response.widget_info(|| egui::WidgetInfo {
        current_text_value: Some(value.clone()),
        ..egui::WidgetInfo::labeled(egui::accesskit::Role::Group, enabled, "Equalizer plot")
    });
    let response = response.tip_described(
        tip,
        "Ctrl+Left and Ctrl+Right choose a band. Arrow keys move the selected bands in frequency and gain; hold Shift for fine movement. Page Up and Page Down change width. Insert adds a band, Delete removes the selection and Home resets it. Escape cancels a drag. The Frequency, Band gain and Width dials below edit the active band exactly.",
    );
    if response.hovered() && enabled {
        ctx.ui.ctx().set_cursor_icon(if state.dragged.is_some() {
            egui::CursorIcon::Move
        } else if state.hovered.is_some() {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Crosshair
        });
    }
    let selected = state.selected.filter(|&i| i < shown.len());
    if gesture_started {
        ctx.begin_gesture();
    }
    if gesture_cancelled {
        ctx.cancel_gesture();
    }
    if let Some(next) = published {
        let copy = publish_copy(&next);
        ctx.edit(move |n| n.eq_bands = copy.clone());
    }
    if gesture_ended {
        ctx.end_gesture();
    }
    if state_is_editing(&ctx.runtime.eq) {
        ctx.runtime.editing = true;
    }

    // Band controls.
    let third = details_world.width() / 3.0;
    let band = selected.map(|i| shown[i].clone());
    let has_band = band.is_some();
    let frequency_default = band.as_ref().map_or(1000.0, reset_frequency);
    let q_default = band.as_ref().map_or(1.0, |b| graph::default_q_for_type(&b.band_type));
    let index = selected.unwrap_or(0);
    let specs = [
        (
            Spec::new("eq-frequency", "Frequency", 20.0, 20000.0, 1.0, "Hz", frequency_default, Variant::Compact)
                .logarithmic(true)
                .changes(10.0, 100.0)
                .primary(true),
            band.as_ref().map_or(1000.0, |b| b.frequency_hz),
            0usize,
            has_band,
        ),
        (
            Spec::new("eq-gain", "Band gain", -24.0, 24.0, 0.1, "dB", 0.0, Variant::Compact).changes(0.5, 3.0).primary(true),
            band.as_ref().map_or(0.0, |b| b.gain_db),
            1,
            has_band && band.as_ref().is_some_and(supports_gain),
        ),
        (
            Spec::new("eq-q", "Width / Q", 0.1, 20.0, 0.01, "", q_default, Variant::Compact)
                .logarithmic(true)
                .changes(0.1, 1.0)
                .format("0.0###")
                .primary(true),
            band.as_ref().map_or(1.0, |b| b.q),
            2,
            has_band,
        ),
    ];
    for (spec, value, column, control_enabled) in specs {
        let cell = Rect::from_min_size(Pos2::new(details_world.left() + third * column as f32, details_world.top()), Vec2::new(third, DETAILS_HEIGHT));
        let title = ctx.screen(Rect::from_min_size(cell.min, Vec2::new(cell.width(), dial::TILE_TITLE)));
        ctx.ui.painter().text(
            title.center(),
            Align2::CENTER_CENTER,
            &spec.label,
            theme::font(theme::font_size::CAPTION * s, Weight::SemiBold),
            if control_enabled { theme::text() } else { theme::with_opacity(theme::text(), theme::DISABLED_OPACITY) },
        );
        let slot_top = cell.top() + dial::TILE_TITLE + theme::space::XXS;
        let face = Rect::from_center_size(Pos2::new(cell.center().x, slot_top + dial::FACE_PRIMARY / 2.0), Vec2::splat(dial::FACE_PRIMARY));
        let size = Vec2::new(dial::ENTRY_WIDTH.min(cell.width()), dial::ENTRY_HEIGHT);
        let entry = Rect::from_min_size(Pos2::new(cell.center().x - size.x / 2.0, slot_top + dial::FACE_PRIMARY + 1.0), size);
        let face_screen = ctx.screen(face);
        let entry_screen = ctx.screen(entry);
        let enabled = ctx.env.can_edit && control_enabled;
        let state_key = spec.key.clone();
        let dial_id = ctx.id.with(("dial", state_key.as_str()));
        let dial_state = ctx.runtime.dials.entry(state_key).or_default();
        let outcome = dial::show(ctx.ui, dial_id, &spec, value, spec.default, dial_state, face_screen, entry_screen, s, enabled);
        ctx.runtime.editing |= outcome.editing || dial_state.dragging;
        let set = move |node: &mut GraphNode, next: f64| {
            let Some(band) = node.eq_bands.get_mut(index) else { return };
            if band.reset_frequency_hz == 0.0 {
                band.reset_frequency_hz = band.frequency_hz;
            }
            match column {
                0 => band.frequency_hz = next,
                1 => band.gain_db = next,
                _ => band.q = next,
            }
        };
        ctx.apply_outcome(&outcome, std::sync::Arc::new(set));
    }
}

fn state_is_editing(state: &EqState) -> bool {
    state.dragged.is_some() || state.selecting.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::node_view::layout_tests::Stage;

    #[test]
    fn responses() {
        let flat = EqBand::new("peak", true, 1000.0, 0.0, 1.0, 1000.0);
        assert!(response_db(&flat, 1000.0).abs() < 1e-9);
        let boost = EqBand::new("peak", true, 1000.0, 6.0, 1.0, 1000.0);
        assert!((response_db(&boost, 1000.0) - 6.0).abs() < 1e-6);
        let mut off = boost.clone();
        off.enabled = false;
        assert_eq!(response_db(&off, 1000.0), 0.0);
        let selection: BTreeSet<usize> = [0].into();
        let moved = move_selection(std::slice::from_ref(&boost), &selection, 100.0, 30.0).unwrap();
        assert_eq!(moved[0].frequency_hz, 20000.0);
        assert_eq!(moved[0].gain_db, 24.0);
    }

    fn bands(count: usize) -> Vec<EqBand> {
        (0..count).map(|index| EqBand::new("peak", true, 100.0 * (index + 1) as f64, 3.0, 1.0, 100.0 * (index + 1) as f64)).collect()
    }

    #[test]
    fn adding_a_band_selects_it_until_the_plot_is_full() {
        let mut state = EqState::default();
        let one = state.add_band(&[], 5.0, 40.0).expect("room for a band");
        assert_eq!((one[0].frequency_hz, one[0].gain_db, one[0].reset_frequency_hz), (20.0, 24.0, 20.0), "kept inside the plot");
        assert_eq!((state.selected, state.band_count), (Some(0), 1));
        let all = state.add_band(&bands(MAXIMUM_BANDS - 1), 1000.0, 0.0).expect("room for the last");
        assert_eq!((all.len(), state.selected), (MAXIMUM_BANDS, Some(MAXIMUM_BANDS - 1)));
        assert!(state.feedback.is_none());
        assert!(state.add_band(&all, 1000.0, 0.0).is_none());
        assert_eq!(state.feedback.as_deref(), Some("All 8 bands are in use. Remove a band to add another."));
    }

    #[test]
    fn removing_bands_selects_a_neighbor() {
        let mut state = EqState::default();
        let left = state.remove_bands(&bands(4), &[1, 2].into(), 1);
        assert_eq!(left.iter().map(|band| band.frequency_hz).collect::<Vec<_>>(), [100.0, 400.0]);
        assert_eq!((state.selected, state.band_count), (Some(1), 2));
        assert!(state.remove_bands(&left, &[0, 1].into(), 0).is_empty(), "Remove all bands");
        assert_eq!((state.selected, state.selection.len(), state.band_count), (None, 0, 0));
    }

    #[test]
    fn resetting_restores_the_starting_frequency_and_flat_gain() {
        let mut moved = bands(2);
        moved[0].frequency_hz = 5000.0;
        moved[1].reset_frequency_hz = 0.0;
        let reset = reset_positions(&moved, &[0, 1, 9].into()).expect("both change");
        assert_eq!((reset[0].frequency_hz, reset[0].gain_db), (100.0, 0.0));
        assert_eq!((reset[1].frequency_hz, reset[1].gain_db), (200.0, 0.0), "an older band stays at its frequency");
        assert!(reset_positions(&reset, &[0, 1].into()).is_none(), "nothing left to reset");
    }

    #[test]
    fn the_graph_is_centered_in_the_plot() {
        for width in [380.0, 558.0] {
            let bounds = plot_bounds(Vec2::new(width, 300.0));
            assert_eq!(bounds.left(), width - bounds.right());
        }
    }

    #[test]
    fn band_text_reads_in_kilohertz_and_us_spelling() {
        let mut list = bands(1);
        list[0].frequency_hz = 1250.0;
        assert_eq!(band_description(&list, 0), "Band 1 · 1.25 kHz · +3.0 dB · Q 1.0");
        for kind in ["peak", "lowShelf", "highShelf", "notch", "highPass", "lowPass"] {
            list[0].band_type = kind.into();
            assert!(!band_effect(&list[0]).contains("centre"), "{kind}");
        }
    }

    /// The plot's scales stay inside it on every side and off the graph.
    #[test]
    fn the_scales_fit_the_margins() {
        let stage = Stage::new(graph::new_node("eq", 0.0, 0.0));
        let plot = stage.rect_of("Equalizer plot");
        let bounds = plot_bounds(plot.size()).translate(plot.min.to_vec2());
        for (label, left_of_graph) in [("+24", true), ("-24", true), ("dB", true), ("20 Hz", false), ("20 kHz", false)] {
            let rect = stage.harness.text_rect(label).unwrap_or_else(|| panic!("{label} is shown"));
            assert!(plot.contains_rect(rect), "{label}: {rect:?} in {plot:?}");
            assert!(!left_of_graph || rect.right() < bounds.left(), "{label}: {rect:?} beside {bounds:?}");
            assert!(left_of_graph || rect.top() > bounds.bottom(), "{label}: {rect:?} below {bounds:?}");
        }
        let hint = stage.harness.text_rect("Double-click to add a band").expect("an empty plot says how to start");
        let (above, below) = (band_to_point(1000.0, 6.0, bounds), band_to_point(1000.0, 0.0, bounds));
        assert!(hint.top() > above.y && hint.bottom() < below.y, "between two grid lines: {hint:?}");
    }

    /// Both presses of a double-click begin a drag of the point, and each
    /// drag has to end: one left open joins every later edit to its step.
    #[test]
    fn double_clicking_a_point_resets_it_and_ends_its_gesture() {
        let mut node = graph::new_node("eq", 0.0, 0.0);
        node.eq_bands = vec![EqBand::new("peak", true, 2000.0, 6.0, 1.0, 1000.0)];
        let mut stage = Stage::new(node);
        let plot = stage.rect_of("Equalizer plot");
        let point = plot.min + band_to_point(2000.0, 6.0, plot_bounds(plot.size())).to_vec2();
        for _ in 0..2 {
            stage.press(point);
            stage.release(point);
        }
        let band = &stage.node.eq_bands[0];
        assert_eq!((band.frequency_hz, band.gain_db), (1000.0, 0.0));
        assert_eq!(stage.gestures(), (2, 2));
    }

    /// Escape during a drag of a point puts every band back and leaves
    /// nothing to undo; Shift makes the same drag a fifth as long.
    #[test]
    fn a_point_drag_can_be_cancelled_and_made_fine() {
        let node = || {
            let mut node = graph::new_node("eq", 0.0, 0.0);
            node.eq_bands = vec![EqBand::new("peak", true, 1000.0, 0.0, 1.0, 1000.0)];
            node
        };
        let start = |stage: &Stage| {
            let plot = stage.rect_of("Equalizer plot");
            plot.min + band_to_point(1000.0, 0.0, plot_bounds(plot.size())).to_vec2()
        };
        let mut stage = Stage::new(node());
        let (before, from) = (stage.node.clone(), start(&stage));
        stage.press(from);
        for distance in [15.0, 30.0, 45.0] {
            stage.move_to(from - Vec2::new(0.0, distance));
        }
        let whole = stage.node.eq_bands[0].gain_db;
        assert!((whole - 45.0 / 228.0 * 48.0).abs() < 0.1, "the drag is live: {whole}");
        stage.key(Key::Escape);
        assert_eq!(stage.node, before);
        stage.move_to(from - Vec2::new(0.0, 60.0));
        stage.release(from);
        assert_eq!(stage.node, before, "further movement is ignored");
        assert_eq!(stage.gestures(), (1, 1));

        let mut stage = Stage::new(node());
        stage.press(from);
        stage.harness.set_modifiers(egui::Modifiers::SHIFT);
        for distance in [15.0, 30.0, 45.0] {
            stage.move_to(from - Vec2::new(0.0, distance));
        }
        let fine = stage.node.eq_bands[0].gain_db;
        assert!((fine - whole * 0.2).abs() < 0.01, "{fine} of {whole}");
        stage.release(from - Vec2::new(0.0, 45.0));
        assert_eq!(stage.gestures(), (1, 1));
    }
}
