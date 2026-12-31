//! The Settings menu with its search: typing filters the real rows and lists
//! matching control instructions; nothing runs until a row or result is
//! chosen.

use eframe::egui::{self, Id, Key, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use super::App;
use crate::appearance::ColorMode;
use crate::ui::help;
use crate::ui::theme::{self, Weight};
use crate::ui::widgets::{self, Tip as _};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Find,
    Activity,
    Sound,
    Retry,
    Restart,
    Updates,
    Help,
    WhatsNew,
    About,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pref {
    RightPan,
    Minimap,
    Reduced,
    Notifications,
    Disabled,
    Disconnected,
    Advanced,
    Startup,
    AutoUpdates,
}

enum Row {
    Command { label: &'static str, gesture: &'static str, tip: &'static str, help: &'static str, enabled: bool, act: Act },
    Check { label: &'static str, tip: &'static str, help: &'static str, enabled: bool, pref: Pref },
    Sub { label: &'static str, tip: &'static str, help: &'static str, children: Vec<Row> },
    /// The interface size, with smaller and larger steps.
    Size { label: &'static str, tip: &'static str, help: &'static str },
    /// Light, dark or as Windows is.
    Mode { label: &'static str, tip: &'static str, help: &'static str },
    /// A group heading; hidden while searching.
    Heading(&'static str),
}

/// The next offered size above (`step > 0`) or below the current one.
fn next_interface_size(current: f32, step: i32) -> Option<f32> {
    use crate::mixer::INTERFACE_SIZES;
    if step > 0 {
        INTERFACE_SIZES.iter().copied().find(|&size| size > current + 0.001)
    } else {
        INTERFACE_SIZES.iter().rev().copied().find(|&size| size < current - 0.001)
    }
}

/// Extra search words for some rows, including the names they used to have.
fn aliases(label: &str) -> &'static str {
    match label {
        "Right-click drag to pan" => "canvas navigation mouse panning",
        "Show minimap" => "canvas overview navigation zoom map panning",
        "Interface size" => "zoom scale text size bigger smaller larger display magnify",
        "Color mode" => "theme appearance light dark system night day bright black white colour windows",
        "Reduce animation" => "reduce meter animation motion accessibility meters",
        "Audio device visibility" => "filters hidden inputs outputs",
        "Start VineMix when I sign in" => "startup windows login launch automatic",
        "Windows sound settings" => "audio hardware system devices",
        "Retry assigned devices" => "reconnect refresh recovery devices",
        "Restart audio engine" => "restart service reconnect recovery",
        _ => "",
    }
}

/// Lower-case with combining marks removed, so accents never hide a match.
fn normalize(value: &str) -> String {
    value.chars().filter(|c| !('\u{0300}'..='\u{036F}').contains(c)).flat_map(char::to_lowercase).collect()
}

const ACTIVITY_HELP: &str = "Recent workspace edits and messages from this session.";
const VISIBILITY_HELP: &str = "Choose which extra audio devices appear in the input and output lists. Your assigned device always remains visible. These preferences do not change Windows devices or audio routing.";
const RESTART_HELP: &str = "Briefly interrupts audio, then reconnects your existing routes. Your workspace stays open.";
const WHATS_NEW_HELP: &str = "Read the bundled release highlights.";
const QUIT_HELP: &str = "Save your workspace and stop audio.";

/// The scrolling part of the menu, in order.
fn rows(can_edit: bool, can_restart: bool) -> Vec<Row> {
    use Row::{Check, Command, Heading, Mode, Size, Sub};
    vec![
        Heading("Workspace"),
        Command { label: "Find node…", gesture: "Ctrl+F", tip: "Find a node by name, type, device or app.", help: "", enabled: true, act: Act::Find },
        Command { label: "Activity", gesture: "", tip: ACTIVITY_HELP, help: ACTIVITY_HELP, enabled: true, act: Act::Activity },
        Check {
            label: "Right-click drag to pan",
            tip: "Right-click drag to pan\nEnables right-button canvas panning",
            help: "Right-drag empty canvas to pan; release without dragging for its menu.",
            enabled: true,
            pref: Pref::RightPan,
        },
        Check {
            label: "Show action notifications",
            tip: "Show action notifications\nShow brief messages after workspace actions.",
            help: "Show brief messages after workspace actions.",
            enabled: true,
            pref: Pref::Notifications,
        },
        Heading("Audio devices"),
        Sub {
            label: "Audio device visibility",
            tip: "Audio device visibility\nChooses which extra devices appear in device lists. Routing is not changed.",
            help: VISIBILITY_HELP,
            children: vec![
                Check {
                    label: "Show disabled devices",
                    tip: "Show disabled devices\nLists devices disabled in Windows. They must be enabled there before use.",
                    help: "Show disabled Windows devices. Enable them in Windows sound settings before using them. This only changes list visibility.",
                    enabled: true,
                    pref: Pref::Disabled,
                },
                Check {
                    label: "Show disconnected or missing devices",
                    tip: "Show disconnected or missing devices\nLists unplugged or missing devices. Nothing is reconnected or rerouted.",
                    help: "Show unplugged or missing devices. This does not reconnect devices or change audio routing.",
                    enabled: true,
                    pref: Pref::Disconnected,
                },
                Check {
                    label: "Show advanced inputs and outputs",
                    tip: "Show advanced inputs and outputs\nLists line-level, telephone and S/PDIF or digital passthrough devices.",
                    help: "Show line-level inputs, telephone endpoints, and S/PDIF or digital passthrough devices. Ordinary and streamed microphones, speakers, headphones and HDMI outputs remain visible; unclassified active devices also remain visible. Availability controls still apply.",
                    enabled: true,
                    pref: Pref::Advanced,
                },
            ],
        },
        Command { label: "Windows sound settings", gesture: "", tip: "Open the Windows audio device settings.", help: "", enabled: true, act: Act::Sound },
        Command {
            label: "Retry assigned devices",
            gesture: "",
            tip: "Reconnect the audio devices already assigned to your nodes.",
            help: "",
            enabled: can_edit,
            act: Act::Retry,
        },
        Command { label: "Restart audio engine", gesture: "", tip: "Restart audio engine\nBriefly interrupts audio, then reconnects your routes.", help: RESTART_HELP, enabled: can_restart, act: Act::Restart },
        Heading("Appearance"),
        Mode {
            label: "Color mode",
            tip: "Color mode\nLight, Dark, or System to match Windows.",
            help: "Choose Light or Dark, or System to change with Windows. A Windows contrast theme replaces both.",
        },
        Size {
            label: "Interface size",
            tip: "Interface size\nScales text, buttons and menus. Canvas zoom is separate.",
            help: "Make text, buttons and menus larger or smaller. Canvas zoom is separate and uses Ctrl+Plus, Ctrl+Minus and Ctrl+0.",
        },
        Check {
            label: "Show minimap",
            tip: "Show minimap\nShows the canvas overview in the bottom-right corner.",
            help: "Show the canvas overview in the bottom-right corner. Click it to center the view or drag to pan.",
            enabled: true,
            pref: Pref::Minimap,
        },
        Check {
            label: "Reduce animation",
            tip: "Reduce animation\nMeters update in steps. The layout lock, footer bars and node warnings stay still.",
            help: "Meters update four times a second. The layout lock, footer bars, node warnings and startup screen change without moving or fading.",
            enabled: true,
            pref: Pref::Reduced,
        },
        Heading("App"),
        Check {
            label: "Start VineMix when I sign in",
            tip: "Start VineMix when I sign in\nAutomatically start the mixer when you sign in to Windows.",
            help: "Automatically start the mixer when you sign in to Windows.",
            enabled: can_edit,
            pref: Pref::Startup,
        },
        Command {
            label: "Check for updates",
            gesture: "",
            tip: "Check GitHub for a newer verified VineMix release.",
            help: "Check for a newer version. Installation only starts after you choose Restart to update; audio briefly stops then.",
            enabled: true,
            act: Act::Updates,
        },
        Check {
            label: "Automatically download updates",
            tip: super::super::updates::automatic_help(),
            help: "Check at startup and download verified updates in the background. Choose Restart to update in the header when you can pause audio.",
            enabled: super::super::updates::automatic_available(),
            pref: Pref::AutoUpdates,
        },
        Heading("Help"),
        Command {
            label: "Help & shortcuts",
            gesture: "F1",
            tip: "Keyboard shortcuts and silent control practice.",
            help: "Open shortcuts and practice controls. Escape first cancels an active example, then closes Help.",
            enabled: true,
            act: Act::Help,
        },
        Command { label: "What's new?", gesture: "", tip: WHATS_NEW_HELP, help: WHATS_NEW_HELP, enabled: true, act: Act::WhatsNew },
        Command { label: "About VineMix", gesture: "", tip: "Version, update status, credits and licenses.", help: "", enabled: true, act: Act::About },
    ]
}

/// The row that stays below the scrolling list.
fn quit_row() -> Row {
    Row::Command { label: "Quit VineMix", gesture: "", tip: "Quit VineMix\nSave your workspace and stop audio.", help: QUIT_HELP, enabled: true, act: Act::Quit }
}

/// Whether `row` itself, rather than a child of it, matches every term.
fn matches_itself(row: &Row, terms: &[String], parent_matches: bool) -> bool {
    let (label, tip, help) = match row {
        Row::Command { label, tip, help, .. } | Row::Check { label, tip, help, .. } | Row::Size { label, tip, help } | Row::Mode { label, tip, help } | Row::Sub { label, tip, help, .. } => (*label, *tip, *help),
        Row::Heading(_) => return false,
    };
    if parent_matches {
        return true;
    }
    let text = normalize(&[label, help, tip, aliases(label)].join(" "));
    terms.iter().all(|t| text.contains(t.as_str()))
}

/// Whether `row` (or, for a submenu, any child) matches every term.
fn visible(row: &Row, terms: &[String], parent_matches: bool) -> bool {
    if terms.is_empty() {
        return true;
    }
    let own = matches_itself(row, terms, parent_matches);
    own || matches!(row, Row::Sub { children, .. } if children.iter().any(|r| visible(r, terms, own)))
}

/// Whether the search highlight stops at a group's own row: one listed only
/// for a matching child is passed over for that child.
fn group_is_stop(group: &Row, terms: &[String], parent_matches: bool, expanded: bool) -> bool {
    !expanded || matches_itself(group, terms, parent_matches)
}

/// How many of `rows` the search highlight can stop at, counted in the order
/// `App::draw_rows` draws them.
fn stops(rows: &[Row], terms: &[String], parent_matches: bool, expanded: bool) -> usize {
    rows.iter()
        .filter(|row| visible(row, terms, parent_matches))
        .map(|row| match row {
            Row::Heading(_) => 0,
            Row::Sub { children, .. } => {
                let inside = if expanded { stops(children, terms, matches_itself(row, terms, parent_matches), expanded) } else { 0 };
                usize::from(group_is_stop(row, terms, parent_matches, expanded)) + inside
            }
            Row::Command { .. } | Row::Check { .. } | Row::Size { .. } | Row::Mode { .. } => 1,
        })
        .sum()
}

/// The search highlight while the rows are drawn. Enter moves the keyboard
/// focus to a highlighted setting rather than using it, so a search can
/// never flip a switch or quit unseen.
#[derive(Debug, Default)]
struct Highlight {
    /// The highlighted row, counted from the first match.
    selected: Option<usize>,
    /// Rows counted so far.
    drawn: usize,
    enter: bool,
    /// The highlight moved: scroll the list to it.
    reveal: bool,
}

impl Highlight {
    /// Draws one row the highlight can stop at. `control` is what Enter
    /// focuses, if the row can be used.
    fn row<R>(&mut self, ui: &mut Ui, control: Option<Id>, draw: impl FnOnce(&mut Ui) -> R) -> R {
        let selected = self.selected == Some(self.drawn);
        self.drawn += 1;
        if !selected {
            return draw(ui);
        }
        let top = ui.cursor().top();
        let background = ui.painter().add(egui::Shape::Noop);
        let result = draw(ui);
        let across = ui.max_rect();
        let rect = Rect::from_min_max(Pos2::new(across.left(), top), Pos2::new(across.right(), ui.cursor().top()));
        ui.painter().set(background, egui::Shape::rect_filled(rect, theme::RADIUS_CONTROL, theme::button_face()));
        widgets::selection_bar(ui.painter(), rect);
        if self.reveal {
            ui.scroll_to_rect(rect, None);
        }
        if self.enter && let Some(id) = control {
            ui.memory_mut(|m| m.request_focus(id));
        }
        result
    }
}

/// Persistent search state for one opening of the menu.
#[derive(Debug, Default)]
pub(super) struct SettingsSearch {
    pub query: String,
    /// The highlighted match once Up or Down has moved it off the first.
    selected: Option<usize>,
    focus: bool,
    visibility_expanded: bool,
}

impl SettingsSearch {
    pub fn reset(&mut self) {
        self.query.clear();
        self.selected = None;
        self.focus = true;
        self.visibility_expanded = false;
    }
}

/// The Quit footer: a separator and one row.
const FOOTER_HEIGHT: f32 = widgets::MENU_SEPARATOR + widgets::MENU_ROW;
/// The menu frame's padding and outline on one side.
const FRAME_EDGE: f32 = theme::space::XXS + 1.0;

/// Keeps the scrollbar drawn whenever the list is cut off. The default one
/// only appears under the pointer, so a cut list looked complete.
fn solid_scrollbar(ui: &mut Ui) {
    let style = ui.style_mut();
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    let widgets = &mut style.visuals.widgets;
    widgets.inactive.bg_fill = theme::border_strong();
    widgets.hovered.bg_fill = theme::muted();
    widgets.active.bg_fill = theme::muted();
}

/// Why the setting above is unavailable, in line with its label.
fn row_note(ui: &mut Ui, text: &str) {
    let margin = egui::Margin { left: 28, right: theme::space::M as i8, top: 0, bottom: theme::space::S as i8 };
    egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(text).font(theme::font(theme::font_size::CAPTION, Weight::Regular)).color(theme::muted())).wrap());
    });
}

impl App {
    fn pref(&self, pref: Pref) -> bool {
        let mixer = self.link.state();
        match pref {
            Pref::RightPan => mixer.right_click_drag_to_pan(),
            Pref::Minimap => mixer.show_minimap(),
            Pref::Reduced => mixer.reduced_animation(),
            Pref::Notifications => mixer.show_action_notifications(),
            Pref::Disabled => mixer.device_visibility().disabled,
            Pref::Disconnected => mixer.device_visibility().disconnected,
            Pref::Advanced => mixer.device_visibility().advanced,
            Pref::Startup => mixer.start_at_login(),
            Pref::AutoUpdates => mixer.automatically_download_updates(),
        }
    }

    fn set_pref(&mut self, pref: Pref, value: bool) {
        let mut mixer = self.link.state();
        match pref {
            Pref::RightPan => mixer.set_right_click_drag_to_pan(value),
            Pref::Minimap => mixer.set_show_minimap(value),
            Pref::Reduced => mixer.set_reduced_animation(value),
            Pref::Notifications => {
                mixer.set_show_action_notifications(value);
                drop(mixer);
                if !value {
                    self.canvas.dismiss_unless_error();
                }
            }
            Pref::Disabled | Pref::Disconnected | Pref::Advanced => {
                let mut visibility = mixer.device_visibility();
                match pref {
                    Pref::Disabled => visibility.disabled = value,
                    Pref::Disconnected => visibility.disconnected = value,
                    _ => visibility.advanced = value,
                }
                mixer.set_device_visibility(visibility);
            }
            Pref::Startup => mixer.set_start_at_login(value),
            Pref::AutoUpdates => {
                self.updates.set_automatic_downloads(&mut mixer, value);
            }
        }
    }

    /// Draws `rows`; returns the chosen command, if any.
    fn draw_rows(&mut self, ui: &mut Ui, rows: &[Row], terms: &[String], parent_matches: bool, highlight: &mut Highlight) -> Option<Act> {
        let mut chosen = None;
        for row in rows {
            if !visible(row, terms, parent_matches) {
                continue;
            }
            match row {
                Row::Heading(label) => widgets::menu_heading(ui, label),
                Row::Command { label, gesture, tip, enabled, act, .. } => {
                    let pending = (*act == Act::Updates).then(|| self.updates.available_version()).flatten();
                    let (label, color) = match &pending {
                        Some(version) => (format!("Update available · {version}"), Some(theme::accent())),
                        None => ((*label).to_owned(), (*act == Act::Quit).then_some(theme::mute())),
                    };
                    let control = enabled.then(|| ui.next_auto_id());
                    if highlight.row(ui, control, |ui| widgets::menu_item_styled(ui, &label, gesture, *enabled, tip, color, None)) {
                        chosen = Some(*act);
                    }
                }
                Row::Check { label, tip, enabled, pref, .. } => {
                    let mut value = self.pref(*pref);
                    let control = enabled.then(|| ui.next_auto_id());
                    if highlight.row(ui, control, |ui| widgets::menu_check(ui, &mut value, label, *enabled, tip)) {
                        self.set_pref(*pref, value);
                    }
                    if *pref == Pref::AutoUpdates && !*enabled {
                        row_note(ui, tip);
                    }
                }
                Row::Size { label, tip, .. } => {
                    let ctx = ui.ctx().clone();
                    let current = ctx.zoom_factor();
                    let value = format!("{:.0}%", current * 100.0);
                    let smaller = next_interface_size(current, -1).is_some();
                    let larger = next_interface_size(current, 1).is_some();
                    // The step button that still has somewhere to go.
                    let control = Id::unique(("menu-stepper", *label, if larger { 1_i32 } else { -1_i32 }));
                    let step = highlight.row(ui, Some(control), |ui| widgets::menu_stepper(ui, label, &value, "100%", smaller, larger, tip));
                    if let Some(size) = next_interface_size(current, step).filter(|_| step != 0) {
                        // Saved in ui.json with the other workspace preferences.
                        self.link.state().set_interface_size(size);
                        ctx.set_zoom_factor(size);
                    }
                }
                Row::Mode { label, tip, .. } => {
                    let current = self.link.state().color_mode();
                    let choices = ColorMode::ALL.map(ColorMode::label);
                    let selected = ColorMode::ALL.iter().position(|mode| *mode == current).unwrap_or_default();
                    let id = Id::unique(("menu-segments", *label));
                    let control = widgets::segment_id(id, selected);
                    let picked = highlight.row(ui, Some(control), |ui| widgets::menu_segments(ui, id, label, selected, &choices, tip));
                    if let Some(&mode) = picked.and_then(|index| ColorMode::ALL.get(index)) {
                        self.link.state().set_color_mode(mode);
                        theme::choose(ui.ctx(), mode);
                    }
                    if crate::appearance::contrast().is_some() {
                        row_note(ui, "A Windows contrast theme is on, so VineMix uses its colors.");
                    }
                }
                Row::Sub { label, tip, children, .. } => {
                    let own = matches_itself(row, terms, parent_matches);
                    let control = Some(ui.next_auto_id());
                    let stop = group_is_stop(row, terms, parent_matches, self.settings_search.visibility_expanded);
                    let expanded = &mut self.settings_search.visibility_expanded;
                    if stop {
                        highlight.row(ui, control, |ui| widgets::menu_disclosure(ui, label, tip, expanded));
                    } else {
                        widgets::menu_disclosure(ui, label, tip, expanded);
                    }
                    if self.settings_search.visibility_expanded {
                        // The nested rows sit behind a rule on their left.
                        let group = egui::Frame::new().inner_margin(egui::Margin { left: theme::space::L as i8, right: theme::space::XS as i8, top: theme::space::XXS as i8, bottom: theme::space::XXS as i8 });
                        let shown = group.show(ui, |ui| self.draw_rows(ui, children, terms, own, highlight));
                        let rule = shown.response.rect;
                        ui.painter().rect_filled(Rect::from_min_max(Pos2::new(rule.left() + 14.0, rule.top() + 4.0), Pos2::new(rule.left() + 15.0, rule.bottom() - 4.0)), 0.0, theme::border_strong());
                        if let Some(act) = shown.inner {
                            chosen = Some(act);
                        }
                    }
                }
            }
        }
        chosen
    }

    pub(super) fn settings_menu(&mut self, ui: &mut Ui, anchor: Rect) {
        let ctx = ui.ctx().clone();
        // Enter in the search moves the keyboard to a setting. The same press,
        // held a little longer, must not go on to use it.
        ctx.input_mut(|i| i.events.retain(|event| !matches!(event, egui::Event::Key { key: Key::Enter, pressed: true, repeat: true, .. })));
        let (can_edit, can_restart) = {
            let mixer = self.link.state();
            (mixer.can_edit(), mixer.can_restart_engine())
        };
        let all = rows(can_edit, can_restart);
        let quit = quit_row();
        let mut chosen: Option<Act> = None;
        let mut open_entry: Option<&'static str> = None;
        let mut escape_handled = false;
        let bottom = ctx.content_rect().bottom() - theme::space::S;
        let area = egui::Area::new(Id::unique("settings-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(anchor.right() - 380.0, anchor.bottom()))
            .constrain(true)
            .show(&ctx, |ui| {
                // The area remembers the size of its last contents. After a
                // search with few results that is a short menu, and a scroll
                // area can only use the room its parent offers: without this
                // the full list came back inside a two-row viewport. Offer
                // the whole space below the title bar on every frame; the
                // menu still sizes itself to its contents.
                let room = (bottom - anchor.bottom()).max(120.0);
                ui.set_max_height(room);
                widgets::menu_frame().show(ui, |ui| {
                    widgets::menu_body(ui, 376.0);
                    ui.set_max_width(376.0);
                    ui.set_max_height(room - 2.0 * FRAME_EDGE);
                    let field_id = Id::unique("settings-search");
                    let steps = widgets::take_row_steps(ui, field_id);
                    let query_before = self.settings_search.query.clone();
                    let edge = theme::space::S as i8;
                    let field = egui::Frame::new().inner_margin(egui::Margin { left: edge, right: edge, top: edge, bottom: theme::space::XS as i8 }).show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::CONTROL), Sense::hover());
                        widgets::search_field(ui, rect, field_id, &mut self.settings_search.query, "Search settings and help").tip_described(
                            "Search settings and help\nFinds a setting or the instructions for a control.",
                            "Finds a setting or the instructions for a control. Try zoom, devices or dials. Up and Down move the highlight. Enter goes to the highlighted setting, or opens the highlighted instructions. Escape clears your search.",
                        )
                    });
                    let search = field.inner;
                    let refocus = std::mem::take(&mut self.settings_search.focus);
                    if refocus {
                        search.request_focus();
                    }
                    if search.has_focus() {
                        // Escape with a query clears the query (below). egui
                        // otherwise takes focus away on Escape before this
                        // code runs, and the menu closed instead.
                        let escape = !self.settings_search.query.is_empty();
                        ui.memory_mut(|m| {
                            m.set_focus_lock_filter(search.id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape });
                        });
                    }
                    let query_changed = self.settings_search.query != query_before;
                    if query_changed {
                        self.settings_search.selected = None;
                        self.settings_search.visibility_expanded = !self.settings_search.query.trim().is_empty();
                    }
                    widgets::menu_separator(ui);
                    let query = self.settings_search.query.trim().to_owned();
                    let terms: Vec<String> = normalize(&query).split_whitespace().map(str::to_owned).collect();
                    let searching = !terms.is_empty();
                    let matches = if searching { help::search(&query) } else { Vec::new() };
                    let settings = if searching { stops(&all, &terms, false, self.settings_search.visibility_expanded) } else { 0 };
                    let quit_matches = searching && visible(&quit, &terms, false);
                    let mut highlight = Highlight::default();
                    if let Some(last) = (settings + matches.len() + usize::from(quit_matches)).checked_sub(1) {
                        // A setting comes before instructions, and Quit is
                        // drawn below them.
                        let first = if settings == 0 && quit_matches { last } else { 0 };
                        let mut selected = self.settings_search.selected.unwrap_or(first).min(last);
                        if steps != 0 {
                            selected = widgets::stepped_row(selected, steps, last + 1);
                            self.settings_search.selected = Some(selected);
                            highlight.reveal = true;
                        }
                        highlight.selected = Some(selected);
                    }
                    if widgets::search_entered(ui, &search) {
                        highlight.enter = true;
                        highlight.reveal = true;
                        open_entry = highlight.selected.and_then(|s| s.checked_sub(settings)).and_then(|s| matches.get(s)).map(|e| e.id);
                    }
                    if search.has_focus() && ui.input(|i| i.key_pressed(Key::Escape)) && !self.settings_search.query.is_empty() {
                        self.settings_search.query.clear();
                        self.settings_search.selected = None;
                        self.settings_search.visibility_expanded = false;
                        self.settings_search.focus = true;
                        escape_handled = true;
                    }
                    // What is left of the offered room after the search field
                    // and before the Quit row, which never scrolls away.
                    let list_room = (bottom - FRAME_EDGE - FOOTER_HEIGHT - ui.cursor().top()).max(0.0);
                    ui.scope(|ui| {
                        solid_scrollbar(ui);
                        let mut list = egui::ScrollArea::vertical().max_height(list_room);
                        if refocus || query_changed {
                            list = list.vertical_scroll_offset(0.0);
                        }
                        list.show(ui, |ui| {
                            chosen = self.draw_rows(ui, &all, &terms, false, &mut highlight);
                            if settings > 0 && !matches.is_empty() {
                                widgets::menu_separator(ui);
                            }
                            if searching && settings == 0 && !quit_matches && matches.is_empty() {
                                egui::Frame::new().inner_margin(egui::Margin::symmetric(theme::space::M as i8, theme::space::S as i8)).show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new("No matching settings or controls. Try zoom, devices or dials.")
                                                .font(theme::font(theme::font_size::BODY, Weight::Regular))
                                                .color(theme::muted()),
                                        )
                                        .wrap(),
                                    );
                                });
                            }
                            if !matches.is_empty() && let Some(entry) = search_results(ui, &matches, &mut highlight) {
                                open_entry = Some(entry);
                            }
                        });
                    });
                    widgets::menu_separator(ui);
                    // Outside the list, so there is nothing to scroll.
                    highlight.reveal = false;
                    if !quit_matches {
                        highlight.selected = None;
                    }
                    chosen = chosen.or(self.draw_rows(ui, std::slice::from_ref(&quit), &[], false, &mut highlight));
                });
            });
        // A press on Settings itself closes the menu too: the menu catcher
        // takes that press, so the button does not reopen it.
        let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
        let escape = !escape_handled && ctx.input(|i| i.key_pressed(Key::Escape));
        if chosen.is_some() || open_entry.is_some() || outside || escape {
            self.settings_open = false;
        }
        if let Some(entry) = open_entry {
            self.open_help(Some(entry));
        }
        if let Some(act) = chosen {
            self.run(&ctx, act);
        }
    }

    fn run(&mut self, ctx: &egui::Context, act: Act) {
        match act {
            Act::Find => self.run_action(ctx, "find"),
            Act::Activity => self.run_action(ctx, "activity"),
            Act::Sound => {
                let _ = crate::platform::shell_open("ms-settings:sound");
            }
            Act::Retry => self.run_action(ctx, "retry"),
            Act::Restart => self.run_action(ctx, "restart"),
            Act::Updates => self.run_action(ctx, "updates"),
            Act::Help => self.open_help(None),
            Act::WhatsNew => self.run_action(ctx, "whatsnew"),
            Act::About => self.run_action(ctx, "about"),
            Act::Quit => self.run_action(ctx, "quit"),
        }
    }
}

/// The matching Help entries under their own heading; returns the one
/// clicked.
fn search_results(ui: &mut Ui, matches: &[&'static help::Entry], highlight: &mut Highlight) -> Option<&'static str> {
    use theme::{font_size, space};
    let mut open = None;
    egui::Frame::new().inner_margin(egui::Margin::symmetric(space::S as i8, space::XS as i8)).show(ui, |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(space::S as i8, space::XS as i8)).show(ui, |ui| {
            ui.label(egui::RichText::new("Controls & shortcuts").font(theme::font(font_size::CAPTION, Weight::SemiBold)).color(theme::muted()));
        });
        for &entry in matches {
            if highlight.row(ui, None, |ui| search_result(ui, entry)) {
                open = Some(entry.id);
            }
        }
    });
    open
}

/// One Help entry: its title and keys over its instructions. Returns true
/// when clicked.
fn search_result(ui: &mut Ui, entry: &'static help::Entry) -> bool {
    use theme::{font_size, space};
    let width = ui.available_width();
    let text_width = width - 2.0 * space::S;
    let keys = ui.fonts_mut(|f| f.layout_no_wrap(entry.keys.to_owned(), theme::font(font_size::MONO, Weight::Mono), theme::muted()));
    let title_width = (text_width - keys.size().x - space::S).max(60.0);
    let title = ui.fonts_mut(|f| f.layout(entry.title.to_owned(), theme::font(font_size::BODY, Weight::Medium), theme::text(), title_width));
    let description = ui.fonts_mut(|f| f.layout(entry.description.to_owned(), theme::font(font_size::CAPTION, Weight::Regular), theme::muted(), text_width));
    let title_height = title.size().y.max(keys.size().y + 1.0);
    let height = space::S + title_height + space::XXS + description.size().y + space::S;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::MenuItem, true, entry.title));
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, theme::RADIUS_CONTROL, theme::button_hover());
    }
    let text = rect.shrink(space::S);
    painter.galley(Pos2::new(text.right() - keys.size().x, text.top() + 1.0), keys, theme::muted());
    painter.galley(text.min, title, theme::text());
    painter.galley(Pos2::new(text.left(), text.top() + title_height + space::XXS), description, theme::muted());
    if response.has_focus() {
        painter.rect_stroke(rect, theme::RADIUS_CONTROL, Stroke::new(1.0, theme::focus()), egui::StrokeKind::Inside);
    }
    response.clicked()
}
