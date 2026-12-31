//! One node on the canvas (`GraphNodeView`): ports, world-space layout,
//! status and availability presentation, meters, controls and sockets.
//!
//! `layout` measures a node in one place; sockets, cables, the selection and
//! the minimap all follow from it. Top to bottom: a 32-unit header, output
//! port rows, a content area (meter column and control stack), input port
//! rows, the last of which shares its line with Bypass.

use crate::ui::widgets::Tip as _;
use std::collections::HashMap;

use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use vinemix_model::config::{AudioGraph, GraphNode};
use vinemix_model::status::{ApplicationInfo, Endpoint, NodeStatus};

use super::controls::{self, Cell, ChoiceKey, Dial, Item};
use super::dial::{self, DialState, Variant};
use super::meter::{self, Meter};
use super::theme::{self, Weight};
use super::widgets::{self, ButtonStyle, Choice};
use crate::availability::{self, Availability, NoticeKind};
use crate::graph::{self, canvas::DetailLevel};

pub const HEADER: f32 = 32.0;
pub const ROW: f32 = 28.0;
/// Text and controls start this far inside the node: its outline and 12.
const INSET: f32 = 1.0 + theme::space::M;
/// Buttons and pickers in a node's body.
const BUTTON: f32 = 30.0;
/// Bypass, as high as the input row it shares.
const BYPASS_WIDTH: f32 = 88.0;
/// A dial with its name on the left and its value on the right.
const ROW_DIAL: f32 = 91.0;
const EQ_PLOT: f32 = 300.0;
const VOICE_PAD: f32 = 388.0;

/// A socket on a node edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    /// `audio`, `sidechain` or `control`.
    pub kind: &'static str,
    pub port: &'static str,
    pub label: String,
    pub output: bool,
    /// Centre, relative to the node origin (world units).
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub outputs: Vec<Port>,
    pub inputs: Vec<Port>,
    pub outputs_height: f32,
    pub content_top: f32,
    pub content_height: f32,
    pub inputs_top: f32,
    pub items: Vec<(Item, Rect)>,
    pub body: Rect,
    pub meter: Option<Rect>,
    pub bypass: Option<Rect>,
}

pub fn ports(node: &GraphNode, graph: &AudioGraph) -> (Vec<Port>, Vec<Port>) {
    let kind = node.kind.as_str();
    let mut outputs = Vec::new();
    let output = |port: &'static str, kind_: &'static str, label: String| Port { kind: kind_, port, label, output: true, y: 0.0 };
    match kind {
        "stereoSplit" => {
            outputs.push(output("left", "audio", "Left · mono".into()));
            outputs.push(output("right", "audio", "Right · mono".into()));
        }
        "reverb" | "echo" => {
            outputs.push(output("audio", "audio", "Audio".into()));
            outputs.push(output("wet", "audio", graph::port_label("wet", Some(kind)).into()));
        }
        _ if graph::has_audio_output(kind) || kind == "control" => {
            let label = if kind == "control" {
                "Control"
            } else if matches!(kind, "stereoCombine" | "crossfade") {
                "Stereo"
            } else {
                "Audio"
            };
            outputs.push(output("audio", if kind == "control" { "control" } else { "audio" }, label.into()));
        }
        _ => {}
    }
    let mut inputs = Vec::new();
    let input = |port: &'static str, kind_: &'static str, label: &str| Port { kind: kind_, port, label: label.into(), output: false, y: 0.0 };
    match kind {
        "stereoCombine" => {
            inputs.push(input("left", "audio", "Left"));
            inputs.push(input("right", "audio", "Right"));
        }
        "crossfade" => {
            inputs.push(input("a", "audio", "A · stereo"));
            inputs.push(input("b", "audio", "B · stereo"));
        }
        _ if graph::has_audio_input(kind) => inputs.push(input("audio", "audio", if kind == "stereoSplit" { "Stereo" } else { "Audio" })),
        _ => {}
    }
    if graph::has_sidechain_input(kind) {
        inputs.push(input("audio", "sidechain", "Trigger"));
    }
    if graph::linked::show_input(graph, node) {
        inputs.push(input("audio", "control", "Level control"));
    }
    (outputs, inputs)
}

/// Where a fact's value starts: past the longest label ("Algorithm").
const FACT_VALUE_X: f32 = 72.0;

fn line(size: f32) -> f32 {
    size * 1.3
}

fn group_row_height(cells: &[Cell]) -> f32 {
    if cells.iter().any(Cell::primary) { dial::FACE_PRIMARY } else { dial::FACE_SECONDARY }
}

/// From the top of one row of grouped dials to the next.
fn group_row_pitch(row_height: f32) -> f32 {
    dial::tile_height_for(row_height) + theme::space::XS
}

/// The height of one item, the space around it included.
fn item_height(ctx: &egui::Context, item: &Item, width: f32) -> f32 {
    use theme::space::{S, XL, XS};
    match item {
        Item::Status => 32.0,
        Item::VirtualDevice | Item::Device | Item::App | Item::Mute => BUTTON,
        // A step above, from the picker these belong to.
        Item::Mono | Item::Direct => S + BUTTON,
        Item::Choice(_) => BUTTON + XS,
        Item::Fact(..) => line(theme::font_size::CAPTION) + XS,
        Item::Note(text) | Item::Help(text) => widgets::wrapped_height(ctx, text, theme::font(theme::font_size::CAPTION, Weight::Regular), width) + 2.0 * XS,
        // The line, with one step on either side.
        Item::Divider => S + 1.0 + S,
        Item::Dial(_, margin) => ROW_DIAL + margin,
        Item::Tone(dials) => XS + (ROW_DIAL + XS) * dials.len() as f32,
        Item::Multiplier(_) => dial::tile_height_for(dial::FACE_PRIMARY) + S,
        Item::LegacyMultiplier => line(theme::font_size::HEADING) + XL + theme::CONTROL_SMALL,
        Item::Group { columns, cells } => {
            let rows = cells.len().div_ceil((*columns).max(1));
            XS + rows as f32 * group_row_pitch(group_row_height(cells))
        }
        Item::Alternatives(alternatives, _) => alternatives
            .iter()
            .map(|items| items.iter().map(|i| item_height(ctx, i, width)).sum::<f32>())
            .fold(0.0, f32::max),
        Item::Eq => EQ_PLOT + S + super::eq::DETAILS_HEIGHT,
        Item::VoicePad => VOICE_PAD + S,
    }
}

pub fn layout(ctx: &egui::Context, node: &GraphNode, graph: &AudioGraph) -> Layout {
    use theme::space::{M, S, XS};
    let kind = node.kind.as_str();
    let width = controls::node_width(kind);
    let (mut outputs, mut inputs) = ports(node, graph);
    let outputs_height = ROW * outputs.len() as f32;
    for (index, port) in outputs.iter_mut().enumerate() {
        port.y = 1.0 + HEADER + ROW * (index as f32 + 0.5);
    }
    let meter_column = if kind == "control" { 0.0 } else { 36.0 };
    let body_left = INSET + meter_column;
    let body_width = width - 2.0 * INSET - meter_column;
    let content_top = 1.0 + HEADER + outputs_height;
    let mut y = content_top + S;
    let mut items = Vec::new();
    for item in controls::items(node) {
        let height = item_height(ctx, &item, body_width);
        items.push((item, Rect::from_min_size(Pos2::new(body_left, y), Vec2::new(body_width, height))));
        y += height;
    }
    let body_height = y - (content_top + S);
    let output_device = matches!(kind, "output" | "virtualOutput");
    let meter_min = if kind == "control" {
        0.0
    } else if output_device {
        118.0
    } else {
        90.0
    };
    let content_height = body_height.max(meter_min) + 2.0 * S;
    let meter = (kind != "control").then(|| {
        // An output has no port row above for its warning sign; it goes here.
        let top = content_top + S + if output_device { ROW } else { 0.0 };
        Rect::from_min_max(Pos2::new(INSET, top), Pos2::new(INSET + 28.0, content_top + content_height - S))
    });
    let inputs_top = content_top + content_height;
    for (index, port) in inputs.iter_mut().enumerate() {
        port.y = inputs_top + ROW * (index as f32 + 0.5);
    }
    // Bypass sits at the right of the last input row, which is empty there.
    let rows_end = inputs_top + ROW * inputs.len().max(usize::from(controls::has_bypass(kind))) as f32;
    let bypass = controls::has_bypass(kind).then(|| Rect::from_min_max(Pos2::new(width - INSET - BYPASS_WIDTH, rows_end - ROW), Pos2::new(width - INSET, rows_end)));
    let height = rows_end + if bypass.is_some() { M } else { XS } + 1.0;
    Layout {
        width,
        height,
        outputs,
        inputs,
        outputs_height,
        content_top,
        content_height,
        inputs_top,
        items,
        body: Rect::from_min_size(Pos2::new(body_left, content_top + S), Vec2::new(body_width, body_height)),
        meter,
        bypass,
    }
}

/// Live dynamics feedback (`ApplyDynamicsFeedbackAt`).
#[derive(Clone, Debug, Default)]
pub struct Dynamics {
    frame: u64,
    last_time: f64,
    reduction: f32,
    detector: f32,
    valid: bool,
    pub visible_reduction: f64,
}

/// Meter peak observation across reconfiguration (`ObservePeakSample`).
#[derive(Clone, Debug, Default)]
pub struct PeakObservation {
    sequence: u64,
    frame_known: bool,
    last_audio_frame: u64,
    source: Option<(String, String, i32, bool, u32, String)>,
    endpoint: String,
    skip: bool,
    await_advance: bool,
    boundary: u64,
}

/// Per-node interaction and animation state kept between frames.
#[derive(Debug, Default)]
pub struct Runtime {
    pub meter: Meter,
    pub dials: HashMap<String, DialState>,
    pub detail: Option<DetailLevel>,
    pub rename: Option<String>,
    pub rename_focus: bool,
    pub dynamics: Dynamics,
    pub peaks: PeakObservation,
    pub eq: super::eq::EqState,
    pub voice: super::voice::VoiceState,
    pub editing: bool,
    /// This node's device or application picker contents.
    pub picker: PickerCache,
    /// The node as it was when the drag in progress began, for Escape.
    before_gesture: Option<Box<GraphNode>>,
}

/// A picker's choice list, kept until something it was built from changes.
///
/// Building a list filters, sorts and labels the whole inventory. A picker is
/// drawn every frame, open or closed, so doing that per frame cost more than
/// anything else in a node (RUST-REV-013). The list depends only on the
/// inventory (identified by its generation, which advances whenever the
/// device or application lists or the visibility settings change), the
/// node's saved binding and the visibility settings — so it is rebuilt
/// exactly when one of those differs.
#[derive(Clone, Debug, Default)]
pub struct PickerCache {
    generation: u64,
    device: Option<(vinemix_model::config::DeviceBinding, availability::Visibility)>,
    app: Option<vinemix_model::config::ProcessBinding>,
    devices: Vec<availability::EndpointChoice>,
    applications: Vec<ApplicationInfo>,
    entries: Vec<Choice>,
    selected: Option<usize>,
    /// How many times a list was built (tests).
    pub builds: u32,
}

impl PickerCache {
    fn devices(&mut self, env: &Env<'_>, direction: &str, binding: &vinemix_model::config::DeviceBinding) {
        let current = self.generation == env.inventory_generation && self.device.as_ref().is_some_and(|(b, v)| b == binding && *v == env.visibility);
        if current {
            return;
        }
        self.devices = availability::build(env.endpoints, direction, binding, env.visibility);
        self.selected = availability::selected(&self.devices, binding);
        self.entries = self.devices.iter().map(|c| Choice { key: c.key(), label: c.label(), enabled: c.selectable, help: c.help.clone() }).collect();
        self.generation = env.inventory_generation;
        self.device = Some((binding.clone(), env.visibility));
        self.app = None;
        self.builds += 1;
    }

    fn applications(&mut self, env: &Env<'_>, binding: &vinemix_model::config::ProcessBinding) {
        if self.generation == env.inventory_generation && self.app.as_ref() == Some(binding) {
            return;
        }
        // The people's names of apps are only shown. `applications` keeps the
        // engine's, because that is what choosing one saves.
        let shown = |path: &str, name: &str| crate::app_names::display_name(path, name);
        let mut applications: Vec<ApplicationInfo> = env.applications.to_vec();
        applications.sort_by_cached_key(|a| (shown(&a.executable_path, &a.name).to_lowercase(), a.process_id));
        let mut labels: Vec<String> =
            applications.iter().map(|a| graph::application_label(&ApplicationInfo { name: shown(&a.executable_path, &a.name), ..a.clone() })).collect();
        let same_path = |a: &ApplicationInfo| !binding.executable_path.is_empty() && crate::text::eq_ignore_case(&a.executable_path, &binding.executable_path);
        let mut selected = applications.iter().position(|a| {
            binding.process_id != 0
                && a.process_id == binding.process_id
                && (binding.executable_path.is_empty() || crate::text::eq_ignore_case(&a.executable_path, &binding.executable_path))
        });
        if selected.is_none() {
            let same: Vec<usize> = applications.iter().enumerate().filter(|(_, a)| same_path(a)).map(|(i, _)| i).collect();
            if same.len() == 1 {
                selected = Some(same[0]);
            }
        }
        if selected.is_none() && (binding.process_id != 0 || !binding.executable_path.is_empty()) {
            let saved = ApplicationInfo {
                process_id: binding.process_id,
                executable_path: binding.executable_path.clone(),
                name: binding.name.clone(),
                has_audio_session: false,
            };
            let name = format!("{} · saved selection", shown(&saved.executable_path, &saved.name));
            labels.push(graph::application_label(&ApplicationInfo { name, ..saved.clone() }));
            applications.push(saved);
            selected = Some(applications.len() - 1);
        }
        let none = ApplicationInfo::default();
        labels.insert(0, graph::application_label(&none));
        applications.insert(0, none);
        self.selected = Some(selected.map_or(0, |i| i + 1));
        self.entries = applications
            .iter()
            .zip(labels)
            .map(|(a, label)| Choice {
                key: format!("{}\u{1f}{}", a.process_id, a.executable_path),
                label,
                enabled: true,
                help: a.executable_path.clone(),
            })
            .collect();
        self.applications = applications;
        self.generation = env.inventory_generation;
        self.app = Some(binding.clone());
        self.device = None;
        self.builds += 1;
    }
}

impl Runtime {
    pub fn detail(&self) -> DetailLevel {
        self.detail.unwrap_or(DetailLevel::Full)
    }
}

/// Everything a node needs from its surroundings.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    pub graph: &'a AudioGraph,
    pub endpoints: &'a [Endpoint],
    pub applications: &'a [ApplicationInfo],
    /// Advances whenever `endpoints`, `applications` or the visibility
    /// settings change (`MixerState::inventory_generation`).
    pub inventory_generation: u64,
    pub visibility: availability::Visibility,
    pub can_edit: bool,
    pub preview: bool,
    pub layout_locked: bool,
    pub reduced_animation: bool,
    pub now: f64,
    pub meter_sequence: u64,
    pub audio_frames: u64,
    pub acknowledged: Option<&'a GraphNode>,
}

impl std::fmt::Debug for Env<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Env").field("can_edit", &self.can_edit).finish_non_exhaustive()
    }
}

/// Requests a node makes of the workspace.
pub enum Action {
    Edit(String, Box<dyn Fn(&mut GraphNode) + Send>),
    /// An edit that reaches beyond one node (a setting that belongs to a
    /// device several nodes share). It reads the graph when it is applied.
    EditGraph(Box<dyn Fn(&mut AudioGraph) + Send>),
    BeginGesture,
    EndGesture,
    Message(String, bool),
    /// Pointer pressed on a drag surface (header or panel).
    Press { modifiers: egui::Modifiers, pointer: Pos2 },
    Rename(String),
    ContextMenu,
    Reveal,
}

impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Edit(id, _) => write!(f, "Edit({id})"),
            Self::EditGraph(_) => f.write_str("EditGraph"),
            Self::BeginGesture => f.write_str("BeginGesture"),
            Self::EndGesture => f.write_str("EndGesture"),
            Self::Message(m, e) => write!(f, "Message({m}, {e})"),
            Self::Press { .. } => f.write_str("Press"),
            Self::Rename(name) => write!(f, "Rename({name})"),
            Self::ContextMenu => f.write_str("ContextMenu"),
            Self::Reveal => f.write_str("Reveal"),
        }
    }
}

/// Hover text for the Direct button on a Listening output.
pub const DIRECT_HELP: &str =
    "Direct output\nOn · Hidden from screen shares and recorders; other apps cannot use this device\nOff · Shared with other apps";

fn edit(actions: &mut Vec<Action>, id: &str, change: impl Fn(&mut GraphNode) + Send + 'static) {
    actions.push(Action::Edit(id.to_owned(), Box::new(change)));
}

/// A linked control currently silences this node's level.
pub fn linked_level_silenced(graph: &AudioGraph, node: &GraphNode) -> bool {
    let active = !node.bypass || controls::is_device(&node.kind) || matches!(node.kind.as_str(), "stereoSplit" | "stereoCombine");
    graph.edges.iter().any(|edge| {
        edge.kind == "control"
            && edge.to == node.id
            && !edge.muted
            && graph.nodes.iter().any(|c| c.id == edge.from && (c.muted || (active && !c.bypass && c.control_multiplier == 0.0)))
    })
}

#[derive(Clone, Debug, Default)]
pub struct StatusView {
    pub text: String,
    pub color: Color32,
    pub visible: bool,
    pub help: String,
    pub detector: Option<String>,
    pub reduction: Option<f64>,
}

fn availability_of(node: &GraphNode, status: Option<&NodeStatus>, env: &Env<'_>) -> Availability {
    if matches!(node.kind.as_str(), "output" | "virtualOutput") {
        availability::output(node, status, env.endpoints, env.can_edit)
    } else {
        availability::input(node, status, env.endpoints, env.applications, env.can_edit)
    }
}

/// The status line (`Apply` and `ApplyDynamicsFeedbackAt`).
#[allow(clippy::too_many_lines)]
pub fn status_view(node: &GraphNode, status: Option<&NodeStatus>, env: &Env<'_>, runtime: &mut Runtime) -> StatusView {
    let kind = node.kind.as_str();
    let device = controls::is_device(kind);
    let legacy_muted = !device && node.muted;
    let state = status.map(|s| s.path.state.as_str());
    let running = state == Some("Running");
    let clipped = status.is_some_and(|s| s.clipped);
    let path_label = if kind == "appInput" && state == Some("Waiting") {
        "Waiting for app".to_owned()
    } else if let Some(state) = state {
        graph::reasons::path_display(state).to_owned()
    } else if env.preview {
        "Preview · no audio".into()
    } else {
        "Connecting".into()
    };
    let mut view = StatusView { color: theme::muted(), ..Default::default() };
    view.text = if !env.can_edit {
        "Audio engine unavailable".into()
    } else if device && !running {
        format!("{path_label}{}", if node.muted { " · muted" } else { "" })
    } else if legacy_muted {
        // Only an older version could mute these. Where there is a Bypass
        // button, it reads "Muted" until it is clicked.
        (if controls::has_bypass(kind) { "Muted · click Muted to unmute" } else { "Muted · right-click to reset" }).into()
    } else if node.muted {
        "Muted".into()
    } else if clipped {
        "Clipping · lower the level".into()
    } else if node.bypass {
        "Bypassed · audio passes through".into()
    } else if running {
        if device { "Connected".into() } else { "Processing".into() }
    } else if kind == "control" {
        "Linked volume".into()
    } else if kind == "mix" {
        "Adds all incoming audio".into()
    } else {
        "Ready".into()
    };
    if clipped && !node.muted {
        view.color = theme::alert_text();
    }
    view.help = status.map(|s| s.path.message.clone()).unwrap_or_default();
    if clipped && matches!(kind, "output" | "virtualOutput") {
        view.help = "Output clipping\nOutputs sharing a device add together and exceeded its level.\nLower the contributing levels.".into();
    }
    let virtual_device = graph::bindings::is_virtual(kind);
    view.visible = virtual_device || !env.can_edit || legacy_muted || (device && !running) || (clipped && !node.muted);
    if kind == "control" && env.can_edit && !legacy_muted {
        let legacy = graph::linked::has_legacy_value(node);
        view.text = if legacy {
            "Existing level retained".into()
        } else if node.bypass {
            "Multiplier bypassed".into()
        } else if node.control_multiplier == 0.0 {
            "Linked levels silenced".into()
        } else {
            "Linked levels".into()
        };
        view.visible = legacy || node.bypass || node.control_multiplier == 0.0;
        view.help.clear();
    }
    if virtual_device {
        if env.can_edit && !node.device.assigned() {
            let matches: Vec<&Endpoint> = env.endpoints.iter().filter(|e| graph::bindings::matches(kind, e)).collect();
            view.text = if matches.is_empty() {
                if kind == "virtualInput" { "Waiting for VB-CABLE".into() } else { "Waiting for VAC Lite".into() }
            } else if matches.iter().all(|e| e.state != "Active") {
                "Waiting for device".into()
            } else {
                "Choose device · right-click".into()
            };
        } else if env.can_edit && running && node.muted {
            view.text = "Connected · muted".into();
        }
    }
    let has_level = graph::catalog::has_level_control(kind) || kind == "control";
    if kind != "control" && !has_level && node.gain_db != 0.0 && !legacy_muted && env.can_edit && !clipped {
        view.text = format!("Saved level {} dB · right-click", crate::text::trim_number(node.gain_db, 1));
        view.help = "Saved effect level\nRetained level adjustment from an older version".into();
        view.visible = true;
    }
    if controls::is_dynamics(kind) {
        let presentation = env.can_edit && !legacy_muted && node.gain_db == 0.0 && !clipped;
        dynamics_feedback(node, status, env, runtime, presentation, &mut view);
    }
    let notice = availability_of(node, status, env);
    if notice.kind != NoticeKind::None && (notice.kind != NoticeKind::Muted || !matches!(kind, "output" | "virtualOutput")) {
        view.visible = false;
    }
    view
}

fn dynamics_feedback(node: &GraphNode, status: Option<&NodeStatus>, env: &Env<'_>, runtime: &mut Runtime, presentation: bool, view: &mut StatusView) {
    let d = &mut runtime.dynamics;
    if let Some(s) = status {
        if s.dynamics_frame > 0 && s.dynamics_frame != d.frame {
            d.frame = s.dynamics_frame;
            d.last_time = env.now;
            d.reduction = s.gain_reduction_db;
            d.detector = s.detector_db;
            d.valid = d.reduction.is_finite() && d.detector.is_finite();
        }
    }
    let fresh = status.is_some_and(|s| s.dynamics_frame > 0) && env.now >= d.last_time && env.now - d.last_time <= 0.25;
    let valid = fresh && status.is_some_and(|s| s.path.state == "Running") && d.valid;
    let linked_mute = linked_level_silenced(env.graph, node);
    d.visible_reduction = if presentation && valid && !node.bypass && !node.muted && !linked_mute {
        f64::from(d.reduction).clamp(0.0, 96.0)
    } else {
        0.0
    };
    view.reduction = presentation.then_some((d.visible_reduction / 24.0).min(1.0));
    if !presentation {
        view.detector = Some("— dBFS".into());
        return;
    }
    let kind = node.kind.as_str();
    let band = match kind {
        "deEsser" => "High-band",
        "plosive" => "Low-band",
        _ => "Signal",
    };
    let limiting = kind == "limiter" || (kind == "compressor" && node.compressor.mode == "limit");
    let threshold = match kind {
        "ducking" => node.ducking.threshold_db,
        "deEsser" => node.de_esser.threshold_db,
        "plosive" => node.plosive.threshold_db,
        "expander" | "gate" => node.expander.threshold_db,
        _ if limiting => node.compressor.ceiling_db,
        _ => node.compressor.threshold_db,
    };
    let reduction = d.visible_reduction;
    view.text = if node.muted || linked_mute {
        "Muted".into()
    } else if node.bypass {
        "Bypassed".into()
    } else if !valid {
        "Waiting for audio".into()
    } else if reduction >= 0.05 {
        format!("Reduction {reduction:.1} dB")
    } else if matches!(kind, "expander" | "gate") {
        "Open · Reduction 0.0 dB".into()
    } else if f64::from(d.detector) <= threshold {
        "Below threshold".into()
    } else {
        "Reduction 0.0 dB".into()
    };
    if kind == "ducking" && !node.bypass && !node.muted && !linked_mute {
        view.text = if !env.graph.edges.iter().any(|e| e.kind == "sidechain" && e.to == node.id && !e.muted) {
            "Connect a trigger".into()
        } else if !valid {
            "Waiting for trigger audio".into()
        } else if reduction >= 0.05 {
            "Ducking".into()
        } else if node.ducking.mode == "dynamic" && node.ducking.ratio == 1.0 {
            "No attenuation · ratio 1:1".into()
        } else if node.ducking.mode != "dynamic" && node.ducking.amount_db == 0.0 {
            "No attenuation · amount 0 dB".into()
        } else {
            "Below threshold".into()
        };
    }
    let detector = if valid { format!("{:.1}", d.detector) } else { "—".into() };
    let detector_line = format!("{} · {detector} dBFS", if kind == "ducking" { "Trigger" } else { "Detector" });
    view.detector = Some(format!("{detector} dBFS"));
    view.help = format!(
        "{band} reduction\n{detector_line} · {} {threshold:.1} dBFS\nThe bar spans 0–24 dB of {}.",
        if limiting { "Ceiling" } else { "Threshold" },
        if matches!(kind, "compressor" | "limiter" | "ducking" | "expander" | "gate") { "gain reduction" } else { "shelf reduction" }
    );
    view.visible = true;
    view.color = theme::muted();
}

/// Decides whether this sample's peak may be retained (`ObservePeakSample`).
pub fn observe_peak(node: &GraphNode, status: Option<&NodeStatus>, env: &Env<'_>, runtime: &mut Runtime) -> bool {
    let p = &mut runtime.peaks;
    let fresh = p.sequence != env.meter_sequence;
    p.sequence = env.meter_sequence;
    let frames = env.audio_frames;
    let restarted = fresh && p.frame_known && frames < p.last_audio_frame;
    if fresh {
        p.frame_known = true;
        p.last_audio_frame = frames;
    }
    let source = |n: &GraphNode| (n.device.id.clone(), n.device.stable_id.clone(), n.device.channel, n.mono, n.app.process_id, n.app.executable_path.clone());
    let current = source(node);
    let endpoint = status.map(|s| s.path.endpoint_id.clone()).unwrap_or_default();
    let changed = p.source.as_ref().is_some_and(|s| *s != current)
        || (!endpoint.is_empty() && !p.endpoint.is_empty() && endpoint != p.endpoint);
    p.source = Some(current.clone());
    if !endpoint.is_empty() {
        p.endpoint = endpoint;
    }
    if changed || restarted {
        runtime.meter.clear_peak_readings();
        p.skip = true;
        p.await_advance = false;
    }
    if env.acknowledged.is_none_or(|a| source(a) != current) {
        runtime.meter.clear_peak_readings();
        p.skip = true;
        p.await_advance = false;
        return false;
    }
    if !fresh || status.is_none() {
        return false;
    }
    if p.skip {
        p.skip = false;
        p.await_advance = true;
        p.boundary = frames;
        return false;
    }
    if p.await_advance {
        if frames > p.boundary {
            p.await_advance = false;
        }
        return false;
    }
    true
}

/// Camera: world → screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub origin: Pos2,
    pub pan: Vec2,
    pub zoom: f32,
}

impl Camera {
    pub fn to_screen(&self, world: Pos2) -> Pos2 {
        self.origin + self.pan + world.to_vec2() * self.zoom
    }
    pub fn to_world(&self, screen: Pos2) -> Pos2 {
        ((screen - self.origin - self.pan) / self.zoom).to_pos2()
    }
    pub fn rect(&self, world: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(world.min), self.to_screen(world.max))
    }
}

/// Draws and interacts with one node. `origin` is the node's world position.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn show(
    ui: &mut Ui,
    cam: Camera,
    node: &GraphNode,
    origin: Pos2,
    lay: &Layout,
    status: Option<&NodeStatus>,
    env: &Env<'_>,
    runtime: &mut Runtime,
    selected: bool,
    actions: &mut Vec<Action>,
) -> egui::Response {
    let s = cam.zoom;
    let id = Id::unique(("node", node.id.as_str()));
    let to_screen = |r: Rect| cam.rect(r.translate(origin.to_vec2()));
    let node_rect = to_screen(Rect::from_min_size(Pos2::ZERO, Vec2::new(lay.width, lay.height)));
    let editing = runtime.editing || runtime.rename.is_some();
    let detail = graph::canvas::detail_at(f64::from(s), runtime.detail(), false);
    let detail = if detail > runtime.detail() && editing { runtime.detail() } else { detail };
    runtime.detail = Some(detail);
    let full = detail == DetailLevel::Full;
    let view = status_view(node, status, env, runtime);
    let notice = if crate::ui::controls::is_device(&node.kind) { Some(availability_of(node, status, env)) } else { None };
    let problem = notice.as_ref().is_some_and(|n| n.kind == NoticeKind::Problem);

    // The drag surface underneath every control: clicks select, drags move.
    let surface = ui.interact(node_rect, id.with("surface"), Sense::click_and_drag());
    let painter = ui.painter().clone();
    if problem {
        // Faint concentric strokes outside the border (`AvailabilityWarningGlow`).
        let mut offset = 10.0 - 0.25;
        while offset > 0.0 {
            let opacity = 0.35 * (1.0f32 - offset / 10.0).powi(2);
            painter.rect_stroke(
                node_rect.expand(offset),
                theme::RADIUS_SURFACE * s + offset,
                Stroke::new(0.5, theme::with_opacity(theme::mute(), opacity)),
                egui::StrokeKind::Middle,
            );
            offset -= 0.5;
        }
    }
    if theme::node_shade() != egui::Color32::TRANSPARENT {
        painter.add(theme::node_shadow(s).as_shape(node_rect, theme::RADIUS_SURFACE * s));
    }
    painter.rect(node_rect, theme::RADIUS_SURFACE * s, theme::panel(), Stroke::new(s, theme::node_outline()), egui::StrokeKind::Inside);
    let header = to_screen(Rect::from_min_size(Pos2::new(1.0, 1.0), Vec2::new(lay.width - 2.0, HEADER)));
    painter.rect_filled(
        header,
        egui::CornerRadius { nw: ((theme::RADIUS_SURFACE - 1.0) * s) as u8, ne: ((theme::RADIUS_SURFACE - 1.0) * s) as u8, sw: 0, se: 0 },
        theme::header_color(graph::catalog::category_for(&node.kind).header),
    );
    let header_response = ui.interact(header, id.with("header"), Sense::click_and_drag());
    let header_response = if full {
        header_response.tip(controls::node_description(node))
    } else {
        header_response.tip(format!(
            "{}\n{} · {}\nZoom in to edit.",
            node.name,
            graph::kind_label(&node.kind),
            if node.muted {
                "Muted"
            } else if node.bypass {
                "Bypassed"
            } else {
                view.text.as_str()
            }
        ))
    };
    if full {
        if let Some(draft) = runtime.rename.as_mut() {
            // The field starts one margin before the title, so the text stays
            // where it was. Margins are whole points.
            let margin = (theme::space::XS * s).round();
            let rename_rect = header.shrink2(Vec2::new(theme::space::XS * s, theme::space::XXS * s));
            let rename_rect = Rect::from_min_max(Pos2::new(header.left() + theme::space::M * s - margin, rename_rect.top()), rename_rect.max);
            let rename_id = id.with("rename");
            ui.painter().rect(rename_rect, theme::RADIUS_CONTROL * s, theme::well(), Stroke::new(s.max(1.0), theme::focus()), egui::StrokeKind::Inside);
            let response = egui::TextEdit::singleline(draft)
                .id(rename_id)
                .font(title_font(s))
                .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(margin as i8, 0)))
                .char_limit(80)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(rename_rect.width())
                .min_size(rename_rect.size())
                .show(&mut widgets::field_ui(ui, rename_rect))
                .response;
            if runtime.rename_focus {
                response.request_focus();
                runtime.rename_focus = false;
            }
            let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            if escape {
                runtime.rename = None;
            } else if enter || response.lost_focus() {
                let name = draft.trim().to_owned();
                runtime.rename = None;
                if !name.is_empty() && name != node.name {
                    actions.push(Action::Rename(name));
                }
            }
        } else {
            widgets::text_elided(
                &painter,
                Pos2::new(header.left() + theme::space::M * s, header.center().y),
                Align2::LEFT_CENTER,
                &node.name,
                title_font(s),
                theme::text(),
                header.width() - 2.0 * theme::space::M * s,
            );
        }
    }
    for response in [&surface, &header_response] {
        if response.drag_started_by(egui::PointerButton::Primary) || response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            if let Some(pointer) = ui.input(|i| i.pointer.press_origin()) {
                actions.push(Action::Press { modifiers: ui.input(|i| i.modifiers), pointer });
            }
        }
        if response.double_clicked() && full && env.can_edit {
            runtime.rename = Some(node.name.clone());
            runtime.rename_focus = true;
            actions.push(Action::Reveal);
        }
        if response.secondary_clicked() {
            actions.push(Action::ContextMenu);
        }
    }

    if full {
        // Port labels.
        let body_font = theme::font(theme::font_size::BODY * s, Weight::Regular);
        let label_width = (lay.width - 2.0 * INSET) * s;
        let mut first_label = None;
        for port in &lay.outputs {
            let anchor = cam.to_screen(Pos2::new(origin.x + lay.width - INSET, origin.y + port.y));
            let label_rect = widgets::text_elided(&painter, anchor, Align2::RIGHT_CENTER, &port.label, body_font.clone(), theme::text(), label_width);
            first_label = first_label.or(Some((label_rect, true)));
        }
        for port in &lay.inputs {
            let anchor = cam.to_screen(Pos2::new(origin.x + INSET, origin.y + port.y));
            let label_rect = widgets::text_elided(&painter, anchor, Align2::LEFT_CENTER, &port.label, body_font.clone(), theme::text(), label_width);
            first_label = first_label.or(Some((label_rect, false)));
            if port.kind == "sidechain" && matches!(node.kind.as_str(), "gate" | "expander") {
                ui.interact(label_rect, id.with(("port-help", port.port, port.kind)), Sense::hover())
                    .tip("Trigger\nOptional detector-only audio; never heard. Without a cable the node detects its own input.");
            } else if port.kind == "control" && graph::linked::has_legacy_connection(env.graph, node) {
                ui.interact(label_rect, id.with(("port-help", port.port, port.kind)), Sense::hover())
                    .tip("Existing level link. Use a Mix node for new level control.");
            }
        }
        // The status comes and goes, so it takes the free side of the first
        // port row instead of a line of its own. Dynamics nodes always show
        // one, in the body with their meter strip.
        if let Some((label, output)) = first_label.filter(|_| view.visible && !controls::is_dynamics(&node.kind)) {
            let gap = theme::space::M * s;
            let (x, align, width) = if output {
                let left = node_rect.left() + INSET * s;
                (left, Align2::LEFT_CENTER, label.left() - gap - left)
            } else {
                let right = node_rect.right() - INSET * s;
                (right, Align2::RIGHT_CENTER, right - gap - label.right())
            };
            let shown = widgets::text_elided(&painter, Pos2::new(x, label.center().y), align, &view.text, body_font, view.color, width);
            if !view.help.is_empty() {
                ui.interact(shown, id.with("status"), Sense::hover()).tip(&view.help);
            }
        }
        if let Some(meter_rect) = lay.meter {
            let meter_screen = to_screen(meter_rect);
            let hidden = node.muted || linked_level_silenced(env.graph, node) || !env.can_edit || status.is_none_or(|st| st.path.state != "Running");
            let stereo = status.is_some_and(|st| st.channels == 2);
            let (left, right) = status.map_or((0.0, 0.0), |st| {
                if stereo { (f64::from(st.peak_left), f64::from(st.peak_right)) } else { (f64::from(st.peak), f64::from(st.peak)) }
            });
            let observe = observe_peak(node, status, env, runtime);
            runtime.meter.update(left, right, if stereo { 2 } else { 1 }, status.is_some_and(|st| st.clipped), hidden, env.reduced_animation, env.now, observe);
            runtime.meter.advance(env.now);
            meter::paint(&painter, meter_screen, &runtime.meter, s);
            let lines = runtime.meter.peak_lines();
            // Title plus one line: "Left · … · Right · …" for stereo.
            ui.interact(meter_screen, id.with("meter"), Sense::hover()).tip(format!("Highest observed peak\n{}", lines.join(" · ")));
            if let Some(next) = runtime.meter.next_frame() {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(next));
            }
        }
        if problem {
            let output_device = matches!(node.kind.as_str(), "output" | "virtualOutput");
            let icon = if output_device {
                Rect::from_min_size(Pos2::new(18.0, lay.content_top + theme::space::S), Vec2::new(18.0, 16.0))
            } else {
                Rect::from_min_size(Pos2::new(18.0, 1.0 + HEADER + 6.0), Vec2::new(18.0, 16.0))
            };
            paint_warning_icon(&painter, to_screen(icon));
        }
        runtime.editing = false;
        let mut ctx = ItemCtx { ui, cam, node, status, origin, env, runtime, actions, id, view: &view, notice: notice.as_ref(), s };
        for (item, rect) in &lay.items {
            ctx.item(item, *rect);
        }
        if let Some(bypass) = lay.bypass {
            let rect = to_screen(bypass);
            // Older versions could mute any node. The button that brings its
            // audio back looks and reads like Mute on a device until then.
            let legacy_muted = node.muted;
            let on = node.bypass;
            // Bypass is amber, not Mute's red: audio still passes, only this
            // node's processing is skipped.
            let (label, lit, fill) = if legacy_muted { ("Muted", true, theme::mute()) } else { ("Bypass", on, theme::bypass()) };
            let style = ButtonStyle { weight: Weight::SemiBold, ..ButtonStyle::state(lit, fill, theme::ink_on(fill), theme::font_size::BODY) };
            let response = widgets::button(ui, id.with("bypass"), rect, label, style, env.can_edit, s);
            let help = if legacy_muted {
                "Muted in an older version\nTurn off to restore audio, with this node's processing bypassed."
            } else if node.kind == "control" {
                if on { "Apply the multiplier again." } else { "Leave linked levels unchanged." }
            } else if on {
                "Restore this node's processing and level adjustment."
            } else if node.kind == "crossfade" {
                "Play input A only, without blending input B."
            } else {
                "Pass audio through without this node's processing or level adjustment."
            };
            if response.tip(help).clicked() {
                let value = node.muted || !node.bypass;
                edit(actions, &node.id, move |n| {
                    n.muted = false;
                    n.bypass = value;
                });
            }
        }
    }
    if selected {
        // Selection still works while the layout is locked; the outline
        // dims to show the node cannot move.
        let color = if env.layout_locked { theme::muted() } else { theme::node_selected() };
        painter.rect_stroke(node_rect, theme::RADIUS_SURFACE * s, Stroke::new(2.0, color), egui::StrokeKind::Outside);
    }
    surface
}

/// The node's name, and the field that renames it: the same font, so the
/// text does not move when editing starts.
fn title_font(scale: f32) -> egui::FontId {
    theme::font(theme::font_size::HEADING * scale, Weight::SemiBold)
}

fn paint_warning_icon(painter: &egui::Painter, rect: Rect) {
    let p = |x: f32, y: f32| Pos2::new(rect.left() + x / 18.0 * rect.width(), rect.top() + y / 16.0 * rect.height());
    painter.add(egui::Shape::convex_polygon(vec![p(9.0, 0.0), p(18.0, 16.0), p(0.0, 16.0)], theme::meter_high(), Stroke::NONE));
    painter.rect_filled(Rect::from_min_max(p(8.0, 5.0), p(10.0, 10.5)), 0.0, theme::panel());
    painter.rect_filled(Rect::from_min_max(p(8.0, 12.0), p(10.0, 14.0)), 0.0, theme::panel());
}

/// How soon a problem notice needs repainting: only a pulsing one moves.
fn warning_pulse_interval(reduced_animation: bool, system_animation: bool) -> Option<std::time::Duration> {
    (!reduced_animation && system_animation).then_some(std::time::Duration::from_millis(33))
}

/// Availability warnings pulse only the selected device text.
fn warning_text_color(now: f64, pulses: bool) -> Color32 {
    if !pulses {
        return theme::meter_high();
    }
    let period = 1.6;
    let phase = (now % period) / period;
    // Sine ease in-out, red → normal → red.
    let t = if phase < 0.5 { phase * 2.0 } else { (1.0 - phase) * 2.0 };
    let eased = (1.0 - (std::f64::consts::PI * t).cos()) / 2.0;
    theme::mix(theme::meter_high(), theme::text(), eased as f32)
}

pub struct ItemCtx<'a, 'u> {
    pub(crate) ui: &'u mut Ui,
    pub(crate) cam: Camera,
    pub(crate) node: &'a GraphNode,
    pub(crate) status: Option<&'a NodeStatus>,
    pub(crate) origin: Pos2,
    pub(crate) env: &'a Env<'a>,
    pub(crate) runtime: &'a mut Runtime,
    pub(crate) actions: &'a mut Vec<Action>,
    pub(crate) id: Id,
    pub(crate) view: &'a StatusView,
    pub(crate) notice: Option<&'a Availability>,
    pub(crate) s: f32,
}

impl std::fmt::Debug for ItemCtx<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ItemCtx").field("node", &self.node.id).finish_non_exhaustive()
    }
}

impl ItemCtx<'_, '_> {
    pub(crate) fn screen(&self, r: Rect) -> Rect {
        self.cam.rect(r.translate(self.origin.to_vec2()))
    }

    fn device_text_color(&self) -> Color32 {
        if self.notice.is_some_and(|n| n.kind == NoticeKind::Problem) {
            let interval = warning_pulse_interval(self.env.reduced_animation, crate::platform::client_area_animation());
            if let Some(interval) = interval {
                self.ui.ctx().request_repaint_after(interval);
            }
            warning_text_color(self.env.now, interval.is_some())
        } else {
            theme::text()
        }
    }

    fn notice_help(&self, fallback: &str) -> String {
        match self.notice {
            Some(n) if !matches!(n.kind, NoticeKind::None | NoticeKind::Muted) => format!("{}\n{}", n.label, n.detail),
            _ => fallback.to_owned(),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn item(&mut self, item: &Item, rect: Rect) {
        let s = self.s;
        let node = self.node;
        match item {
            Item::Status => {
                let line = self.screen(Rect::from_min_size(rect.min + Vec2::new(0.0, 7.0), Vec2::new(rect.width(), 18.0)));
                let painter = self.ui.painter().clone();
                let detector_width = if self.view.detector.is_some() { 92.0 * s } else { 0.0 };
                if self.view.visible {
                    let shown = widgets::text_elided(
                        &painter,
                        Pos2::new(line.left(), line.center().y),
                        Align2::LEFT_CENTER,
                        &self.view.text,
                        theme::font(theme::font_size::BODY * s, Weight::Regular),
                        self.view.color,
                        line.width() - detector_width,
                    );
                    if !self.view.help.is_empty() {
                        self.ui.interact(shown, self.id.with("status"), Sense::hover()).tip(&self.view.help);
                    }
                }
                if let Some(detector) = &self.view.detector {
                    let r = widgets::text_elided(
                        &painter,
                        Pos2::new(line.right(), line.center().y),
                        Align2::RIGHT_CENTER,
                        detector,
                        theme::font(theme::font_size::MICRO * s, Weight::Mono),
                        theme::muted(),
                        detector_width,
                    );
                    self.ui
                        .interact(r, self.id.with("detector"), Sense::hover())
                        .tip(if node.kind == "ducking" { "Trigger level" } else { "Detector level" });
                }
                if let Some(amount) = self.view.reduction {
                    let strip = Rect::from_min_size(Pos2::new(line.left(), line.bottom() + 2.0 * s), Vec2::new(line.width(), 2.0 * s));
                    painter.rect_filled(strip, 0.0, theme::border());
                    if amount > 0.0 {
                        painter.rect_filled(Rect::from_min_size(strip.min, Vec2::new(strip.width() * amount as f32, strip.height())), 0.0, theme::accent());
                    }
                }
            }
            Item::VirtualDevice => {
                let r = self.screen(rect);
                let endpoint =
                    self.env.endpoints.iter().find(|e| graph::bindings::matches(&node.kind, e) && graph::bindings::same(&node.device, e));
                let text = match endpoint {
                    Some(e) if !e.name.is_empty() => e.name.clone(),
                    _ if !node.device.name.is_empty() => node.device.name.clone(),
                    _ if node.kind == "virtualInput" => "CABLE Output".into(),
                    _ => "Line 1".into(),
                };
                let color = self.device_text_color();
                let shown = widgets::text_elided(
                    self.ui.painter(),
                    Pos2::new(r.left(), r.center().y),
                    Align2::LEFT_CENTER,
                    &text,
                    theme::font(theme::font_size::BODY * s, Weight::Regular),
                    color,
                    r.width(),
                );
                let help = if node.kind == "virtualInput" {
                    format!("{text}\nReceives audio sent to the matching CABLE Input playback device.")
                } else {
                    format!("{text}\nSends audio to the matching Line 1 recording device.")
                };
                let help = self.notice_help(&help);
                self.ui.interact(shown.union(Rect::from_min_size(r.min, Vec2::new(r.width(), r.height()))), self.id.with("virtual"), Sense::hover()).tip(help);
            }
            Item::Device => self.device_choice(rect),
            Item::App => self.app_choice(rect),
            Item::Mono => {
                let r = self.screen(Rect::from_min_size(rect.min + Vec2::new(0.0, theme::space::S), Vec2::new(rect.width(), BUTTON)));
                let mono = node.mono || node.device.channel >= 0;
                let style = ButtonStyle::state(mono, theme::brand_action(), theme::brand_action_text(), theme::font_size::BODY);
                let response = widgets::button(self.ui, self.id.with("mono"), r, "Mono", style, self.env.can_edit, s)
                    .tip("Mono\nOn · Combine left and right\nOff · Keep stereo");
                if response.clicked() {
                    let value = !mono;
                    edit(self.actions, &node.id, move |n| {
                        n.device.channel = -1;
                        n.mono = value;
                    });
                }
            }
            Item::Direct => {
                let r = self.screen(Rect::from_min_size(rect.min + Vec2::new(0.0, theme::space::S), Vec2::new(rect.width(), BUTTON)));
                // The setting belongs to the device: outputs that share one
                // show and change it together.
                let direct = graph::bindings::device_is_direct(self.env.graph, node);
                let style = ButtonStyle::state(direct, theme::brand_action(), theme::brand_action_text(), theme::font_size::BODY);
                let response = widgets::button(self.ui, self.id.with("direct"), r, "Direct", style, self.env.can_edit, s)
                    .tip(DIRECT_HELP);
                if response.clicked() {
                    let value = !direct;
                    let id = node.id.clone();
                    self.actions.push(Action::EditGraph(Box::new(move |g| graph::bindings::set_device_direct(g, &id, value))));
                }
            }
            Item::Mute => {
                let r = self.screen(rect);
                let style = ButtonStyle::state(node.muted, theme::mute(), theme::ink(), theme::font_size::BODY);
                let label = if node.muted { "Muted" } else { "Mute" };
                let response =
                    widgets::button(self.ui, self.id.with("mute"), r, label, style, self.env.can_edit, s).tip("Silence this input or output.");
                if response.clicked() {
                    let value = !node.muted;
                    edit(self.actions, &node.id, move |n| n.muted = value);
                }
            }
            Item::Choice(key) => {
                let r = self.screen(Rect::from_min_size(rect.min, Vec2::new(rect.width(), BUTTON)));
                let options = key.options();
                let current = key.get(node);
                let selected = options.iter().position(|(value, _)| *value == current);
                let choices: Vec<Choice> = options
                    .iter()
                    .map(|(value, label)| Choice {
                        key: (*value).to_owned(),
                        label: (*label).to_owned(),
                        enabled: true,
                        help: if *key == ChoiceKey::DuckingMode { controls::ducking_description(value) } else { String::new() },
                    })
                    .collect();
                let text = selected.map_or("", |i| options[i].1);
                let (_, picked) = widgets::selector(
                    self.ui,
                    self.id.with(("choice", key.name())),
                    r,
                    selected,
                    text,
                    &choices,
                    self.env.can_edit,
                    s,
                    theme::text(),
                    &key.help(node),
                );
                if let Some(index) = picked {
                    let key = *key;
                    let value = options[index].0;
                    if value != current {
                        edit(self.actions, &node.id, move |n| key.set(n, value));
                    }
                }
            }
            Item::Fact(label, value) => {
                let r = self.screen(rect);
                let font = theme::font(theme::font_size::CAPTION * s, Weight::Regular);
                self.ui.painter().text(r.left_top(), Align2::LEFT_TOP, *label, font.clone(), theme::muted());
                self.ui.painter().text(r.left_top() + Vec2::new(FACT_VALUE_X * s, 0.0), Align2::LEFT_TOP, *value, font, theme::text());
            }
            Item::Note(text) | Item::Help(text) => {
                let color = if matches!(item, Item::Note(_)) { theme::muted() } else { theme::text() };
                let r = self.screen(Rect::from_min_max(rect.min + Vec2::new(0.0, theme::space::XS), rect.max));
                widgets::text_wrapped(self.ui.painter(), r, text, theme::font(theme::font_size::CAPTION * s, Weight::Regular), color, egui::Align::Min);
            }
            Item::Divider => {
                let r = self.screen(Rect::from_min_size(rect.min + Vec2::new(0.0, theme::space::S), Vec2::new(rect.width(), 1.0)));
                self.ui.painter().rect_filled(r, 0.0, theme::border());
            }
            Item::Dial(d, _) => self.row_dial(d, Rect::from_min_size(rect.min, Vec2::new(rect.width(), ROW_DIAL))),
            Item::Tone(dials) => {
                for (index, d) in dials.iter().enumerate() {
                    let top = theme::space::XS + (ROW_DIAL + theme::space::XS) * index as f32;
                    self.row_dial(d, Rect::from_min_size(rect.min + Vec2::new(0.0, top), Vec2::new(rect.width(), ROW_DIAL)));
                }
            }
            Item::Multiplier(d) => {
                let size = Vec2::new(136.0, dial::tile_height_for(dial::FACE_PRIMARY));
                let tile = Rect::from_min_size(Pos2::new(rect.center().x - size.x / 2.0, rect.top()), size);
                self.tile_dial(d, tile, dial::FACE_PRIMARY, true);
            }
            Item::LegacyMultiplier => {
                let r = self.screen(rect);
                let text = format!("Saved multiplier {}%", crate::text::trim_number(graph::linked::percent(node), 3));
                self.ui.painter().text(
                    Pos2::new(r.center().x, r.top() + theme::space::M * s),
                    Align2::CENTER_TOP,
                    text,
                    theme::font(theme::font_size::HEADING * s, Weight::SemiBold),
                    theme::text(),
                );
                let button = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - theme::CONTROL_SMALL), rect.max);
                let button = self.screen(button);
                if widgets::button(self.ui, self.id.with("use-multiplier"), button, "Use multiplier", ButtonStyle::console(theme::font_size::BODY), self.env.can_edit, s)
                    .tip("Set the multiplier to 100%.")
                    .clicked()
                {
                    edit(self.actions, &node.id, |n| {
                        let _ = graph::linked::set_percent(n, 100.0);
                    });
                }
            }
            Item::Group { columns, cells } => self.group(*columns, cells, rect),
            Item::Alternatives(alternatives, select) => {
                let chosen = select(node).min(alternatives.len().saturating_sub(1));
                let mut y = rect.top();
                for item in &alternatives[chosen] {
                    let height = item_height(self.ui.ctx(), item, rect.width());
                    self.item(item, Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(rect.width(), height)));
                    y += height;
                }
            }
            Item::Eq => {
                let plot = Rect::from_min_size(rect.min, Vec2::new(rect.width(), EQ_PLOT));
                let details = Rect::from_min_max(rect.min + Vec2::new(0.0, EQ_PLOT + theme::space::S), rect.max);
                super::eq::show(self, plot, details);
            }
            Item::VoicePad => {
                let pad = Rect::from_min_size(rect.min, Vec2::new(rect.width(), VOICE_PAD));
                super::voice::show(self, pad);
            }
        }
    }

    fn group(&mut self, columns: usize, cells: &[Cell], rect: Rect) {
        let row_height = group_row_height(cells);
        let columns = columns.max(1);
        let cell_width = rect.width() / columns as f32;
        let tile_width: f32 = if columns == 3 { 120.0 } else { 136.0 };
        for (index, cell) in cells.iter().enumerate() {
            let row = index / columns;
            let column = index % columns;
            let cell_rect = Rect::from_min_size(
                Pos2::new(rect.left() + cell_width * column as f32, rect.top() + theme::space::XS + row as f32 * group_row_pitch(row_height)),
                Vec2::new(cell_width, dial::tile_height_for(row_height)),
            );
            let width = tile_width.min(cell_width);
            let tile = Rect::from_min_size(Pos2::new(cell_rect.center().x - width / 2.0, cell_rect.top()), Vec2::new(width, cell_rect.height()));
            match cell {
                Cell::Dial(d) => self.tile_dial(d, tile, row_height, d.spec.primary),
                Cell::Alternatives(dials, select) => {
                    let chosen = select(self.node).min(dials.len().saturating_sub(1));
                    self.tile_dial(&dials[chosen], tile, row_height, dials[chosen].spec.primary);
                }
            }
        }
    }

    /// The name, the dial in a slot `row_height` high and the entry
    /// (`dial::tile_height_for`).
    fn tile_dial(&mut self, d: &Dial, tile: Rect, row_height: f32, primary: bool) {
        let s = self.s;
        let title = self.screen(Rect::from_min_size(tile.min, Vec2::new(tile.width(), dial::TILE_TITLE)));
        let font = theme::font(theme::font_size::CAPTION * s, Weight::SemiBold);
        self.ui.painter().text(title.center(), Align2::CENTER_CENTER, &d.spec.label, font, theme::text());
        let face_size = if primary || d.spec.variant == Variant::Compact { dial::FACE_PRIMARY } else { dial::FACE_SECONDARY };
        let slot_top = tile.top() + dial::TILE_TITLE + theme::space::XXS;
        let face = Rect::from_center_size(Pos2::new(tile.center().x, slot_top + row_height / 2.0), Vec2::splat(face_size));
        let size = Vec2::new(dial::ENTRY_WIDTH.min(tile.width()), dial::ENTRY_HEIGHT);
        let entry = Rect::from_min_size(Pos2::new(tile.center().x - size.x / 2.0, slot_top + row_height + 1.0), size);
        self.run_dial(d, face, entry);
    }

    /// Labels, an 88-unit dial column and a 118-unit entry column.
    fn row_dial(&mut self, d: &Dial, row: Rect) {
        let s = self.s;
        let entry_column = Rect::from_min_size(Pos2::new(row.right() - 118.0, row.top()), Vec2::new(118.0, row.height()));
        let dial_column = Rect::from_min_size(Pos2::new(entry_column.left() - 88.0, row.top()), Vec2::new(88.0, row.height()));
        let labels = Rect::from_min_max(row.min, Pos2::new(dial_column.left() - theme::space::XS, row.bottom()));
        let painter = self.ui.painter().clone();
        let title_height = line(theme::font_size::CAPTION);
        let detail_height = if d.spec.detail.is_empty() { 0.0 } else { theme::space::XS + title_height };
        let top = labels.center().y - (title_height + detail_height) / 2.0;
        widgets::text_elided(
            &painter,
            self.cam.to_screen(Pos2::new(self.origin.x + labels.left(), self.origin.y + top)),
            Align2::LEFT_TOP,
            &d.spec.label,
            theme::font(theme::font_size::CAPTION * s, Weight::SemiBold),
            theme::text(),
            labels.width() * s,
        );
        if !d.spec.detail.is_empty() {
            widgets::text_elided(
                &painter,
                self.cam.to_screen(Pos2::new(self.origin.x + labels.left(), self.origin.y + top + title_height + theme::space::XS)),
                Align2::LEFT_TOP,
                &d.spec.detail,
                theme::font(theme::font_size::CAPTION * s, Weight::Regular),
                theme::muted(),
                labels.width() * s,
            );
        }
        let face = Rect::from_center_size(Pos2::new(dial_column.center().x, row.top() + 2.0 + 44.0), Vec2::splat(dial::FACE_PRIMARY));
        let size = Vec2::new(dial::ENTRY_WIDTH, dial::ENTRY_HEIGHT);
        let entry = Rect::from_min_size(Pos2::new(entry_column.right() - size.x, row.center().y - size.y / 2.0), size);
        self.run_dial(d, face, entry);
    }

    fn run_dial(&mut self, d: &Dial, face: Rect, entry: Rect) {
        let value = (d.get)(self.node);
        let face_screen = self.screen(face);
        let entry_screen = self.screen(entry);
        let state = self.runtime.dials.entry(d.spec.key.clone()).or_default();
        let id = self.id.with(("dial", d.spec.key.as_str()));
        let outcome = dial::show(self.ui, id, &d.spec, value, d.spec.default, state, face_screen, entry_screen, self.s, self.env.can_edit);
        self.runtime.editing |= outcome.editing || state.dragging;
        self.apply_outcome(&outcome, d.set.clone());
    }

    /// Turns what a dial reports into edits of this node.
    pub(crate) fn apply_outcome(&mut self, outcome: &dial::Outcome, set: dial::Setter) {
        if outcome.gesture_started {
            self.begin_gesture();
        }
        if outcome.gesture_cancelled {
            self.cancel_gesture();
            return;
        }
        if let Some(next) = outcome.changed {
            self.edit(move |n| set(n, next));
        }
        if outcome.gesture_ended {
            self.end_gesture();
        }
    }

    fn device_choice(&mut self, rect: Rect) {
        let node = self.node;
        let r = self.screen(rect);
        let direction = if node.kind == "microphone" { "capture" } else { "render" };
        self.runtime.picker.devices(self.env, direction, &node.device);
        let color = self.device_text_color();
        let help = self.notice_help("Audio device\nMore devices: Settings → Audio device visibility.");
        let picker = &self.runtime.picker;
        let text = picker.selected.and_then(|i| picker.entries.get(i)).map(|entry| entry.label.as_str()).unwrap_or_default();
        let (_, picked) = widgets::selector(self.ui, self.id.with("device"), r, picker.selected, text, &picker.entries, self.env.can_edit, self.s, color, &help);
        if let Some(choice) = picked.and_then(|index| picker.devices.get(index)) {
            if !availability::can_assign(choice, self.env.endpoints, direction) {
                self.actions.push(Action::Message(format!("This device is unavailable. Reopen the list to see current devices. {}", choice.help), true));
                return;
            }
            let binding = choice.binding(-1);
            let id = node.id.clone();
            self.actions.push(Action::EditGraph(Box::new(move |g| graph::bindings::assign_device(g, &id, &binding))));
        }
    }

    fn app_choice(&mut self, rect: Rect) {
        let node = self.node;
        let r = self.screen(rect);
        self.runtime.picker.applications(self.env, &node.app);
        let color = self.device_text_color();
        let help = self.notice_help("App capture\nCaptures a copy of the app's audio; its own playback continues.\nThe same speakers on both paths double the audio.");
        let picker = &self.runtime.picker;
        let text = picker.selected.and_then(|i| picker.entries.get(i)).map(|entry| entry.label.as_str()).unwrap_or_default();
        let (_, picked) = widgets::selector(self.ui, self.id.with("app"), r, picker.selected, text, &picker.entries, self.env.can_edit, self.s, color, &help);
        if let Some(app) = picked.and_then(|index| picker.applications.get(index)) {
            if app.process_id != 0 && app.executable_path.is_empty() {
                self.actions.push(Action::Message(
                    "Windows did not provide this app's identity. Choose another app or use the virtual input.".into(),
                    true,
                ));
                return;
            }
            let pid = app.process_id;
            let path = app.executable_path.clone();
            let name = if pid == 0 && path.is_empty() { String::new() } else { app.name.clone() };
            edit(self.actions, &node.id, move |n| {
                n.app = vinemix_model::config::ProcessBinding { process_id: pid, executable_path: path.clone(), name: name.clone() };
            });
        }
    }
}

impl ItemCtx<'_, '_> {
    pub fn edit(&mut self, change: impl Fn(&mut GraphNode) + Send + 'static) {
        edit(self.actions, &self.node.id, change);
    }
    pub fn begin_gesture(&mut self) {
        self.runtime.before_gesture = Some(Box::new(self.node.clone()));
        self.actions.push(Action::BeginGesture);
    }
    pub fn end_gesture(&mut self) {
        self.runtime.before_gesture = None;
        self.actions.push(Action::EndGesture);
    }
    /// Ends the gesture with the node's settings as they were when it began.
    /// History drops a gesture that changed nothing, so no undo step is left.
    pub fn cancel_gesture(&mut self) {
        if let Some(before) = self.runtime.before_gesture.take() {
            self.edit(move |n| *n = with_settings_of(&before, n));
        }
        self.actions.push(Action::EndGesture);
    }
}

/// `current` with the audio settings of `before`. Its place, name and what it
/// is connected to in Windows are not set by dragging a control, and may have
/// changed for another reason meanwhile.
fn with_settings_of(before: &GraphNode, current: &GraphNode) -> GraphNode {
    GraphNode {
        x: current.x,
        y: current.y,
        name: current.name.clone(),
        device: current.device.clone(),
        app: current.app.clone(),
        auto_assign_device: current.auto_assign_device,
        direct: current.direct,
        ..before.clone()
    }
}

/// Sockets in world coordinates for cable anchoring and snapping.
pub fn socket_world(origin: Pos2, lay: &Layout, port: &Port) -> Pos2 {
    Pos2::new(origin.x + if port.output { lay.width - 0.5 } else { 0.5 }, origin.y + port.y)
}

/// Draws a socket glyph: circle (audio), diamond (trigger) or square (control).
pub fn paint_socket(painter: &egui::Painter, center: Pos2, kind: &str, color: Color32, connected: bool, highlighted: bool, s: f32) {
    let fill = if connected { color } else { theme::canvas() };
    let stroke_color = if highlighted {
        theme::node_selected()
    } else if connected {
        theme::canvas()
    } else {
        color
    };
    // The outline stays inside the glyph's size (12 for the circle and the
    // diamond, 10 for the square), so the shape is inset by half its width.
    let stroke = Stroke::new(1.6 * s, stroke_color);
    let inset = 0.8 * s;
    match kind {
        "control" => {
            painter.rect(Rect::from_center_size(center, Vec2::splat(10.0 * s - 2.0 * inset)), 1.5 * s, fill, stroke, egui::StrokeKind::Middle);
        }
        "sidechain" => {
            let r = 6.0 * s - inset;
            painter.add(egui::Shape::convex_polygon(
                vec![center + Vec2::new(-r, 0.0), center + Vec2::new(0.0, -r), center + Vec2::new(r, 0.0), center + Vec2::new(0.0, r)],
                fill,
                stroke,
            ));
        }
        _ => {
            super::widgets::circle(painter, center, 6.0 * s - inset, fill, stroke);
        }
    }
}

#[cfg(test)]
pub(crate) mod layout_tests {
    use super::picker_cache_tests::env;
    use super::*;
    use crate::ui::test_support::Harness;

    /// Every kind, and the states that change what a node shows.
    fn nodes() -> Vec<GraphNode> {
        let mut nodes: Vec<GraphNode> = graph::KINDS.iter().map(|kind| graph::new_node(kind, 0.0, 0.0)).collect();
        for mode in ["compress", "limit"] {
            let mut old = graph::new_node("compressor", 0.0, 0.0);
            old.dynamics_ui_version = 0;
            old.compressor.mode = mode.into();
            nodes.push(old);
        }
        let mut old_control = graph::new_node("control", 0.0, 0.0);
        old_control.control_multiplier = -1.0;
        old_control.gain_db = 12.0;
        nodes.push(old_control);
        nodes
    }

    fn measured(node: &GraphNode) -> Layout {
        let graph = AudioGraph { nodes: vec![node.clone()], ..AudioGraph::default() };
        Harness::new().frame(|ui| layout(ui.ctx(), node, &graph))
    }

    /// The parts of a node follow each other without overlapping, and its
    /// height ends one margin after the last.
    #[test]
    fn node_parts_stack_without_overlap() {
        for node in nodes() {
            let lay = measured(&node);
            let kind = &node.kind;
            let mut y = lay.content_top + theme::space::S;
            for (item, rect) in &lay.items {
                assert!((rect.top() - y).abs() < 0.01 && rect.height() > 0.0, "{kind}: {item:?} starts where the one above ends");
                y = rect.bottom();
            }
            assert!(y <= lay.inputs_top - theme::space::S + 0.01, "{kind}: the controls end above the input ports");
            let sockets: Vec<f32> = lay.outputs.iter().chain(&lay.inputs).map(|port| port.y).collect();
            assert!(sockets.windows(2).all(|pair| pair[1] - pair[0] >= ROW - 0.01), "{kind}: ports are a row apart: {sockets:?}");
            assert!(lay.outputs.iter().all(|port| port.y + ROW / 2.0 <= lay.content_top + 0.01), "{kind}: output rows above the body");
            assert!(lay.inputs.iter().all(|port| port.y - ROW / 2.0 >= lay.inputs_top - 0.01), "{kind}: input rows below it");
            let last_row = lay.inputs.last().map_or(lay.inputs_top, |port| port.y + ROW / 2.0);
            match lay.bypass {
                Some(bar) => {
                    assert!(bar.width() >= 80.0 && bar.height() >= 24.0, "{kind}: easy to hit");
                    assert!(lay.inputs.is_empty() || (bar.bottom() - last_row).abs() < 0.01, "{kind}: beside the last port");
                    assert!(lay.items.iter().all(|(_, rect)| rect.bottom() <= bar.top()), "{kind}: below the controls");
                    for port in &lay.inputs {
                        let label = Harness::new().frame(|ui| widgets::text_width(ui.ctx(), &port.label, theme::font(theme::font_size::BODY, Weight::Regular)));
                        assert!(INSET + label + theme::space::M <= bar.left(), "{kind}: clear of {:?}", port.label);
                    }
                    assert!((lay.height - bar.bottom() - INSET).abs() < 0.01, "{kind}: as far from the bottom as from the sides");
                }
                None => assert!(lay.height > last_row && lay.height < last_row + theme::space::M, "{kind}: no empty band at the end"),
            }
            if let Some(meter) = lay.meter {
                assert!(meter.height() >= 80.0 && meter.bottom() < lay.inputs_top, "{kind}: the meter fits the body: {meter:?}");
                assert!(lay.items.iter().all(|(_, rect)| rect.left() >= meter.right()), "{kind}: beside the controls");
            }
        }
    }

    /// The last button of the device block (Mono or Direct) and the Level
    /// dial are each one step from the line between them.
    #[test]
    fn the_divider_sits_one_step_from_its_neighbors() {
        for kind in ["microphone", "output"] {
            let lay = measured(&graph::new_node(kind, 0.0, 0.0));
            let position = lay.items.iter().position(|(item, _)| matches!(item, Item::Divider)).expect("a divider");
            let (above, button) = &lay.items[position - 1];
            let (_, divider) = &lay.items[position];
            assert!(matches!(above, Item::Mono | Item::Direct), "{kind}: {above:?}");
            assert_eq!(button.bottom(), divider.top(), "{kind}");
            assert_eq!(divider.height(), 2.0 * theme::space::S + 1.0, "{kind}: one step, the line, one step");
        }
        for node in nodes() {
            assert!(!matches!(measured(&node).items.first(), Some((Item::Divider, _))), "{}: no line under nothing", node.kind);
        }
    }

    /// One frame of `node` at `zoom`: the space it takes and what it asks for.
    fn show_node(harness: &mut Harness, node: &GraphNode, status: Option<&NodeStatus>, zoom: f32, runtime: &mut Runtime) -> (Rect, Vec<Action>) {
        let graph = AudioGraph { nodes: vec![node.clone()], ..AudioGraph::default() };
        let env = env(&graph, &[], &[], 1, availability::Visibility::default());
        let cam = Camera { origin: Pos2::new(20.0, 20.0), pan: Vec2::ZERO, zoom };
        let mut actions = Vec::new();
        let size = harness.frame(|ui| {
            let lay = layout(ui.ctx(), node, &graph);
            show(ui, cam, node, Pos2::ZERO, &lay, status, &env, runtime, false, &mut actions);
            Vec2::new(lay.width, lay.height)
        });
        (cam.rect(Rect::from_min_size(Pos2::ZERO, size)), actions)
    }

    /// A node drawn by itself at 100%, its edits applied to it as the canvas
    /// would.
    pub(crate) struct Stage {
        pub harness: Harness,
        pub node: GraphNode,
        runtime: Runtime,
        /// What the node asked for, in order.
        log: Vec<String>,
    }

    impl Stage {
        pub(crate) fn new(node: GraphNode) -> Self {
            let mut harness = Harness::sized(1000.0, 1000.0);
            harness.enable_accessibility();
            let mut stage = Self { harness, node, runtime: Runtime::default(), log: Vec::new() };
            stage.frame();
            stage.frame();
            stage
        }

        pub(crate) fn frame(&mut self) {
            for action in show_node(&mut self.harness, &self.node, None, 1.0, &mut self.runtime).1 {
                if let Action::Edit(_, change) = &action {
                    change(&mut self.node);
                }
                self.log.push(format!("{action:?}"));
            }
        }

        /// Where the control assistive technology calls `name` is.
        pub(crate) fn rect_of(&self, name: &str) -> Rect {
            let bounds = self.harness.accessible(name).and_then(|node| node.bounds()).unwrap_or_else(|| panic!("{name} is shown"));
            Rect::from_min_max(Pos2::new(bounds.x0 as f32, bounds.y0 as f32), Pos2::new(bounds.x1 as f32, bounds.y1 as f32))
        }

        pub(crate) fn move_to(&mut self, at: Pos2) {
            self.harness.move_to(at);
            self.frame();
        }

        pub(crate) fn press(&mut self, at: Pos2) {
            self.move_to(at);
            self.harness.press(at);
            self.frame();
        }

        pub(crate) fn release(&mut self, at: Pos2) {
            self.harness.release(at);
            self.frame();
        }

        pub(crate) fn key(&mut self, key: egui::Key) {
            self.harness.key(key);
            self.frame();
        }

        /// How many gestures the node began and ended.
        pub(crate) fn gestures(&self) -> (usize, usize) {
            let count = |name: &str| self.log.iter().filter(|entry| entry.as_str() == name).count();
            (count("BeginGesture"), count("EndGesture"))
        }
    }

    /// A status shares the first port row: it must leave that port's label
    /// alone and be readable in full.
    #[test]
    fn a_status_fits_beside_the_first_port_label() {
        let clipping = NodeStatus { clipped: true, path: vinemix_model::status::PathState { state: "Running".into(), ..Default::default() }, ..NodeStatus::default() };
        for zoom in [0.75, 1.0, 1.7] {
            for mut node in nodes().into_iter().filter(|node| !controls::is_dynamics(&node.kind)) {
                let kind = node.kind.clone();
                let (text, status) = if controls::is_device(&kind) {
                    node.muted = false;
                    node.device.id = "example-device".into();
                    node.app.executable_path = "C:/Example/Player.exe".into();
                    ("Clipping · lower the level", Some(&clipping))
                } else {
                    node.muted = true;
                    (if controls::has_bypass(&kind) { "Muted · click Muted to unmute" } else { "Muted · right-click to reset" }, None)
                };
                let mut harness = Harness::sized(1400.0, 1700.0);
                let mut runtime = Runtime::default();
                show_node(&mut harness, &node, status, zoom, &mut runtime);
                let (rect, _) = show_node(&mut harness, &node, status, zoom, &mut runtime);
                let shown = harness.text_rect(text).unwrap_or_else(|| panic!("{kind} at {zoom}: shows {text:?}"));
                assert!(rect.contains_rect(shown), "{kind} at {zoom}: {shown:?} in {rect:?}");
                let font = theme::font(theme::font_size::BODY * zoom, Weight::Regular);
                let natural = harness.ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x);
                assert!(shown.width() >= natural - 0.5, "{kind} at {zoom}: cut to {} of {natural}", shown.width());
                let (outputs, inputs) = ports(&node, &AudioGraph::default());
                let label = &outputs.first().or(inputs.first()).expect("a port").label;
                let beside = harness.text_runs(label).into_iter().map(|(rect, _)| rect).find(|rect| *rect != shown && (rect.center().y - shown.center().y).abs() < 2.0);
                let beside = beside.unwrap_or_else(|| panic!("{kind} at {zoom}: {label:?} is on the same row"));
                assert!(!beside.intersects(shown), "{kind} at {zoom}: {beside:?} under {shown:?}");
            }
        }
    }

    /// A node muted by an older version: the button that restores its audio
    /// is lit and named in the status, and does what it always did.
    #[test]
    fn a_node_muted_by_an_older_version_names_its_way_out() {
        let mut node = graph::new_node("mix", 0.0, 0.0);
        node.muted = true;
        let mut stage = Stage::new(node);
        assert!(stage.harness.find_text("Muted · click Muted to unmute").is_some());
        assert!(stage.harness.accessible("Bypass").is_none(), "an unlit Bypass would say the opposite");
        let button = stage.rect_of("Muted").center();
        stage.press(button);
        stage.release(button);
        assert_eq!((stage.node.muted, stage.node.bypass), (false, true), "audio passes again, without the node's processing");
        stage.move_to(Pos2::ZERO);
        stage.frame();
        assert!(stage.harness.accessible("Bypass").is_some() && stage.harness.find_text("Muted").is_none());
    }

    /// Fine steps with the mouse alone (TWEAK-007): right-click, then the
    /// popup's − and +, which stay under the pointer. Nothing else is in it.
    #[test]
    fn a_dial_can_be_adjusted_finely_with_the_mouse_alone() {
        let mut node = graph::new_node("gain", 0.0, 0.0);
        node.gain_db = -9.8;
        let mut stage = Stage::new(node);
        let face = stage.rect_of("Level");
        let dial = face.center();
        stage.move_to(dial);
        stage.harness.press_secondary(dial);
        stage.frame();
        stage.harness.release_secondary(dial);
        for _ in 0..4 {
            stage.frame();
        }
        let click = |stage: &mut Stage, at: Pos2| {
            stage.press(at);
            stage.release(at);
            stage.frame();
        };
        let smaller = stage.rect_of("Smaller level");
        assert!(smaller.top() > face.bottom(), "the menu leaves the dial in view");
        for expected in [-9.9, -10.0, -10.1] {
            click(&mut stage, smaller.center());
            assert!((stage.node.gain_db - expected).abs() < 1e-9, "{} not {expected}", stage.node.gain_db);
            assert_eq!(stage.rect_of("Smaller level"), smaller, "the button stays under the pointer");
        }
        let larger = stage.rect_of("Larger level").center();
        click(&mut stage, larger);
        assert!((stage.node.gain_db + 10.0).abs() < 1e-9);
        // Double-clicking the dial still resets it while the popup is open.
        // Time passes first: clicks this quick would count as a triple.
        for _ in 0..45 {
            stage.frame();
        }
        for _ in 0..2 {
            stage.press(dial);
            stage.release(dial);
        }
        stage.frame();
        assert_eq!(stage.node.gain_db, 0.0);
        stage.frame();
        assert!(stage.harness.accessible("Smaller level").is_none(), "a click outside closes the popup");
    }

    /// Cancelling puts every setting back exactly, so that history sees no
    /// change, and leaves alone what a drag does not set.
    #[test]
    fn a_cancelled_gesture_restores_the_settings_and_keeps_the_rest() {
        let before = graph::new_node("gain", 10.0, 20.0);
        let mut current = before.clone();
        current.gain_db = -7.3;
        current.balance = 0.4;
        assert_eq!(with_settings_of(&before, &current), before);
        current.x = 50.0;
        current.name = "Renamed".into();
        let restored = with_settings_of(&before, &current);
        assert_eq!((restored.x, restored.name.as_str(), restored.gain_db, restored.balance), (50.0, "Renamed", before.gain_db, before.balance));
    }

    /// Dragging a dial on a node and pressing Escape: the edits add up to no
    /// change at all.
    #[test]
    fn escape_during_a_dial_drag_leaves_the_node_as_it_was() {
        let mut node = graph::new_node("gain", 0.0, 0.0);
        node.gain_db = -12.3;
        let mut stage = Stage::new(node);
        let before = stage.node.clone();
        let center = stage.rect_of("Level").center();
        stage.press(center);
        for distance in [10.0, 20.0, 30.0] {
            stage.move_to(center - Vec2::new(0.0, distance));
        }
        assert!(stage.node.gain_db > -12.3, "the drag is live");
        stage.key(egui::Key::Escape);
        assert_eq!(stage.node, before);
        stage.move_to(center - Vec2::new(0.0, 60.0));
        stage.release(center);
        assert_eq!(stage.node, before);
        assert_eq!(stage.gestures(), (1, 1), "{:?}", stage.log);
    }

    /// Renaming starts with the title exactly where it was.
    #[test]
    fn the_rename_field_does_not_move_the_title() {
        let node = graph::new_node("gain", 0.0, 0.0);
        for zoom in [0.75, 1.0, 1.35, 2.0] {
            let mut harness = Harness::sized(1200.0, 1200.0);
            let mut runtime = Runtime::default();
            for _ in 0..2 {
                show_node(&mut harness, &node, None, zoom, &mut runtime);
            }
            let title = harness.text_rect(&node.name).expect("the title");
            runtime.rename = Some(node.name.clone());
            runtime.rename_focus = true;
            for _ in 0..3 {
                show_node(&mut harness, &node, None, zoom, &mut runtime);
            }
            let field = harness.text_rect(&node.name).expect("the name in the field");
            assert!((title.left() - field.left()).abs() <= 1.0 && (title.top() - field.top()).abs() <= 1.0, "at {zoom}: {title:?} became {field:?}");
            assert!((title.height() - field.height()).abs() <= 1.0, "at {zoom}: the same size: {title:?} {field:?}");
        }
    }
}

#[cfg(test)]
mod picker_cache_tests {
    use super::*;
    use vinemix_model::config::{DeviceBinding, ProcessBinding};

    fn endpoint(id: &str, state: &str) -> Endpoint {
        Endpoint { id: id.into(), name: format!("Example {id}"), direction: "capture".into(), state: state.into(), transport: "physical".into(), channels: 2, ..Default::default() }
    }

    pub(super) fn env<'a>(graph: &'a AudioGraph, endpoints: &'a [Endpoint], applications: &'a [ApplicationInfo], generation: u64, visibility: availability::Visibility) -> Env<'a> {
        Env {
            graph,
            endpoints,
            applications,
            inventory_generation: generation,
            visibility,
            can_edit: true,
            preview: true,
            layout_locked: false,
            reduced_animation: false,
            now: 0.0,
            meter_sequence: 0,
            audio_frames: 0,
            acknowledged: None,
        }
    }

    /// AUD-09: a problem notice that does not pulse asks for no repaints.
    #[test]
    fn a_still_problem_notice_requests_no_repaints() {
        assert_eq!(warning_pulse_interval(true, true), None);
        assert_eq!(warning_pulse_interval(false, false), None);
        assert_eq!(warning_pulse_interval(false, true), Some(std::time::Duration::from_millis(33)));
        assert_eq!(warning_text_color(0.4, false), theme::meter_high());
        assert_ne!(warning_text_color(0.4, true), theme::meter_high());
    }

    /// RUST-REV-013: a picker's list is built once and again only when the
    /// inventory, the saved binding or the visibility settings change.
    #[test]
    fn device_choices_are_rebuilt_exactly_when_their_inputs_change() {
        let graph = AudioGraph::default();
        let before = vec![endpoint("a", "Active"), endpoint("b", "Active"), endpoint("c", "Unplugged")];
        let binding = DeviceBinding { id: "a".into(), name: "Example a".into(), ..DeviceBinding::default() };
        let hidden = availability::Visibility::default();
        let mut cache = PickerCache::default();
        for _ in 0..50 {
            cache.devices(&env(&graph, &before, &[], 7, hidden), "capture", &binding);
        }
        assert_eq!(cache.builds, 1, "fifty frames, one build");
        let labels = |cache: &PickerCache| cache.entries.iter().map(|e| e.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels(&cache), ["Not assigned", "Example a", "Example b"]);
        assert_eq!(cache.selected, Some(1));
        // A device disappears: the generation advances and the list follows.
        let after = vec![endpoint("a", "Active"), endpoint("c", "Unplugged")];
        cache.devices(&env(&graph, &after, &[], 8, hidden), "capture", &binding);
        assert_eq!(cache.builds, 2);
        assert_eq!(labels(&cache), ["Not assigned", "Example a"]);
        // The node is reassigned: same inventory, new current row.
        let other = DeviceBinding { id: "c".into(), name: "Example c".into(), ..DeviceBinding::default() };
        cache.devices(&env(&graph, &after, &[], 8, hidden), "capture", &other);
        assert_eq!(cache.builds, 3);
        assert_eq!(cache.selected.map(|i| cache.entries[i].label.clone()).as_deref(), Some("Example c · Unplugged"));
        // Disconnected devices are made visible (the mixer also advances the
        // generation for this; the settings alone are enough here).
        let shown = availability::Visibility { disconnected: true, ..hidden };
        cache.devices(&env(&graph, &after, &[], 8, shown), "capture", &binding);
        assert_eq!(cache.builds, 4);
        assert_eq!(labels(&cache), ["Not assigned", "Example a", "Example c · Unplugged"]);
        // Unchanged again: no further builds.
        for _ in 0..10 {
            cache.devices(&env(&graph, &after, &[], 8, shown), "capture", &binding);
        }
        assert_eq!(cache.builds, 4);
        // Entry keys are the stable identities the open list highlights by.
        assert!(cache.entries.iter().zip(&cache.devices).all(|(entry, device)| entry.key == device.key()));
    }

    #[test]
    fn application_choices_follow_the_inventory_and_the_saved_app() {
        let graph = AudioGraph::default();
        let app = |pid: u32, name: &str| ApplicationInfo { process_id: pid, executable_path: format!("C:/Example/{name}.exe"), name: name.into(), has_audio_session: true };
        let running = vec![app(20, "Zeta"), app(10, "Alpha")];
        let unset = ProcessBinding::default();
        let hidden = availability::Visibility::default();
        let mut cache = PickerCache::default();
        for _ in 0..20 {
            cache.applications(&env(&graph, &[], &running, 3, hidden), &unset);
        }
        assert_eq!(cache.builds, 1);
        assert_eq!(cache.entries.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["Choose a running app", "Alpha · PID 10", "Zeta · PID 20"], "sorted, with the prompt first");
        assert_eq!(cache.selected, Some(0));
        // A saved app that is not running stays listed as the selection.
        let saved = ProcessBinding { process_id: 99, executable_path: "C:/Example/Gone.exe".into(), name: "Gone".into() };
        cache.applications(&env(&graph, &[], &running, 3, hidden), &saved);
        assert_eq!(cache.builds, 2);
        assert_eq!(cache.selected.map(|i| cache.entries[i].label.as_str()), Some("Gone · saved selection · PID 99"));
        assert_eq!(cache.selected.map(|i| cache.applications[i].name.as_str()), Some("Gone"), "choosing it again saves the name as it was");
        // It starts: the generation advances and it is matched by path.
        let mut later = running.clone();
        later.push(ApplicationInfo { process_id: 123, executable_path: "C:/Example/Gone.exe".into(), name: "Gone".into(), has_audio_session: true });
        cache.applications(&env(&graph, &[], &later, 4, hidden), &saved);
        assert_eq!(cache.builds, 3);
        assert_eq!(cache.selected.map(|i| cache.applications[i].process_id), Some(123));
        // Switching the same node's cache between kinds cannot reuse a list.
        cache.devices(&env(&graph, &[], &later, 4, hidden), "capture", &DeviceBinding::default());
        assert_eq!(cache.builds, 4);
        cache.applications(&env(&graph, &[], &later, 4, hidden), &saved);
        assert_eq!(cache.builds, 5);
    }
}
