//! The canvas drawn headlessly with its real input: what a click, a key or
//! a menu does to the workspace.

use eframe::egui::Event;
use vinemix_model::config::Configuration;

use super::*;
use crate::graph::catalog;
use crate::ui::test_support::Harness;

const MENU: &str = "vinemix-canvas-menu";

struct Stage {
    harness: Harness,
    canvas: Canvas,
    mixer: MixerState,
}

impl Stage {
    /// A workspace at 100% with its origin in the window's corner.
    fn new(nodes: Vec<GraphNode>, edges: Vec<GraphEdge>) -> Self {
        let configuration =
            Configuration { version: 2, revision: 1, graph: AudioGraph { nodes, edges, pan_x: 0.0, pan_y: 0.0, zoom: 1.0 }, ..Default::default() };
        let snapshot = crate::protocol::Snapshot { settings_state: "loaded".into(), configuration, settings_path: "x".into(), ..Default::default() };
        let mut mixer = MixerState::new(true);
        mixer.accept(snapshot, false).unwrap();
        mixer.needs_initial_frame = false;
        let mut stage = Self { harness: Harness::sized(1600.0, 1000.0), canvas: Canvas::default(), mixer };
        stage.settle(2);
        stage
    }

    fn frame_after(&mut self, seconds: f64) {
        let Self { harness, canvas, mixer } = self;
        let rect = harness.screen();
        harness.frame_after(seconds, |ui| canvas.show(ui, rect, mixer));
    }

    fn settle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame_after(1.0 / 60.0);
        }
    }

    fn click(&mut self, at: Pos2) {
        self.harness.move_to(at);
        self.settle(1);
        self.harness.press(at);
        self.settle(1);
        self.harness.release(at);
        self.settle(1);
    }

    fn key(&mut self, modifiers: Modifiers, key: Key) {
        self.harness.set_modifiers(modifiers).key(key).set_modifiers(Modifiers::NONE);
        self.settle(1);
    }

    fn select(&mut self, ids: &[&str]) {
        let ids: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
        self.canvas.set_selection(&self.mixer, &ids, true, false);
    }

    fn node(&self, name: &str) -> &GraphNode {
        self.mixer.graph().nodes.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("no node named {name}"))
    }

    fn kinds(&self) -> Vec<&str> {
        self.mixer.graph().nodes.iter().map(|n| n.kind.as_str()).collect()
    }

    fn open_library(&mut self) {
        self.canvas.open_add_menu(&mut self.mixer, Pos2::new(100.0, 100.0), Pos2::new(404.0, 296.0));
        self.settle(3);
    }

    fn type_text(&mut self, text: &str) {
        self.harness.text(text);
        self.settle(2);
    }

    fn menu_rect(&self) -> Rect {
        self.harness.area_rect(egui::Id::unique(MENU)).expect("a canvas menu is shown")
    }
}

fn node(id: &str, kind: &str, x: f64, y: f64) -> GraphNode {
    let mut node = graph::new_node(kind, x, y);
    node.id = id.into();
    node.name = id.into();
    node
}

fn on_grid(node: &GraphNode) -> bool {
    node.x % f64::from(GRID_SNAP) == 0.0 && node.y % f64::from(GRID_SNAP) == 0.0
}

/// A chain of two nodes that leads to a third.
fn chain() -> Stage {
    Stage::new(
        vec![node("Mic", "microphone", 20.0, 20.0), node("Tone", "tone", 400.0, 20.0), node("Speakers", "output", 820.0, 20.0)],
        vec![GraphEdge::audio("first", "Mic", "Tone"), GraphEdge::audio("second", "Tone", "Speakers")],
    )
}

#[test]
fn a_minimap_click_centers_the_clicked_point() {
    let mut stage = Stage::new(vec![node("a", "mix", 0.0, 0.0), node("b", "mix", 2400.0, 1400.0)], Vec::new());
    let map = stage.harness.ctx.read_response(egui::Id::unique("vinemix-minimap")).expect("the minimap is shown").rect;
    let mut inside_view = 0;
    for (x, y) in [(0.2, 0.25), (0.3, 0.2), (0.5, 0.5), (0.8, 0.75), (0.75, 0.7)] {
        let at = map.min + map.size() * Vec2::new(x, y);
        stage.harness.move_to(at);
        stage.settle(1);
        stage.harness.press(at);
        stage.settle(1);
        let Gesture::Minimap { projection, grab, .. } = stage.canvas.gesture.clone() else { panic!("the minimap took the press") };
        inside_view += usize::from(grab != Vec2::ZERO);
        stage.harness.release(at);
        stage.settle(2);
        let clicked = projection.to_world((at - map.min).to_pos2());
        let center = stage.canvas.camera().to_world(stage.canvas.viewport().center());
        assert!(center.distance(clicked) < 1.5, "clicked {clicked:?}, centered {center:?}");
    }
    assert!(inside_view > 0, "at least one click was inside the outlined view, where the press alone does not move it");
}

#[test]
fn the_hovered_cable_is_the_one_a_click_selects() {
    // Two crossing cables; the second is the nearer one, the first is within
    // reach as well.
    let nodes = vec![node("Upper left", "mix", 20.0, 0.0), node("Lower left", "mix", 20.0, 345.0), node("Upper right", "mix", 640.0, 0.0), node("Lower right", "mix", 640.0, 345.0)];
    let edges = vec![GraphEdge::audio("falling", "Upper left", "Lower right"), GraphEdge::audio("rising", "Lower left", "Upper right")];
    let mut stage = Stage::new(nodes, edges);
    stage.mixer.set_show_minimap(false);
    stage.settle(1);
    let line = |id: &str| {
        let edge = stage.mixer.graph().edges.iter().find(|e| e.id == id).unwrap();
        stage.canvas.cable_points(&stage.mixer, edge).unwrap()
    };
    let (falling, rising) = (line("falling"), line("rising"));
    let near = rising
        .windows(2)
        .flat_map(|pair| (0..20).map(move |step| (pair[0], pair[1], f64::from(step) / 20.0)))
        .map(|(a, b, t)| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
        .find(|point| (2.0..6.0).contains(&editing::distance_to_polyline(&falling, *point)))
        .expect("the cables pass close to each other");
    let at = stage.canvas.camera().to_screen(from_point(near));

    stage.harness.move_to(at);
    stage.settle(3);
    stage.frame_after(0.6);
    stage.settle(2);
    let edges = stage.mixer.graph().edges.clone();
    let help = |edge: &GraphEdge| connection_help(stage.mixer.graph(), edge);
    assert!(stage.harness.find_text(&help(&edges[1])).is_some(), "help for the nearest cable: {:?}", stage.harness.painted_text());
    assert!(stage.harness.find_text(&help(&edges[0])).is_none());

    stage.click(at);
    assert_eq!(stage.canvas.selected_edge.as_deref(), Some("rising"));
}

#[test]
fn moved_and_added_nodes_land_on_the_grid() {
    let mut stage = Stage::new(vec![node("a", "mix", 103.0, 97.0), node("b", "mix", 511.0, 97.0)], Vec::new());
    stage.select(&["a", "b"]);
    let start = Pos2::new(150.0, 110.0);
    stage.canvas.begin_node_move(&mut stage.mixer, "a", start, false, true, false);
    stage.canvas.update_node_move(&stage.mixer, start + Vec2::new(24.0, 31.0));
    stage.canvas.finish_node_move(&mut stage.mixer, false);
    let (a, b) = (stage.node("a").clone(), stage.node("b").clone());
    assert_eq!((a.x, a.y), (130.0, 130.0), "the held node lands on the grid");
    assert_eq!((b.x - a.x, b.y - a.y), (408.0, 0.0), "the others keep their distance to it");

    let id = stage.canvas.spawn(&mut stage.mixer, "mix", Pos2::new(123.4, 57.0)).expect("added");
    let added = stage.mixer.graph().nodes.iter().find(|n| n.id == id).unwrap();
    assert_eq!((added.x, added.y), (120.0, 60.0));

    stage.select(&["a"]);
    stage.key(Modifiers::NONE, Key::ArrowRight);
    stage.settle(2);
    assert_eq!(stage.node("a").x, 140.0, "an arrow key moves by one step of the grid");
    assert_eq!(GRID_DOTS % GRID_SNAP, 0.0, "every dot is a place to land on");
}

#[test]
fn ctrl_d_duplicates_the_selection_in_one_step() {
    let mut stage = chain();
    let original = stage.mixer.graph().nodes.clone();
    stage.mixer.edit(|w| w.config.graph.nodes.iter_mut().for_each(|n| n.muted = false));
    stage.select(&["Tone", "Speakers"]);
    let steps = stage.mixer.history.entries().len();
    stage.key(Modifiers::CTRL, Key::D);

    let graph = stage.mixer.graph().clone();
    assert_eq!((graph.nodes.len(), graph.edges.len()), (5, 3), "the connection between the copies, not the one from outside");
    let (tone, speakers) = (stage.node("Tone copy").clone(), stage.node("Speakers copy").clone());
    assert!(graph.edges.iter().any(|e| e.from == tone.id && e.to == speakers.id));
    assert!(speakers.muted && !stage.node("Speakers").muted, "only the copied output starts muted");
    assert!(!tone.muted);
    assert_eq!(stage.canvas.selected, [tone.id.clone(), speakers.id.clone()]);
    assert_eq!((speakers.x - tone.x, speakers.y - tone.y), (420.0, 0.0));
    assert!(on_grid(&tone));
    stage.settle(1);
    let bounds = |id: &str| stage.canvas.node_bounds(graph.nodes.iter().find(|n| n.id == id).unwrap()).unwrap();
    for copy in [&tone, &speakers] {
        assert!(original.iter().all(|n| !bounds(&n.id).intersects(bounds(&copy.id))), "there was room next to the originals");
    }

    assert_eq!(stage.mixer.history.entries().len(), steps + 1);
    assert!(stage.mixer.undo());
    assert_eq!((stage.mixer.graph().nodes.len(), stage.mixer.graph().edges.len()), (3, 2));
}

#[test]
fn repeated_duplicates_get_their_own_names_and_places() {
    let mut stage = Stage::new(vec![node("Mic", "microphone", 48.0, 200.0)], Vec::new());
    for _ in 0..6 {
        stage.select(&["Mic"]);
        assert!(stage.canvas.duplicate_selection(&mut stage.mixer));
        stage.settle(1);
    }
    let nodes = &stage.mixer.graph().nodes;
    assert!(["Mic copy", "Mic copy 2", "Mic copy 6"].iter().all(|name| nodes.iter().any(|n| n.name == *name)));
    let places: HashSet<(i64, i64)> = nodes.iter().map(|n| (n.x as i64, n.y as i64)).collect();
    assert_eq!(places.len(), nodes.len(), "no copy hides another node: {places:?}");
    assert!(nodes.iter().skip(1).all(on_grid));
}

#[test]
fn a_locked_or_full_workspace_refuses_duplicates() {
    let mut stage = chain();
    stage.select(&["Tone"]);
    stage.mixer.set_layout_locked(true);
    stage.key(Modifiers::CTRL, Key::D);
    stage.harness.event(Event::Cut);
    stage.settle(1);
    assert_eq!(stage.mixer.graph().nodes.len(), 3);
    assert_eq!(stage.canvas.last_message(), LAYOUT_LOCKED_MESSAGE);

    let nodes = (0..graph::MAXIMUM_NODES).map(|i| node(&format!("n{i}"), "mix", 400.0 * i as f64, 0.0)).collect();
    let mut stage = Stage::new(nodes, Vec::new());
    stage.select(&["n0"]);
    stage.key(Modifiers::CTRL, Key::D);
    assert_eq!(stage.mixer.graph().nodes.len(), graph::MAXIMUM_NODES);
    assert!(stage.canvas.last_message().contains("limit of 32 nodes"), "{}", stage.canvas.last_message());
}

#[test]
fn cut_takes_the_nodes_of_a_selected_group_in_one_step() {
    let mut stage = chain();
    stage.select(&["Tone", "Speakers"]);
    stage.canvas.create_frame_from_selection(&mut stage.mixer).expect("grouped");
    assert!(stage.canvas.selected_frame().is_some());
    let steps = stage.mixer.history.entries().len();
    stage.canvas.remove_cut_nodes(&mut stage.mixer);
    assert_eq!(stage.kinds(), ["microphone"]);
    assert!(stage.mixer.graph().edges.is_empty() && stage.mixer.frames().is_empty());
    assert_eq!(stage.mixer.history.entries().len(), steps + 1);
    assert_eq!(stage.canvas.last_message(), "Cut 2 nodes. Paste adds them back.");
}

/// The window layer sends these instead of Ctrl+C and Ctrl+X.
#[test]
fn copy_and_cut_commands_reach_the_canvas() {
    let mut stage = chain();
    stage.harness.event(Event::Copy);
    stage.settle(1);
    assert_eq!(stage.canvas.last_message(), "Select one or more nodes to copy.");
    stage.harness.event(Event::Cut);
    stage.settle(1);
    assert_eq!(stage.canvas.last_message(), "Select one or more nodes to cut.");
}

/// The window layer repeats Cut and Paste for as long as the key is down,
/// without marking them as repeats.
#[test]
fn a_held_cut_or_paste_key_acts_once() {
    let mut stage = chain();
    for (command, key) in [(Event::Cut, Key::X), (Event::Paste(CLIPBOARD_TEXT.into()), Key::V)] {
        let release = Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::CTRL };
        let acts = |stage: &mut Stage, event: Event| {
            stage.canvas.set_message(&stage.mixer, "nothing yet", false);
            stage.harness.event(event);
            stage.settle(1);
            stage.canvas.last_message() != "nothing yet"
        };
        // With nothing selected, and whatever the clipboard holds, each
        // command that is carried out leaves a message.
        stage.mixer.set_layout_locked(key == Key::V);
        assert!(acts(&mut stage, command.clone()), "{key:?}");
        assert!(!acts(&mut stage, command.clone()), "{key:?} is still down");
        acts(&mut stage, release);
        assert!(acts(&mut stage, command.clone()), "{key:?} was pressed again");
        stage.harness.event(Event::WindowFocused(false));
        stage.settle(1);
        assert!(acts(&mut stage, command), "a release another window received does not disable {key:?}");
    }
}

#[test]
fn typing_keeps_the_canvas_shortcuts_out() {
    let mut stage = chain();
    stage.select(&["Tone"]);
    stage.open_library();
    let before = stage.canvas.last_message().to_owned();
    stage.key(Modifiers::CTRL, Key::D);
    stage.harness.event(Event::Cut);
    stage.harness.event(Event::Paste("tone".into()));
    stage.settle(1);
    assert_eq!(stage.mixer.graph().nodes.len(), 3);
    assert_eq!(stage.canvas.last_message(), before);
}

#[test]
fn enter_adds_the_highlighted_search_result() {
    let mut stage = chain();
    stage.open_library();
    stage.type_text("equal");
    stage.key(Modifiers::NONE, Key::Enter);
    assert_eq!(stage.kinds().last(), Some(&"eq"));
    assert!(!stage.canvas.menu_open(), "adding closes the library");
    assert_eq!(stage.harness.ctx.memory(|m| m.focused()), None, "the canvas has the keyboard again");

    // Down moves the highlight; typing puts it back on the first result.
    let results = catalog::search("e");
    stage.open_library();
    stage.type_text("e");
    stage.key(Modifiers::NONE, Key::ArrowDown);
    stage.key(Modifiers::NONE, Key::ArrowDown);
    stage.key(Modifiers::NONE, Key::ArrowUp);
    stage.key(Modifiers::NONE, Key::Enter);
    assert_eq!(stage.kinds().last(), Some(&results[1]));

    stage.open_library();
    stage.type_text("e");
    stage.key(Modifiers::NONE, Key::ArrowDown);
    stage.type_text("q");
    stage.key(Modifiers::NONE, Key::Enter);
    assert_eq!(stage.kinds().last(), Some(&catalog::search("eq")[0]));
}

#[test]
fn enter_keeps_the_library_open_when_nothing_can_be_added() {
    let nodes = (0..graph::MAXIMUM_NODES).map(|i| node(&format!("n{i}"), "mix", 400.0 * i as f64, 0.0)).collect();
    let mut stage = Stage::new(nodes, Vec::new());
    stage.open_library();
    stage.type_text("equal");
    stage.key(Modifiers::NONE, Key::Enter);
    stage.type_text("i");
    assert_eq!(stage.mixer.graph().nodes.len(), graph::MAXIMUM_NODES);
    assert!(stage.canvas.menu_open());
    assert_eq!(stage.canvas.add_search, "equali", "the search still has the keyboard");
}

#[test]
fn canvas_menus_keep_a_margin_from_the_window_edge() {
    let mut stage = chain();
    let bounds = stage.harness.screen().shrink(theme::space::S).expand(0.5);
    let corner = stage.harness.screen().max - Vec2::splat(2.0);
    for menu in [Menu::Canvas(Pos2::ZERO), Menu::Node("Tone".into(), Pos2::ZERO), Menu::Edge("first".into()), Menu::Add(Pos2::ZERO), Menu::History] {
        stage.canvas.menu = Some((menu.clone(), corner));
        stage.canvas.menu_opened = true;
        stage.settle(3);
        let shown = stage.menu_rect();
        assert!(bounds.contains_rect(shown), "{menu:?}: {shown:?}");
        stage.canvas.close_menu();
        stage.settle(1);
    }
}

#[test]
fn the_activity_list_is_as_wide_as_its_text() {
    let mut stage = chain();
    stage.canvas.last_message.clear();
    stage.canvas.open_history(Pos2::new(100.0, 40.0));
    stage.settle(3);
    let empty = stage.menu_rect().width();
    assert!((220.0..260.0).contains(&empty), "{empty}");

    stage.canvas.last_message = "A longer message than the list is wide wraps instead of making the list wider than it may be. ".repeat(3);
    stage.settle(3);
    let long = stage.menu_rect().width();
    assert!(long > empty && long <= 436.0 + 8.0, "{long}");
}

#[test]
fn a_migrated_workspace_has_no_overlapping_nodes() {
    let graph = graph::from_legacy(&Configuration::default());
    let stage = Stage::new(graph.nodes, graph.edges);
    let nodes = &stage.mixer.graph().nodes;
    for (index, first) in nodes.iter().enumerate() {
        for second in &nodes[index + 1..] {
            let (a, b) = (stage.canvas.node_bounds(first).unwrap(), stage.canvas.node_bounds(second).unwrap());
            assert!(!a.intersects(b), "{} covers {}", first.name, second.name);
        }
    }
}

#[test]
fn grid_dots_cover_whole_pixels() {
    for pixels_per_point in [0.8, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
        let pixels = frame::grid_dot(pixels_per_point) * pixels_per_point;
        assert!(pixels > 0.99 && (pixels - pixels.round()).abs() < 1e-3, "{pixels} pixels at {pixels_per_point}");
    }
}
