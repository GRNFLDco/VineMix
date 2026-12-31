//! Whole-application interface tests: the real `App` (title bar, toolbar,
//! canvas, menus, dialogs) over a preview model, run headlessly.
//!
//! No engine is started or contacted, no settings or data file is read or
//! written, and nothing is sent over the network. Geometry is in egui
//! logical points; native window behavior, real rendering and assistive
//! technology are outside what these tests observe.

use eframe::egui::{Id, Key, Pos2, Rect};

use super::super::test_support::Harness;
use super::*;

/// The dialogs and overlays the application can show.
#[derive(Clone, Copy, Debug)]
pub enum Dialog {
    About,
    Credits,
    Updates,
    WhatsNew,
    ProcessingLoad,
    Search,
    /// The quit dialog after a failed save (its four recovery choices).
    QuitFailed,
    /// Help on a topic, with that topic's practice lesson.
    Help(&'static str),
}

pub struct AppHarness {
    pub harness: Harness,
    pub app: App,
    frame: eframe::Frame,
}

impl AppHarness {
    pub fn new(width: f32, height: f32, pixels_per_point: f32) -> Self {
        Self::with_workspace(width, height, pixels_per_point, crate::preview::create_snapshot(false, true), Vec::new())
    }

    /// The application over a given preview workspace and node groups.
    pub fn with_workspace(width: f32, height: f32, pixels_per_point: f32, snapshot: crate::protocol::Snapshot, groups: Vec<crate::frames::Frame>) -> Self {
        let harness = Harness::sized(width, height).pixels_per_point(pixels_per_point);
        let app = App::headless_with(&harness.ctx, snapshot, groups);
        // A steady caret, so its position can be read on any frame.
        harness.ctx.global_style_mut(|style| style.visuals.text_cursor.blink = false);
        let mut this = Self { harness, app, frame: eframe::Frame::_new_kittest() };
        this.settle(4);
        this
    }

    pub fn frame_after(&mut self, seconds: f64) {
        let (app, frame) = (&mut self.app, &mut self.frame);
        eframe::App::logic(app, &self.harness.ctx.clone(), frame);
        self.harness.frame_after(seconds, |ui| eframe::App::ui(app, ui, frame));
    }

    pub fn frame(&mut self) {
        self.frame_after(1.0 / 60.0);
    }

    pub fn settle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame();
        }
    }

    /// Lets `seconds` pass (hover delays, double-click windows).
    pub fn wait(&mut self, seconds: f64) {
        self.frame_after(seconds);
        self.frame();
    }

    /// Bounds of the control with this accessible name (needs accessibility on).
    pub fn rect_of_named(&self, name: &str) -> Option<Rect> {
        let bounds = self.harness.accessible(name)?.bounds()?;
        Some(Rect::from_min_max(Pos2::new(bounds.x0 as f32, bounds.y0 as f32), Pos2::new(bounds.x1 as f32, bounds.y1 as f32)))
    }

    pub fn rect_of(&self, id: Id) -> Option<Rect> {
        self.harness.ctx.read_response(id).map(|response| response.rect)
    }

    pub fn click(&mut self, at: Pos2) {
        self.harness.move_to(at);
        self.frame();
        self.harness.press(at);
        self.frame();
        self.harness.release(at);
        self.frame();
        self.settle(2);
    }

    pub fn secondary_click(&mut self, at: Pos2) {
        self.harness.move_to(at);
        self.frame();
        self.harness.press_secondary(at);
        self.frame();
        self.harness.release_secondary(at);
        self.frame();
        self.settle(3);
    }

    pub fn hover(&mut self, at: Pos2) {
        self.harness.move_to(at);
        self.settle(2);
        self.wait(0.6);
    }

    pub fn key(&mut self, key: Key) {
        self.harness.key(key);
        self.frame();
    }

    pub fn type_text(&mut self, text: &str) {
        self.harness.text(text);
        self.frame();
        self.settle(2);
    }

    pub fn open_dialog(&mut self, dialog: Dialog) {
        self.app.settings_open = false;
        self.app.overlay = match dialog {
            Dialog::About => Overlay::About(crate::ui::about::AboutState::default()),
            Dialog::Credits => Overlay::Credits(0),
            Dialog::Updates => Overlay::Updates,
            Dialog::WhatsNew => Overlay::WhatsNew,
            Dialog::ProcessingLoad => Overlay::ProcessingLoad,
            Dialog::Search => {
                self.app.node_search.begin();
                Overlay::Search
            }
            Dialog::QuitFailed => Overlay::Quit(QuitSaveResult {
                saved: false,
                error: "Example: the workspace file could not be written.".into(),
                pending_changes: 2,
            }),
            Dialog::Help(topic) => Overlay::Help(super::super::help_view::HelpState::for_topic(topic)),
        };
        self.settle(3);
    }

    pub fn close_dialog(&mut self) {
        self.app.overlay = Overlay::None;
        self.settle(2);
    }

    /// Whether a dialog or overlay is showing.
    pub fn dialog_open(&self) -> bool {
        !matches!(self.app.overlay, Overlay::None)
    }

    pub fn link(&self) -> &Arc<EngineLink> {
        &self.app.link
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.app.canvas.zoom = zoom;
        self.settle(2);
    }

    pub fn zoom(&self) -> f32 {
        self.app.canvas.zoom
    }

    pub fn close_settings(&mut self) {
        self.app.settings_open = false;
        self.settle(2);
    }

    pub fn open_settings(&mut self) {
        let button = self.rect_of(Id::unique("settings")).expect("the Settings button is drawn");
        self.click(button.center());
        assert!(self.app.settings_open, "the Settings menu opened");
        self.settle(4);
    }

    pub fn settings_menu(&self) -> Rect {
        self.harness.area_rect(Id::unique("settings-menu")).expect("the Settings menu is shown")
    }

    pub fn search_field(&self) -> Rect {
        self.rect_of(Id::unique("settings-search")).expect("the search field is drawn")
    }
}

#[test]
fn minimap_click_and_drag_move_the_view() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    let map = app.rect_of(Id::unique("vinemix-minimap")).unwrap();
    let before = app.app.canvas.pan;
    app.click(map.center() + egui::vec2(30.0, 12.0));
    let after_click = app.app.canvas.pan;
    assert_ne!(before, after_click);
    let start = map.center();
    let end = start + egui::vec2(20.0, 10.0);
    app.harness.move_to(start);
    app.frame();
    app.harness.press(start);
    app.frame();
    let after_press = app.app.canvas.pan;
    app.harness.move_to(end);
    app.frame();
    app.harness.release(end);
    app.frame();
    assert_ne!(after_press, app.app.canvas.pan);
}

#[test]
fn the_whole_application_draws_headlessly() {
    let app = AppHarness::new(1280.0, 800.0, 1.0);
    let painted: Vec<String> = app.harness.painted_text().into_iter().map(|(text, _)| text).collect();
    let base = vinemix_platform::release::DISPLAY_VERSION;
    let version = if cfg!(feature = "development-build") { format!("{base} · Development build") } else { base.to_owned() };
    assert!(painted.contains(&version), "title bar version: {painted:?}");
    assert!(crate::ui::about::full_information().starts_with(&format!("VineMix {version}\n")));
    assert!(painted.iter().any(|t| t == "Settings"), "title bar: {painted:?}");
    assert!(painted.iter().any(|t| t == "Add"), "toolbar");
    assert!(painted.len() > 20, "the preview workspace is on the canvas ({} text runs)", painted.len());
}

// ----- RUST-REV-039: Settings height after clearing the search -------------

fn menu_height_through_a_search(width: f32, height: f32, pixels_per_point: f32, query: &str, clear_with_escape: bool) -> (f32, f32, f32) {
    let mut app = AppHarness::new(width, height, pixels_per_point);
    app.open_settings();
    let before = app.settings_menu().height();
    app.type_text(query);
    app.settle(6);
    assert_eq!(app.app.settings_search.query, query, "the search field received the query");
    let during = app.settings_menu().height();
    if clear_with_escape {
        app.key(Key::Escape);
    } else {
        for _ in 0..query.chars().count() {
            app.key(Key::Backspace);
        }
    }
    app.settle(8);
    assert!(app.app.settings_search.query.is_empty(), "the search was cleared");
    assert!(app.app.settings_open, "clearing the search keeps the menu open");
    (before, during, app.settings_menu().height())
}

/// The reported sequence: search for something with few or no results, then
/// clear it. The menu used to stay a two-row scroll area.
#[test]
fn clearing_the_settings_search_restores_the_menu_height() {
    for (query, label) in [("zzzzzz", "no results"), ("minimap", "one setting"), ("devices", "several results")] {
        for clear_with_escape in [true, false] {
            let (before, during, after) = menu_height_through_a_search(1280.0, 800.0, 1.0, query, clear_with_escape);
            assert!(before > 300.0, "{label}: the full menu is tall ({before})");
            assert!((after - before).abs() <= 1.0, "{label}, escape {clear_with_escape}: {before} before, {during} while searching, {after} after clearing");
            if label == "no results" {
                assert!(during < before - 100.0, "{label}: the menu shrinks to its results while searching ({during})");
            }
        }
    }
}

#[test]
fn repeated_searches_keep_restoring_the_full_menu() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_settings();
    let full = app.settings_menu().height();
    for query in ["zzzz", "quit", "zoom", "qqqq", "about"] {
        app.type_text(query);
        app.settle(6);
        app.key(Key::Escape);
        app.settle(8);
        let height = app.settings_menu().height();
        assert!((height - full).abs() <= 1.0, "after searching {query:?}: {height} instead of {full}");
    }
    // Every top-level row is back without reopening the menu.
    let painted: Vec<String> = app.harness.painted_text().into_iter().map(|(text, _)| text).collect();
    for row in ["Find node…", "Activity", "Show minimap", "Audio device visibility", "Help & shortcuts", "About VineMix", "Quit VineMix"] {
        assert!(painted.iter().any(|t| t == row), "{row} is listed again: {painted:?}");
    }
}

#[test]
fn device_visibility_expands_inside_settings_without_covering_other_rows() {
    for (width, height, scale) in [(499.0, 579.0, 1.0), (900.0, 500.0, 1.5), (1280.0, 800.0, 1.0)] {
        let mut app = AppHarness::new(width, height, scale);
        app.open_settings();
        let group = "Audio device visibility";
        let first = "Show disabled devices";
        assert!(app.harness.find_text(first).is_none());
        app.click(text_run(&app, group).center());
        app.settle(6);
        let menu = app.settings_menu();
        let parent = text_run(&app, group);
        let mut bottom = parent.bottom();
        for label in [first, "Show disconnected or missing devices", "Show advanced inputs and outputs"] {
            let child = text_run(&app, label);
            assert!(menu.contains_rect(child) && child.left() > parent.left() && child.top() > bottom, "{label}: {child:?} inside {menu:?}");
            bottom = child.bottom();
        }
        assert!(text_run(&app, "Windows sound settings").top() > bottom);
        let previous = app.app.link.state().device_visibility().disabled;
        app.click(text_run(&app, first).center());
        assert_ne!(app.app.link.state().device_visibility().disabled, previous);
        app.click(text_run(&app, group).center());
        assert!(app.harness.find_text(first).is_none());
        app.key(Key::ArrowRight);
        assert!(app.harness.find_text(first).is_some());
        app.key(Key::ArrowLeft);
        assert!(app.harness.find_text(first).is_none());
        app.click(app.search_field().center());
        app.type_text("disconnected");
        assert!(app.harness.find_text("Show disconnected or missing devices").is_some());
        assert!(app.harness.find_text(first).is_none());
    }
}

/// In a small window the menu is as tall as the window allows and scrolls;
/// clearing a search returns it to that same height, not to two rows.
#[test]
fn small_windows_and_display_scales_restore_to_the_available_height() {
    for (width, height, pixels_per_point) in [(900.0, 420.0, 1.0), (1000.0, 500.0, 1.5), (1280.0, 800.0, 1.25), (1600.0, 1000.0, 2.0), (760.0, 360.0, 1.0)] {
        let (before, during, after) = menu_height_through_a_search(width, height, pixels_per_point, "zzzzzz", true);
        assert!((after - before).abs() <= 1.0, "{width}x{height} at {pixels_per_point}: {before} before, {during} searching, {after} after");
        assert!(before <= height, "the menu fits the window: {before} in {height}");
        assert!(before > 150.0, "{width}x{height}: more than a couple of rows are visible ({before})");
    }
}

// ----- RUST-REV-040: Settings search caret, placeholder and text ------------

/// The vertical extent of the blinking caret, found as the thin vertical
/// line or rectangle painted inside the field.
fn caret(app: &AppHarness, field: Rect) -> Option<Rect> {
    app.harness.thin_vertical_marks(field.expand(1.0)).into_iter().next()
}

fn text_run(app: &AppHarness, needle: &str) -> Rect {
    app.harness.text_rect(needle).unwrap_or_else(|| panic!("{needle:?} is painted"))
}

#[test]
fn search_caret_placeholder_and_typed_text_share_one_line() {
    for pixels_per_point in [1.0, 1.25, 1.5, 2.0] {
        let mut app = AppHarness::new(1280.0, 800.0, pixels_per_point);
        app.open_settings();
        let field = app.search_field();
        assert!((field.height() - theme::CONTROL).abs() <= 0.5, "the field is as tall as other controls: {}", field.height());
        // Empty and focused: placeholder and caret.
        let placeholder = text_run(&app, "Search settings and help");
        let empty_caret = caret(&app, field).expect("the caret is painted in the empty, focused field");
        let tolerance = 0.75;
        assert!((placeholder.center().y - field.center().y).abs() <= tolerance, "{pixels_per_point}: placeholder at {} in a field centered on {}", placeholder.center().y, field.center().y);
        assert!((empty_caret.center().y - field.center().y).abs() <= tolerance, "{pixels_per_point}: caret centered on {} in a field centered on {}", empty_caret.center().y, field.center().y);
        assert!((empty_caret.left() - placeholder.left()).abs() <= 1.5, "{pixels_per_point}: the caret starts where the placeholder starts ({} vs {})", empty_caret.left(), placeholder.left());
        // Typed text sits exactly where the placeholder was.
        app.type_text("zoom");
        let typed = text_run(&app, "zoom");
        assert!((typed.left() - placeholder.left()).abs() <= 0.5 && (typed.center().y - placeholder.center().y).abs() <= 0.5, "{pixels_per_point}: typed text at {typed:?}, placeholder was at {placeholder:?}");
        let typed_caret = caret(&app, field).expect("the caret follows the text");
        assert!((typed_caret.center().y - field.center().y).abs() <= tolerance);
        assert!((typed_caret.left() - typed.right()).abs() <= 2.0, "{pixels_per_point}: the caret is at the end of the text ({} vs {})", typed_caret.left(), typed.right());
        // A query longer than the field scrolls; clearing it must bring the
        // placeholder and caret back to the same origin.
        app.key(Key::Escape);
        app.settle(4);
        let long = "a very long search query that cannot possibly fit inside the settings search field";
        app.type_text(long);
        app.settle(4);
        let scrolled_caret = caret(&app, field).expect("the caret stays visible in a scrolled query");
        assert!(field.expand(1.0).contains(scrolled_caret.center()), "{pixels_per_point}: the caret stays inside the field: {scrolled_caret:?} in {field:?}");
        app.key(Key::Escape);
        app.settle(6);
        let field = app.search_field();
        let restored = text_run(&app, "Search settings and help");
        let restored_caret = caret(&app, field).expect("the caret returns after clearing");
        assert!((restored.left() - placeholder.left()).abs() <= 0.5, "{pixels_per_point}: placeholder at {} after clearing a long query, {} before", restored.left(), placeholder.left());
        assert!((restored_caret.left() - restored.left()).abs() <= 1.5, "{pixels_per_point}: caret at {} after clearing, placeholder at {}", restored_caret.left(), restored.left());
        assert!((restored_caret.center().y - field.center().y).abs() <= tolerance);
    }
}

// ----- RUST-REV-027: custom controls in the accessibility tree --------------

/// A preview workspace of the given kinds in a row, reported as running.
fn workspace_of(kinds: &[&str]) -> crate::protocol::Snapshot {
    let mut snapshot = crate::preview::create_snapshot(false, true);
    let nodes: Vec<_> = kinds
        .iter()
        .enumerate()
        .map(|(index, kind)| {
            let mut node = crate::graph::new_node(kind, 40.0 + 700.0 * index as f64, 40.0);
            node.id = format!("a11y-{kind}");
            node
        })
        .collect();
    snapshot.status.nodes = nodes
        .iter()
        .map(|node| {
            let mut status = vinemix_model::status::NodeStatus { id: node.id.clone(), channels: 2, ..Default::default() };
            status.path.state = "Running".into();
            status
        })
        .collect();
    snapshot.configuration.graph.nodes = nodes;
    snapshot.configuration.graph.edges.clear();
    snapshot.configuration.graph.zoom = 1.0;
    snapshot.configuration.graph.pan_x = 0.0;
    snapshot.configuration.graph.pan_y = 0.0;
    snapshot
}

/// What the accessibility tree says about the painted controls. This is the
/// tree egui hands to the platform; it is not a screen-reader session.
#[test]
fn custom_controls_expose_names_values_and_descriptions() {
    use eframe::egui::accesskit::Role;
    let mut app = AppHarness::with_workspace(2400.0, 1400.0, 1.0, workspace_of(&["voiceColor", "eq", "gain"]), Vec::new());
    app.harness.enable_accessibility();
    app.settle(4);

    let pad = app.harness.accessible("Voice Color pad").expect("the Voice Color pad has an accessible node");
    assert_eq!(pad.role(), Role::Slider);
    assert_eq!(pad.value(), Some("Neutral"), "its value is the current character");
    let description = pad.description().unwrap_or_default();
    assert!(description.contains("arrows") && description.contains("Home"), "it says how to operate it: {description}");

    let plot = app.harness.accessible("Equalizer plot").expect("the EQ plot has an accessible node");
    assert_eq!(plot.value(), Some("0 of 8 bands. No band selected"));
    assert!(plot.description().unwrap_or_default().contains("Insert adds a band"), "{:?}", plot.description());

    // Dials: the hover help is concise, the accessible description keeps
    // the range and the operating instructions.
    let level = app.harness.accessible("Level").expect("the Level dial has an accessible node");
    assert_eq!(level.role(), Role::Slider);
    assert_eq!(level.numeric_value(), Some(0.0));
    let description = level.description().unwrap_or_default();
    for expected in ["Adjusts this node's audio level", "-60.0 dB to 12.0 dB", "Drag vertically", "Arrow keys", "Page Up", "resets to 0.0 dB"] {
        assert!(description.contains(expected), "the dial's description keeps {expected:?}: {description}");
    }
    let entry = app.harness.accessible("Level value").expect("the exact-value field is named");
    assert!(entry.description().unwrap_or_default().contains("Escape cancels"), "{:?}", entry.description());

    // Named, not anonymous: the other Voice Color and toolbar controls.
    let names: Vec<String> = app.harness.accessible_names().into_iter().map(|(_, name)| name).collect();
    for expected in ["Tone", "Character", "Tone value", "Add", "Settings", "Bypass"] {
        assert!(names.iter().any(|n| n == expected), "{expected} is in the accessibility tree: {names:?}");
    }
}

/// The Voice Color pad can be operated from the keyboard alone.
#[test]
fn voice_color_pad_is_keyboard_operable() {
    let mut app = AppHarness::with_workspace(1600.0, 1100.0, 1.0, workspace_of(&["voiceColor"]), Vec::new());
    let tone = |app: &AppHarness| app.app.link.state().graph().nodes[0].voice_color.tone;
    let character = |app: &AppHarness| app.app.link.state().graph().nodes[0].voice_color.ambience;
    assert_eq!((tone(&app), character(&app)), (0.0, 0.0));
    // Focus the pad with a press on its neutral handle (bottom center), which
    // does not move it.
    let natural = app.harness.text_rect("Natural").expect("the pad's Natural label");
    let handle = Pos2::new(natural.center().x, natural.top() - 14.0);
    app.click(handle);
    let (start_tone, start_character) = (tone(&app), character(&app));
    for _ in 0..5 {
        app.key(Key::ArrowRight);
    }
    app.settle(2);
    assert!((tone(&app) - (start_tone + 0.05)).abs() < 1e-9, "Right moves Tone toward bright: {} from {start_tone}", tone(&app));
    for _ in 0..3 {
        app.key(Key::ArrowUp);
    }
    app.settle(2);
    assert!((character(&app) - (start_character + 0.03)).abs() < 1e-9, "Up moves Character toward broadcast: {}", character(&app));
    app.key(Key::Home);
    app.settle(2);
    assert_eq!((tone(&app), character(&app)), (0.0, 0.0), "Home returns to Neutral");
}

/// The EQ plot keeps focus while arrow keys move a band, so repeated steps
/// keep working (they used to move focus away after the first).
#[test]
fn equalizer_bands_follow_repeated_arrow_keys() {
    let mut snapshot = workspace_of(&["eq"]);
    snapshot.configuration.graph.nodes[0].eq_bands = vinemix_model::config::default_eq_bands();
    let mut app = AppHarness::with_workspace(1600.0, 1100.0, 1.0, snapshot, Vec::new());
    app.harness.enable_accessibility();
    app.settle(3);
    let gain = |app: &AppHarness, band: usize| app.app.link.state().graph().nodes[0].eq_bands[band].gain_db;
    // Insert adds and selects a band at 1 kHz, 0 dB, once the plot has focus.
    let plot = app.rect_of_named("Equalizer plot").expect("the EQ plot is in the accessibility tree");
    app.click(Pos2::new(plot.left() + 30.0, plot.top() + 30.0));
    app.key(Key::Insert);
    app.settle(2);
    let bands = app.app.link.state().graph().nodes[0].eq_bands.len();
    assert_eq!(bands, 6, "Insert added a band");
    let added = bands - 1;
    let before = gain(&app, added);
    for _ in 0..4 {
        app.key(Key::ArrowUp);
    }
    app.settle(2);
    let after = gain(&app, added);
    assert!(after > before + 1.5, "four Up presses raised the band four steps: {before} to {after}");
    let value = app.harness.accessible("Equalizer plot").and_then(|n| n.value().map(str::to_owned)).unwrap_or_default();
    assert!(value.starts_with("6 of 8 bands. Selected: Band 6"), "the accessible value follows the selection: {value}");
}

/// Where a rendered frame's time goes on a dense workspace (RUST-REV-013 and
/// RUST-REV-030). CPU-side layout and painting only: there is no GPU here.
/// `cargo test -p vinemix-ui --release --lib frame_cost -- --ignored --nocapture`
#[test]
#[ignore = "benchmark; prints timings"]
fn frame_cost() {
    use std::time::Instant;
    let median = |mut samples: Vec<f64>| {
        samples.sort_by(f64::total_cmp);
        samples[samples.len() / 2]
    };
    // 32 nodes (the limit): device nodes with pickers plus a long effects
    // chain, and a synthetic inventory of 40 endpoints and 30 applications.
    let kinds = [
        "microphone", "microphone", "appInput", "virtualInput", "eq", "compressor", "denoiser", "gate", "reverb", "echo", "distortion", "voiceColor",
        "tone", "highPass", "lowPass", "limiter", "ducking", "expander", "deEsser", "plosive", "mix", "mix", "pan", "stereoWidth", "crossfade",
        "alignmentDelay", "control", "output", "output", "virtualOutput", "mono", "channelSwap",
    ];
    let mut snapshot = crate::preview::create_snapshot(false, true);
    let nodes: Vec<_> = kinds
        .iter()
        .enumerate()
        .map(|(index, kind)| {
            let mut node = crate::graph::new_node(kind, 40.0 + 420.0 * (index % 8) as f64, 40.0 + 520.0 * (index / 8) as f64);
            node.id = format!("dense-{index}");
            node
        })
        .collect();
    let edges: Vec<_> = (4..26).map(|i| vinemix_model::config::GraphEdge::audio(&format!("dense-edge-{i}"), &format!("dense-{i}"), &format!("dense-{}", i + 1))).collect();
    snapshot.status.nodes = nodes
        .iter()
        .map(|node| {
            let mut status = vinemix_model::status::NodeStatus { id: node.id.clone(), channels: 2, peak: 0.2, ..Default::default() };
            status.path.state = "Running".into();
            status
        })
        .collect();
    snapshot.endpoints = (0..40)
        .map(|i| vinemix_model::status::Endpoint {
            id: format!("{{0.0.{}.00000000}}.{{example-endpoint-{i:04}}}", i % 2),
            stable_id: format!("example-stable-{i:04}"),
            name: format!("Example device {i} (Example Audio Interface)"),
            direction: if i % 2 == 0 { "capture".into() } else { "render".into() },
            state: if i % 5 == 0 { "Unplugged".into() } else { "Active".into() },
            transport: "physical".into(),
            interface_name: "Example Audio Interface".into(),
            channels: 2,
            rate: 48_000,
            ..Default::default()
        })
        .collect();
    snapshot.applications = (0..30)
        .map(|i| vinemix_model::status::ApplicationInfo {
            process_id: 1000 + i,
            executable_path: format!("C:\\Program Files\\Example {i}\\example{i}.exe"),
            name: format!("Example application {i}"),
            has_audio_session: i % 3 == 0,
        })
        .collect();
    snapshot.configuration.graph.nodes = nodes;
    snapshot.configuration.graph.edges = edges;
    snapshot.configuration.graph.zoom = 1.0;
    snapshot.configuration.graph.pan_x = 0.0;
    snapshot.configuration.graph.pan_y = 0.0;
    let mut app = AppHarness::with_workspace(3600.0, 2300.0, 1.0, snapshot, Vec::new());
    app.settle(30);
    let mut frames = Vec::new();
    for _ in 0..300 {
        let started = Instant::now();
        app.frame();
        frames.push(started.elapsed().as_secs_f64() * 1e6);
    }
    let frame = median(frames);

    // The copies the canvas makes on every frame, timed alone.
    let (graph, endpoints, applications, groups) = {
        let mixer = app.app.link.state();
        (mixer.graph().clone(), mixer.endpoints().to_vec(), mixer.applications().to_vec(), mixer.frames().to_vec())
    };
    let time = |work: &dyn Fn()| {
        let mut samples = Vec::new();
        for _ in 0..2000 {
            let started = Instant::now();
            work();
            samples.push(started.elapsed().as_secs_f64() * 1e6);
        }
        median(samples)
    };
    let graph_copy = time(&|| drop(std::hint::black_box(graph.clone())));
    let inventory_copy = time(&|| drop(std::hint::black_box((endpoints.to_vec(), applications.to_vec(), groups.to_vec()))));
    let ctx = app.harness.ctx.clone();
    let layouts = time(&|| {
        let map: std::collections::HashMap<String, _> = graph.nodes.iter().map(|n| (n.id.clone(), super::super::node_view::layout(&ctx, n, &graph))).collect();
        drop(std::hint::black_box(map));
    });
    // What building one device picker's choice list costs. Before the
    // picker cache (RUST-REV-013) every picker paid this on every frame.
    let binding = graph.nodes[0].device.clone();
    let visibility = crate::availability::Visibility::default();
    let choices = time(&|| {
        let built = crate::availability::build(&endpoints, "capture", &binding, visibility);
        let selected = crate::availability::selected(&built, &binding);
        let entries: Vec<widgets::Choice> = built.iter().map(|c| widgets::Choice { key: c.key(), label: c.label(), enabled: c.selectable, help: c.help.clone() }).collect();
        drop(std::hint::black_box((entries, selected)));
    });
    let pickers = graph.nodes.iter().filter(|n| matches!(n.kind.as_str(), "microphone" | "output")).count();
    println!("dense workspace: {} nodes, {} cables, {} endpoints, {} applications", graph.nodes.len(), graph.edges.len(), endpoints.len(), applications.len());
    println!("whole frame (logic + layout + paint commands), median: {frame:.0} us");
    println!("graph copy: {graph_copy:.1} us each; the canvas makes 1 per frame ({:.1}% of the frame)", graph_copy / frame * 100.0);
    println!("inventory and group copies: {inventory_copy:.1} us ({:.1}% of the frame)", inventory_copy / frame * 100.0);
    println!("node layout map rebuild: {layouts:.1} us ({:.1}% of the frame)", layouts / frame * 100.0);
    println!(
        "building one device picker's choice list: {choices:.1} us. {pickers} pickers used to do this every frame ({:.1} us); each now rebuilds only when the inventory, its binding or the visibility settings change, so that cost is no longer part of the frame above",
        choices * pickers as f64
    );
}

/// Common monitors: physical pixels and the Windows display scale.
const MONITORS: [((f32, f32), f32); 4] = [((1920.0, 1080.0), 1.0), ((1920.0, 1080.0), 1.25), ((1920.0, 1080.0), 1.5), ((1366.0, 768.0), 1.0)];

/// A monitor's size as egui-winit reports it at interface size `zoom`: in
/// points, physical pixels over the display scale times the interface size.
fn monitor_points((physical, scale): ((f32, f32), f32), zoom: f32) -> Vec2 {
    Vec2::new(physical.0, physical.1) / (scale * zoom)
}

/// The minimum window never outgrows its monitor, so the window, Settings
/// and the window buttons stay on screen at every interface size.
#[test]
fn the_minimum_window_fits_common_monitors_at_every_interface_size() {
    for zoom in crate::mixer::INTERFACE_SIZES {
        let wanted = Vec2::new(680.0_f32.max(900.0 / zoom), 420.0_f32.max(580.0 / zoom));
        assert_eq!(minimum_size(zoom, None), wanted, "{zoom}: an unknown monitor leaves the minimum as it was");
        assert_eq!(minimum_size(zoom, Some(Vec2::ZERO)), wanted, "{zoom}: so does a monitor of no size");
        for monitor in MONITORS {
            let size = minimum_size(zoom, Some(monitor_points(monitor, zoom)));
            // In screen pixels: within the monitor, less the taskbar margin.
            let room = Vec2::new(monitor.0 .0, monitor.0 .1) / monitor.1 - MONITOR_MARGIN;
            let pixels = size * zoom;
            assert!(pixels.x <= room.x + 0.01 && pixels.y <= room.y + 0.01, "{monitor:?} at {zoom}: {pixels:?} does not fit {room:?}");
            // Only what does not fit is given up.
            let expected = wanted.min(room / zoom);
            assert!((size - expected).length() < 0.01, "{monitor:?} at {zoom}: {size:?}, expected {expected:?}");
        }
    }
    let at = |physical: (f32, f32), scale: f32, zoom: f32| minimum_size(zoom, Some(monitor_points((physical, scale), zoom)));
    assert_eq!(at((1920.0, 1080.0), 1.0, 1.0), Vec2::new(900.0, 580.0), "1080p at 100%: unchanged");
    assert_eq!(at((1920.0, 1080.0), 1.0, 2.0), Vec2::new(680.0, 420.0));
    assert_eq!(at((1920.0, 1080.0), 1.25, 2.0), Vec2::new(680.0, 384.0), "1080p at 125%, 200%: shorter");
    assert_eq!(at((1920.0, 1080.0), 1.5, 1.5), Vec2::new(680.0, 416.0));
    assert_eq!(at((1920.0, 1080.0), 1.5, 2.0), Vec2::new(608.0, 312.0), "1080p at 150%, 200%: narrower and shorter");
    assert_eq!(at((1366.0, 768.0), 1.0, 2.0), Vec2::new(651.0, 336.0));
}

/// UI-41: the smallest window keeps the title bar and toolbar apart at
/// every interface size, giving up the node count before anything overlaps.
/// Capped to a small monitor it is narrower than the chrome wants: the
/// wordmark moves aside, and Settings and the window buttons stay in view.
#[test]
fn the_smallest_window_keeps_the_chrome_apart() {
    assert_eq!(minimum_size(1.0, None), Vec2::new(900.0, 580.0));
    assert_eq!(minimum_size(2.0, None), Vec2::new(680.0, 420.0));
    for zoom in crate::mixer::INTERFACE_SIZES {
        for monitor in std::iter::once(None).chain(MONITORS.map(Some)) {
            let size = minimum_size(zoom, monitor.map(|m| monitor_points(m, zoom)));
            let scale = monitor.map_or(1.0, |m| m.1);
            let app = AppHarness::new(size.x, size.y, scale * zoom);
            let case = format!("{zoom} on {monitor:?}");
            let rect = |id: Id| app.rect_of(id).unwrap_or_else(|| panic!("{case}: {id:?} is drawn"));
            let mark = rect(Id::unique("website"));
            let lock = rect(Id::unique("layout-lock"));
            assert!(lock.left() >= mark.right() + 12.0, "{case}: the lock {lock:?} clears the wordmark {mark:?}");
            let redo = rect(Id::unique(("tool-history", true)));
            let fit = rect(Id::unique("tool-fit"));
            assert!(redo.right() + 24.0 <= fit.left(), "{case}: Redo {redo:?} and Fit {fit:?} keep their groups apart");
            if let Some(count) = app.rect_of(Id::unique("node-count")) {
                assert!(count.left() >= redo.right() + 12.0 && count.right() <= fit.left() - 12.0, "{case}: the count {count:?} sits between {redo:?} and {fit:?}");
            }
            let close = rect(Id::unique(("window", "close")));
            assert!((close.right() - size.x).abs() <= 0.5 && close.top().abs() <= 0.5, "{case}: Close {close:?} sits in the corner");
            for id in [Id::unique("settings"), Id::unique(("window", "minimize")), Id::unique(("window", "maximize"))] {
                let control = rect(id);
                assert!(control.left() >= lock.right() - 0.5 && control.right() <= size.x + 0.5, "{case}: {control:?} is reachable in a {size:?} window");
            }
        }
    }
}

// ----- 0.6.3: clicks outside overlays and menus ----------------------------

/// The toolbar's zoom reset, outside every overlay window and menu these
/// tests open (except Activity): a click that leaked through would reset
/// the canvas zoom.
fn zoom_reset(app: &AppHarness) -> Pos2 {
    app.rect_of(Id::unique("tool-zoom")).expect("the zoom reset is drawn").center()
}

/// Sets the canvas zoom in the workspace, which the canvas follows.
fn zoom_to(app: &mut AppHarness, zoom: f64) {
    {
        let link = Arc::clone(&app.app.link);
        let mut mixer = link.state();
        let (x, y) = (mixer.graph().pan_x, mixer.graph().pan_y);
        mixer.set_canvas_view(x, y, zoom);
    }
    app.settle(2);
    assert_eq!(app.zoom(), zoom as f32, "the canvas follows the workspace zoom");
}

#[test]
fn a_click_outside_find_node_closes_it_without_reaching_the_workspace() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    zoom_to(&mut app, 1.5);
    let reset = zoom_reset(&app);
    app.open_dialog(Dialog::Search);
    let window = app.rect_of(Id::unique("find-node-surface")).expect("Find node is shown");
    assert!(!window.contains(reset));
    app.click(Pos2::new(window.right() - 12.0, window.top() + 12.0));
    assert!(matches!(app.app.overlay, Overlay::Search), "a click on the window's own padding keeps it open");
    app.click(reset);
    assert!(!app.dialog_open(), "a click outside closes Find node");
    app.settle(3);
    assert_eq!(app.zoom(), 1.5, "and does not reach the control beneath");
}

/// Help's practice controls have their own dropdowns and menu: a click
/// outside Help closes the open one first, as Escape does, and only then Help.
#[test]
fn a_click_outside_help_closes_an_open_dropdown_or_menu_first() {
    use eframe::egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};
    let mut app = AppHarness::new(1600.0, 1000.0, 1.0);
    zoom_to(&mut app, 1.5);
    let reset = zoom_reset(&app);
    app.open_dialog(Dialog::Help("buttons"));
    let help = app.rect_of(Id::unique("help-surface")).expect("Help is shown");
    assert!(!help.contains(reset));
    let popup_open = |app: &AppHarness| egui::Popup::is_any_open(&app.harness.ctx);
    let example_menu_open = |app: &AppHarness| matches!(&app.app.overlay, Overlay::Help(state) if state.example_menu_open());

    // A dropdown.
    app.click(text_run(&app, "Practice microphone").center());
    assert!(popup_open(&app), "the Device dropdown opened");
    app.click(reset);
    assert!(!popup_open(&app), "the first click outside closed the dropdown");
    assert!(app.dialog_open(), "and kept Help open");

    // The example menu, at the end of the lesson.
    app.harness.move_to(help.center());
    app.frame();
    app.harness.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: Vec2::new(0.0, -2000.0), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE });
    app.settle(40);
    let button = app.rect_of(Id::unique("help-example-menu")).expect("the example menu button is drawn");
    assert!(button.top() > help.top() + 57.0 && button.bottom() < help.bottom() - 65.0, "scrolled into view: {button:?} in {help:?}");
    app.click(button.center());
    assert!(example_menu_open(&app), "the example menu opened");
    app.click(reset);
    assert!(!example_menu_open(&app), "the first click outside closed the example menu");
    assert!(app.dialog_open(), "and kept Help open");

    // The window's own padding (the header beside its title), and a drag
    // from inside that ends outside, keep Help open.
    let blank = Pos2::new(help.right() - 24.0, help.top() + 20.0);
    app.click(blank);
    assert!(app.dialog_open(), "a click on the window's own padding keeps Help open");
    app.harness.move_to(blank);
    app.frame();
    app.harness.press(blank);
    app.frame();
    for step in 1..=4 {
        app.harness.move_to(blank + (reset - blank) * (step as f32 / 4.0));
        app.frame();
    }
    app.harness.release(reset);
    app.settle(3);
    assert!(app.dialog_open(), "a drag released outside Help is not a click outside");

    // Nothing open inside: the click closes Help, and only Help.
    app.click(reset);
    assert!(!app.dialog_open(), "a click outside closes Help");
    app.settle(3);
    assert_eq!(app.zoom(), 1.5, "and does not reach the control beneath");
}

/// The Settings, Add node, Activity, Pipeline and context menus close on a
/// press outside them, and that press does nothing else.
#[test]
fn a_click_outside_a_menu_closes_it_without_reaching_the_control_beneath() {
    let mut app = AppHarness::with_workspace(1280.0, 800.0, 1.0, workspace_of(&["gain", "gain"]), Vec::new());
    zoom_to(&mut app, 1.5);
    let reset = zoom_reset(&app);
    let add = app.rect_of(Id::unique("tool-add")).expect("Add is drawn").center();
    let menu = |app: &AppHarness| app.app.canvas.menu.as_ref().map(|(menu, _)| format!("{menu:?}"));

    app.open_settings();
    app.click(reset);
    assert!(!app.app.settings_open, "Settings closed");
    assert_eq!(app.zoom(), 1.5, "the zoom reset beneath did not act");

    app.click(add);
    assert!(matches!(app.app.canvas.menu, Some((canvas::Menu::Add(_), _))), "Add opened: {:?}", menu(&app));
    app.click(reset);
    assert_eq!(menu(&app), None, "the node library closed");
    assert_eq!(app.zoom(), 1.5);

    // Activity covers the zoom controls; Add beneath it must stay shut.
    let ctx = app.harness.ctx.clone();
    app.app.run_action(&ctx, "activity");
    app.settle(3);
    assert!(matches!(app.app.canvas.menu, Some((canvas::Menu::History, _))), "Activity opened: {:?}", menu(&app));
    app.click(add);
    assert_eq!(menu(&app), None, "Activity closed and Add did not open");

    {
        let link = Arc::clone(&app.app.link);
        let mut mixer = link.state();
        app.app.canvas.selected.clear();
        app.app.canvas.pipeline_shortcut(&mut mixer, true);
    }
    app.settle(3);
    assert!(matches!(app.app.canvas.menu, Some((canvas::Menu::Pipeline, _))), "Pipeline opened: {:?}", menu(&app));
    app.click(reset);
    assert_eq!(menu(&app), None, "the pipeline menu closed");
    assert_eq!(app.zoom(), 1.5);

    // A node's context menu; a right-click outside it opens no other menu.
    let viewport = app.app.canvas.viewport();
    {
        let link = Arc::clone(&app.app.link);
        let mut mixer = link.state();
        let id = mixer.graph().nodes[0].id.clone();
        app.app.canvas.open_node_menu(&mut mixer, &id, viewport.center());
    }
    app.settle(3);
    assert!(matches!(app.app.canvas.menu, Some((canvas::Menu::Node(..), _))), "the node menu opened: {:?}", menu(&app));
    app.secondary_click(Pos2::new(viewport.left() + 10.0, viewport.bottom() - 10.0));
    assert_eq!(menu(&app), None, "the right-click closed the node menu and opened nothing");
}

#[test]
fn settings_and_add_close_when_clicked_again() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_settings();
    let settings = app.rect_of(Id::unique("settings")).expect("Settings is drawn").center();
    app.click(settings);
    assert!(!app.app.settings_open, "a second click on Settings closes it");
    app.settle(4);
    assert!(!app.app.settings_open, "and it stays closed");
    let add = app.rect_of(Id::unique("tool-add")).expect("Add is drawn").center();
    app.click(add);
    assert!(matches!(app.app.canvas.menu, Some((canvas::Menu::Add(_), _))), "Add opened");
    app.click(add);
    assert!(app.app.canvas.menu.is_none(), "a second click on Add closes the node library");
    app.settle(4);
    assert!(app.app.canvas.menu.is_none(), "and it stays closed");
}

/// The dialog windows keep their own rules: the unsaved-changes choice
/// cannot be clicked away; About, Credits and Audio load can.
#[test]
fn dialogs_keep_their_own_outside_click_rules() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    let outside = Pos2::new(60.0, 400.0);
    app.open_dialog(Dialog::QuitFailed);
    app.click(outside);
    assert!(matches!(app.app.overlay, Overlay::Quit(_)), "the quit recovery choice stays");
    app.close_dialog();
    app.open_dialog(Dialog::About);
    app.click(outside);
    assert!(!app.dialog_open(), "About closes");
    app.open_dialog(Dialog::Credits);
    app.click(outside);
    assert!(matches!(app.app.overlay, Overlay::About(_)), "Credits returns to About");
    app.open_dialog(Dialog::ProcessingLoad);
    app.click(outside);
    assert!(!app.dialog_open(), "Audio load closes");
}

/// Choosing a shape in the EQ band menu's Shape submenu applies it and
/// closes the whole context menu, not just the submenu.
#[test]
fn choosing_an_eq_band_shape_closes_the_context_menu() {
    let mut snapshot = workspace_of(&["eq"]);
    snapshot.configuration.graph.nodes[0].eq_bands = vinemix_model::config::default_eq_bands();
    let mut app = AppHarness::with_workspace(1600.0, 1100.0, 1.0, snapshot, Vec::new());
    app.harness.enable_accessibility();
    app.settle(3);
    let plot = app.rect_of_named("Equalizer plot").expect("the EQ plot is in the accessibility tree");
    app.click(Pos2::new(plot.left() + 30.0, plot.top() + 30.0));
    app.key(Key::Insert);
    app.settle(2);
    let added = app.app.link.state().graph().nodes[0].eq_bands.len() - 1;
    // The new band sits at 1 kHz and 0 dB (`band_to_point`).
    let s = app.zoom();
    let bounds = crate::ui::eq::plot_bounds(plot.size() / s);
    let across = (1000.0_f32 / 20.0).ln() / 1000.0_f32.ln();
    let band = plot.min + Vec2::new(bounds.left() + across * bounds.width(), bounds.center().y) * s;
    app.secondary_click(band);
    assert!(app.harness.find_text("Disable band").is_some(), "the band's menu opened");
    // The submenu's rows are painted last, above the node.
    let last = |app: &AppHarness, needle: &str| app.harness.text_runs(needle).last().map(|(rect, _)| *rect).unwrap_or_else(|| panic!("{needle} is painted"));
    app.hover(last(&app, "Shape").center());
    app.click(last(&app, "Notch").center());
    assert_eq!(app.app.link.state().graph().nodes[0].eq_bands[added].band_type, "notch");
    app.settle(3);
    assert!(!egui::Popup::is_any_open(&app.harness.ctx), "the context menu closed with its submenu");
    assert!(app.harness.find_text("Disable band").is_none());
}

// ----- 0.6.3: Find node follows the keyboard -------------------------------

/// Up and Down move through a long result list and keep the selected row
/// inside the list's visible area.
#[test]
fn find_node_keeps_the_keyboard_selection_in_view() {
    let mut snapshot = workspace_of(&[]);
    let nodes: Vec<_> = (0..30)
        .map(|index| {
            let mut node = crate::graph::new_node("gain", 40.0 + 400.0 * f64::from(index % 6), 40.0 + 300.0 * f64::from(index / 6));
            node.id = format!("row-{index:02}");
            node.name = format!("Search row {index:02}");
            node
        })
        .collect();
    snapshot.status.nodes = nodes.iter().map(|node| vinemix_model::status::NodeStatus { id: node.id.clone(), channels: 2, ..Default::default() }).collect();
    snapshot.configuration.graph.nodes = nodes;
    let mut app = AppHarness::with_workspace(1280.0, 800.0, 1.0, snapshot, Vec::new());
    app.open_dialog(Dialog::Search);
    let field = app.rect_of(Id::unique("find-node").with("field")).expect("the search field is drawn");
    // The row's text, not the node's title on the canvas behind.
    let in_view = |app: &AppHarness, name: &str| {
        let (text, clip) = app.harness.text_runs(name).into_iter().find(|(_, clip)| clip.top() >= field.bottom()).unwrap_or_else(|| panic!("{name} is listed"));
        clip.expand(0.5).contains_rect(text)
    };
    assert!(in_view(&app, "Search row 00"), "the first row starts selected and in view");
    assert!(!in_view(&app, "Search row 29"), "the list is longer than its window");
    for _ in 0..29 {
        app.key(Key::ArrowDown);
    }
    app.settle(30);
    assert!(in_view(&app, "Search row 29"), "Down scrolled the last row into view");
    assert!(!in_view(&app, "Search row 00"));
    for _ in 0..29 {
        app.key(Key::ArrowUp);
    }
    app.settle(30);
    assert!(in_view(&app, "Search row 00"), "Up scrolled back to the first row");
}

// ----- 0.6.3: Settings and Help searches from the keyboard -----------------

/// Enter on a matching setting moves the keyboard to it and changes nothing;
/// the next Enter uses it.
#[test]
fn enter_in_the_settings_search_goes_to_a_setting_without_changing_it() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    let minimap = |app: &AppHarness| app.app.link.state().show_minimap();
    let before = minimap(&app);
    app.open_settings();
    app.type_text("show minimap");
    app.key(Key::Enter);
    app.settle(2);
    assert!(app.app.settings_open, "the menu stays open");
    assert_eq!(minimap(&app), before, "a search never flips a switch");
    app.key(Key::Enter);
    app.settle(2);
    assert_ne!(minimap(&app), before, "the setting has the keyboard now");
}

/// Quit is found like any other row, and Enter only goes to it.
#[test]
fn enter_in_the_settings_search_does_not_quit() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_settings();
    app.type_text("quit vinemix");
    app.key(Key::Enter);
    app.settle(3);
    assert!(app.app.settings_open && !app.dialog_open());
}

#[test]
fn holding_enter_in_the_settings_search_does_not_use_the_setting() {
    use eframe::egui::{Event, Modifiers};
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    let minimap = |app: &AppHarness| app.app.link.state().show_minimap();
    let before = minimap(&app);
    app.open_settings();
    app.type_text("show minimap");
    let enter = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    for _ in 0..4 {
        app.harness.event(enter(true));
        app.frame();
        assert_eq!(minimap(&app), before);
    }
    app.harness.event(enter(false));
    app.frame();
    app.key(Key::Enter);
    app.settle(2);
    assert_ne!(minimap(&app), before, "a second press uses it");
}

/// Escape takes back a value that is being typed before it closes Help.
#[test]
fn escape_in_a_practice_value_keeps_help_open() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_dialog(Dialog::Help("dials"));
    app.settle(3);
    let entry = app.rect_of(Id::unique(("help-dial", 0usize)).with("entry")).expect("the practice value is shown");
    app.click(entry.center());
    app.type_text("7.77");
    assert!(app.harness.find_text("7.77").is_some(), "a new value is being typed");
    app.key(Key::Escape);
    app.settle(2);
    assert!(app.dialog_open(), "the first Escape only cancels the value");
    assert!(app.harness.find_text("7.77").is_none());
    app.key(Key::Escape);
    app.settle(2);
    assert!(!app.dialog_open());
}

/// The text that lets Ctrl+V reach the canvas is not the user's: a field
/// takes what is on the Windows clipboard, or nothing.
#[test]
fn a_field_pastes_the_windows_clipboard() {
    use eframe::egui::Event;
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_settings();
    app.settle(2);
    for (clipboard, query) in [(None, ""), (Some("minimap"), "minimap")] {
        let mut events = vec![Event::Paste(crate::ui::canvas::CLIPBOARD_TEXT.into())];
        paste_text_from(&mut events, || clipboard.map(str::to_owned));
        for event in events {
            app.harness.event(event);
        }
        app.settle(2);
        assert_eq!(app.app.settings_search.query, query);
    }
}

/// The harness has no active window, so nothing here reaches the clipboard.
#[test]
fn text_copied_from_a_label_goes_to_windows_but_the_node_marker_does_not() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.harness.ctx.copy_text(crate::ui::canvas::CLIPBOARD_TEXT.into());
    app.frame();
    assert_eq!(app.app.copied_text.take(), None);

    app.app.overlay = Overlay::Credits(0);
    app.settle(3);
    let line = app.harness.text_rect("MIT License").expect("the license is shown");
    for _ in 0..2 {
        app.harness.press(line.center());
        app.frame();
        app.harness.release(line.center());
        app.frame();
    }
    app.harness.event(egui::Event::Copy);
    app.frame();
    let copied = app.app.copied_text.take().expect("the selected text is copied");
    assert!(!copied.trim().is_empty() && crate::ui::about::notice_text("LICENSE").unwrap().contains(copied.trim()), "{copied}");
}

/// Setting a minimum also resizes the window, which would pull a maximized
/// one off the edges of its screen.
#[test]
fn a_maximized_window_gets_its_minimum_size_once_it_is_restored() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.app.minimum_sent = None;
    let ctx = egui::Context::default();
    let mut sent = |maximized: bool| {
        let mut input = egui::RawInput::default();
        input.viewports.entry(egui::ViewportId::ROOT).or_default().maximized = Some(maximized);
        let mut output = ctx.run_ui(input, |ui| app.app.apply_minimum_size(ui.ctx()));
        output.textures_delta.clear();
        output.viewport_output[&egui::ViewportId::ROOT].commands.iter().any(|c| matches!(c, egui::ViewportCommand::MinInnerSize(_)))
    };
    assert!(!sent(true) && !sent(true));
    assert!(sent(false));
    assert!(!sent(false), "once");
}

/// With only instructions matching, Enter opens the highlighted ones: the
/// first until Up and Down move the highlight.
#[test]
fn enter_in_the_settings_search_opens_the_highlighted_instructions() {
    let results = crate::ui::help::search("eq band");
    for steps in [0, 2] {
        let mut app = AppHarness::new(1280.0, 800.0, 1.0);
        app.open_settings();
        app.type_text("eq band");
        for _ in 0..steps {
            app.key(Key::ArrowDown);
        }
        app.key(Key::Enter);
        app.settle(4);
        assert!(!app.app.settings_open && app.dialog_open(), "Help replaced the menu");
        assert!(app.harness.find_text(results[steps].description).is_some(), "{} is open after {steps} steps", results[steps].title);
    }
}

#[test]
fn enter_without_a_match_keeps_the_settings_search_ready() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_settings();
    app.type_text("zzzz");
    app.key(Key::Enter);
    app.settle(2);
    app.type_text("z");
    assert!(app.app.settings_open);
    assert_eq!(app.app.settings_search.query, "zzzzz", "typing continues in the field");
}

#[test]
fn one_click_opens_a_settings_search_result() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_settings();
    app.type_text("hysteresis");
    let result = crate::ui::help::search("hysteresis")[0];
    app.click(text_run(&app, result.title).center());
    app.settle(2);
    assert!(!app.app.settings_open && app.dialog_open(), "one click opened Help");
    assert!(app.harness.find_text(result.description).is_some());
}

/// However short the window, Settings ends inside it and Quit VineMix is in
/// view below a list that scrolls.
#[test]
fn quit_stays_in_view_at_the_bottom_of_settings() {
    use eframe::egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};
    for (width, height) in [(900.0, 580.0), (680.0, 420.0), (608.0, 312.0)] {
        let mut app = AppHarness::new(width, height, 1.0);
        app.open_settings();
        let menu = app.settings_menu();
        let edge = theme::space::S;
        assert!(menu.bottom() <= height - edge + 0.5 && menu.left() >= 0.0 && menu.right() <= width + 0.5, "{width}x{height}: {menu:?} is inside the window");
        // Whether a row's label is painted and not cut off by the list.
        let in_view = |app: &AppHarness, label: &str| app.harness.text_runs(label).into_iter().any(|(text, clip)| menu.contains_rect(text) && clip.expand(0.5).contains_rect(text));
        assert!(in_view(&app, "Quit VineMix"), "{width}x{height}: Quit is in view at once");
        assert!(!in_view(&app, "About VineMix"), "{width}x{height}: the list is longer than its room");
        let quit = text_run(&app, "Quit VineMix");
        app.harness.move_to(Pos2::new(menu.center().x, menu.top() + 90.0));
        app.frame();
        app.harness.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: Vec2::new(0.0, -2000.0), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE });
        app.settle(40);
        assert!(in_view(&app, "About VineMix"), "{width}x{height}: the list scrolls to its end");
        assert_eq!(text_run(&app, "Quit VineMix"), quit, "{width}x{height}: Quit does not move");
    }
}

/// The Help filter follows the same keys as every other search.
#[test]
fn the_help_filter_opens_the_highlighted_control() {
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_dialog(Dialog::Help("controls"));
    let help = app.rect_of(Id::unique("help-surface")).expect("Help is shown");
    let field = app.rect_of(Id::unique("help-filter")).expect("the filter is drawn");
    assert!(field.right() <= help.right() - theme::space::XL + 0.5, "the filter leaves the scrollbar its own room: {field:?} in {help:?}");
    app.click(field.center());
    app.type_text("clipboard");
    let description = |id: &str| crate::ui::help::ENTRIES.iter().find(|entry| entry.id == id).expect("the entry exists").description;
    app.key(Key::Enter);
    app.settle(2);
    assert!(app.harness.find_text(description("copy-nodes")).is_some(), "the first match opened");
    app.key(Key::ArrowDown);
    app.key(Key::Enter);
    app.settle(2);
    assert!(app.harness.find_text(description("cut-nodes")).is_some(), "Down moved to the next match");
    assert!(app.harness.find_text(description("copy-nodes")).is_none(), "one set of instructions is open");
    assert!(app.dialog_open());
}

// ----- 0.6.3: light, dark and system ----------------------------------------

/// The three Color mode buttons change the whole window at once and leave
/// Settings open.
#[test]
fn the_color_mode_is_chosen_with_three_buttons_in_settings() {
    use crate::appearance::ColorMode;
    let mode = |app: &AppHarness| app.app.link.state().color_mode();
    let segment = |index: usize| super::widgets::segment_id(Id::unique(("menu-segments", "Color mode")), index);
    let mut app = AppHarness::new(1280.0, 800.0, 1.0);
    app.open_settings();
    app.type_text("dark");
    app.settle(4);
    for (index, expected) in ColorMode::ALL.into_iter().enumerate() {
        let button = app.rect_of(segment(index)).expect("the search finds Color mode");
        app.click(button.center());
        assert_eq!(mode(&app), expected);
        assert_eq!(theme::palette().is_light, expected.is_light(), "the window changes at once");
        assert!(app.app.settings_open, "Settings stays open for another look");
    }
    let widths = [0, 1, 2].map(|index| app.rect_of(segment(index)).unwrap().width().round());
    assert!(widths.iter().all(|width| *width == widths[0]), "{widths:?}");
    app.key(Key::Escape);
    app.key(Key::Escape);
    assert!(!app.app.settings_open);

    // From the keyboard: the search goes to the one in use, an arrow moves
    // along the buttons and Enter picks.
    app.open_settings();
    app.type_text("color mode");
    app.key(Key::Enter);
    app.settle(2);
    assert_eq!(app.harness.ctx.memory(|m| m.focused()), Some(segment(2)));
    app.key(Key::ArrowLeft);
    app.settle(2);
    assert_eq!(mode(&app), ColorMode::System, "moving along them changes nothing");
    app.key(Key::Enter);
    app.settle(2);
    assert_eq!(mode(&app), ColorMode::Dark);
    assert!(app.app.settings_open);
}
