//! Find node: a search box, the matching nodes, and Close / Go to node.
//! Shared by the workspace overlay and the Help lesson.

use eframe::egui::{self, Id, Pos2, Rect, Sense, Ui, Vec2};
use vinemix_model::config::AudioGraph;

use super::theme::{self, Weight};
use super::widgets::{self, ButtonStyle, Tip as _};
use crate::graph::search;

#[derive(Debug, Default)]
pub struct NodeSearchState {
    pub query: String,
    selected: Option<String>,
    focus: bool,
    /// Bring the selected row into view when it is next drawn: set when the
    /// keyboard, opening or filtering moves the selection.
    scroll_to_selected: bool,
    results: Vec<search::Result>,
}

impl NodeSearchState {
    pub fn begin(&mut self) {
        self.query.clear();
        self.selected = None;
        self.focus = true;
        self.scroll_to_selected = true;
        self.results.clear();
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.selected = None;
        self.focus = true;
        self.scroll_to_selected = true;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    Choose(String),
    Close,
}

/// Placement of the Close / Go to node buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buttons {
    /// The standalone window: a right-aligned footer, Close last.
    Dialog,
    /// The Help lesson: left-aligned, Close reads "Clear search".
    Lesson,
}

/// Draws the view in `rect` (the window margin included when `heading`).
pub fn show(ui: &mut Ui, id: Id, rect: Rect, state: &mut NodeSearchState, graph: &AudioGraph, heading: bool, buttons: Buttons) -> Outcome {
    let mut outcome = Outcome::None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let ui = &mut child;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let inner = if heading { rect.shrink(super::dialog::MARGIN) } else { rect };
    let mut y = inner.top();
    if heading {
        let title = ui.painter().text(Pos2::new(inner.left(), y), egui::Align2::LEFT_TOP, "Find node", theme::font(theme::font_size::TITLE, Weight::SemiBold), theme::text());
        y = title.bottom() + theme::space::M;
    }
    // Search box.
    let field_id = id.with("field");
    let steps = widgets::take_row_steps(ui, field_id);
    let field = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), theme::CONTROL));
    let response = widgets::search_field(ui, field, field_id, &mut state.query, "Name, type, device or app").tip("Name, type, device or app");
    let entered = widgets::search_entered(ui, &response);
    if std::mem::take(&mut state.focus) {
        response.request_focus();
    }
    y = field.bottom() + theme::space::S;

    // Typing starts again at the best match; otherwise the selection stays
    // while its node is listed.
    if response.changed() {
        state.selected = None;
        state.scroll_to_selected = true;
    }
    let matches = search::matches(graph, &state.query);
    if matches != state.results {
        state.results = matches;
        // Filtering moved or replaced the selected row.
        state.scroll_to_selected = true;
    }
    let mut selected_index = state.selected.as_ref().and_then(|id| state.results.iter().position(|r| &r.id == id));
    if steps != 0 {
        selected_index = Some(widgets::stepped_row(selected_index.unwrap_or(0), steps, state.results.len()));
        state.scroll_to_selected = true;
    }
    state.selected = state.results.get(selected_index.unwrap_or(0)).map(|r| r.id.clone());
    if entered {
        if let Some(id) = state.selected.clone() {
            outcome = Outcome::Choose(id);
        }
    }

    let footer_height = match buttons {
        Buttons::Dialog => super::dialog::MARGIN + theme::CONTROL,
        Buttons::Lesson => theme::space::S + theme::CONTROL_SMALL,
    };
    let list = Rect::from_min_max(Pos2::new(inner.left(), y), Pos2::new(inner.right(), inner.bottom() - footer_height));
    if state.results.is_empty() {
        let text = if graph.nodes.is_empty() { "No nodes in this workspace." } else { "No matching nodes." };
        let area = Rect::from_min_max(list.min + Vec2::splat(theme::space::S), list.max - Vec2::new(theme::space::S, 0.0));
        widgets::text_wrapped(ui.painter(), area, text, theme::font(theme::font_size::BODY, Weight::Regular), theme::muted(), egui::Align::Min);
    } else {
        let mut list_ui = ui.new_child(egui::UiBuilder::new().max_rect(list));
        egui::ScrollArea::vertical().id_salt(id.with("results")).auto_shrink([false, false]).show(&mut list_ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for result in &state.results {
                let width = ui.available_width();
                // The names line up with the text in the search box.
                let padding = Vec2::new(theme::space::S, theme::space::XS);
                let text_width = (width - 2.0 * padding.x).max(40.0);
                let name = ui.fonts_mut(|f| f.layout(result.name.clone(), theme::font(theme::font_size::BODY, Weight::Medium), theme::text(), text_width));
                let detail = ui.fonts_mut(|f| f.layout(result.detail.clone(), theme::font(theme::font_size::CAPTION, Weight::Regular), theme::muted(), text_width));
                let detail_top = padding.y + name.size().y + 1.0;
                let height = detail_top + detail.size().y + padding.y;
                let (row, row_response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
                let selected = state.selected.as_deref() == Some(result.id.as_str());
                let painter = ui.painter();
                if row_response.hovered() {
                    painter.rect_filled(row, theme::RADIUS_CONTROL, theme::button_hover());
                } else if selected {
                    painter.rect_filled(row, theme::RADIUS_CONTROL, theme::button_face());
                }
                if selected {
                    widgets::selection_bar(painter, row);
                }
                painter.galley(row.min + padding, name, theme::text());
                painter.galley(row.min + Vec2::new(padding.x, detail_top), detail, theme::muted());
                if row_response.clicked() {
                    state.selected = Some(result.id.clone());
                }
                if row_response.double_clicked() {
                    outcome = Outcome::Choose(result.id.clone());
                }
                if selected && std::mem::take(&mut state.scroll_to_selected) {
                    ui.scroll_to_rect(row, None);
                }
            }
        });
    }

    // Buttons.
    let has_selection = state.selected.is_some();
    let (close, go) = match buttons {
        Buttons::Dialog => {
            // The window footer: Go to node, then Close at the right.
            let footer = Rect::from_min_max(Pos2::new(inner.left(), inner.bottom() - theme::CONTROL), inner.max);
            let mut row = ui.new_child(egui::UiBuilder::new().max_rect(footer).layout(egui::Layout::right_to_left(egui::Align::Center)));
            row.spacing_mut().item_spacing = Vec2::new(theme::space::S, 0.0);
            let close = super::dialog::button_with_id(&mut row, id.with("close"), "Close", "Close", super::dialog::Variant::Secondary, true).tip("Close node search");
            let go = super::dialog::button_with_id(&mut row, id.with("go"), "Go to node", "Go to node", super::dialog::Variant::Primary, has_selection);
            (close, go)
        }
        Buttons::Lesson => {
            let button_top = inner.bottom() - theme::CONTROL_SMALL;
            let close_rect = Rect::from_min_size(Pos2::new(inner.left(), button_top), Vec2::new(104.0, theme::CONTROL_SMALL));
            let go_rect = Rect::from_min_size(Pos2::new(close_rect.right() + theme::space::S, button_top), Vec2::new(92.0, theme::CONTROL_SMALL));
            let text = theme::font_size::BODY;
            let close = widgets::button(ui, id.with("close"), close_rect, "Clear search", ButtonStyle::toolbar(text), true, 1.0).tip("Clear practice search");
            (close, widgets::button(ui, id.with("go"), go_rect, "Go to node", ButtonStyle::toolbar_primary(text), has_selection, 1.0))
        }
    };
    if close.clicked() {
        outcome = Outcome::Close;
    }
    if go.tip("Select the highlighted node.").clicked() {
        if let Some(id) = state.selected.clone() {
            outcome = Outcome::Choose(id);
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use eframe::egui::Key;

    use super::super::test_support::Harness;
    use super::*;

    fn graph() -> AudioGraph {
        let nodes = [("voice", "gain", "Voice level"), ("music", "gain", "Music level"), ("echo", "echo", "Voice echo")]
            .map(|(id, kind, name)| {
                let mut node = crate::graph::new_node(kind, 0.0, 0.0);
                node.id = id.into();
                node.name = name.into();
                node
            })
            .to_vec();
        AudioGraph { nodes, ..Default::default() }
    }

    fn search_id() -> Id {
        Id::unique("test-find-node")
    }

    fn frame(harness: &mut Harness, state: &mut NodeSearchState, graph: &AudioGraph) -> Outcome {
        let rect = Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(580.0, 460.0));
        harness.frame(|ui| show(ui, search_id(), rect, state, graph, true, Buttons::Dialog))
    }

    fn opened(graph: &AudioGraph) -> (Harness, NodeSearchState) {
        let mut harness = Harness::new();
        let mut state = NodeSearchState::default();
        state.begin();
        for _ in 0..2 {
            assert_eq!(frame(&mut harness, &mut state, graph), Outcome::None);
        }
        (harness, state)
    }

    fn has_keyboard(harness: &Harness) -> bool {
        harness.ctx.memory(|m| m.has_focus(search_id().with("field")))
    }

    /// Enter chooses the highlighted node: the first one until Up and Down
    /// move the highlight. The field keeps the keyboard throughout.
    #[test]
    fn enter_chooses_the_highlighted_node() {
        let graph = graph();
        let (mut harness, mut state) = opened(&graph);
        harness.key(Key::Enter);
        assert_eq!(frame(&mut harness, &mut state, &graph), Outcome::Choose("voice".into()));
        assert!(has_keyboard(&harness), "a search that stays open keeps the keyboard");
        harness.key(Key::ArrowDown);
        frame(&mut harness, &mut state, &graph);
        harness.key(Key::Enter);
        assert_eq!(frame(&mut harness, &mut state, &graph), Outcome::Choose("music".into()));
        assert_eq!(frame(&mut harness, &mut state, &graph), Outcome::None, "one press chooses once");
    }

    #[test]
    fn typing_highlights_the_first_match_again() {
        let graph = graph();
        let (mut harness, mut state) = opened(&graph);
        for _ in 0..5 {
            harness.key(Key::ArrowDown);
        }
        frame(&mut harness, &mut state, &graph);
        assert_eq!(state.selected.as_deref(), Some("echo"), "Down stops at the last node");
        harness.text("voice");
        frame(&mut harness, &mut state, &graph);
        assert_eq!(state.selected.as_deref(), Some("voice"));
        harness.text(" nothing");
        frame(&mut harness, &mut state, &graph);
        harness.key(Key::Enter);
        assert_eq!(frame(&mut harness, &mut state, &graph), Outcome::None, "no match, nothing to choose");
        assert!(has_keyboard(&harness));
    }
}
