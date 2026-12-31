//! The modal window shell shared by About, Credits,
//! Updates, What's new, Audio load and Quit, and the frame Help and Find
//! node draw with: the workspace is dimmed, the window has the panel fill, a
//! strong 1 px edge, surface corners and a shadow, a 24 px margin, a 20 pt
//! title and a footer of right-aligned buttons with Close last (rightmost),
//! as in Windows dialogs. A click on the workspace or Escape dismisses the
//! window (when allowed) and the click is consumed. Content windows size to
//! their content; Credits and What's new have a fixed height with a
//! scrolling body.

use eframe::egui::{self, text::LayoutJob, Color32, Id, Key, Pos2, Rect, Sense, Stroke, TextFormat, Ui, UiBuilder, Vec2};

use super::theme::{self, font_size, space, Weight};
use super::widgets::{self, ButtonStyle, Tip as _};

/// Margin inside the window.
pub const MARGIN: f32 = space::XL;
/// Footer row height: one button.
pub const FOOTER: f32 = theme::CONTROL;
/// Window widths: About, Updates, Audio load and Quit.
pub const SMALL: f32 = 480.0;
/// What's new.
pub const MEDIUM: f32 = 600.0;
/// Credits and licenses.
pub const LARGE: f32 = 720.0;

#[derive(Clone, Copy, Debug)]
pub struct Spec<'a> {
    pub id: &'a str,
    pub width: f32,
    /// A fixed window height (Credits, What's new); `None` sizes to content.
    pub height: Option<f32>,
    /// Whether Close, Escape and workspace clicks may dismiss the window.
    pub can_close: bool,
    /// Whether the window has the footer with Close.
    pub footer: bool,
}

impl<'a> Spec<'a> {
    /// A window with a Close footer.
    pub fn new(id: &'a str, width: f32) -> Self {
        Self { id, width, height: None, can_close: true, footer: true }
    }
}

/// Dims everything below the title bar. `area` stops short of the window's
/// edges, where the light window would be left as a bright frame.
pub fn paint_scrim(ui: &Ui, area: Rect) {
    let screen = ui.ctx().content_rect();
    ui.painter().rect_filled(Rect::from_min_max(Pos2::new(screen.left(), area.top()), screen.max), 0.0, theme::scrim());
}

/// Paints the window surface: its shadow, the panel and its edge.
pub fn paint_surface(painter: &egui::Painter, rect: Rect) {
    painter.add(theme::dialog_shadow().as_shape(rect, theme::RADIUS_SURFACE));
    painter.rect(rect, theme::RADIUS_SURFACE, theme::panel(), Stroke::new(1.0, theme::border_strong()), egui::StrokeKind::Inside);
}

/// Shows the window over `area`, which it dims. `content` receives a
/// top-down UI without item spacing; for a fixed-height window its max rect
/// ends above the footer. `actions` receives a right-to-left UI for the
/// footer buttons left of Close, in reverse visual order (the primary
/// action first). Returns true when the window was dismissed.
pub fn show(ui: &mut Ui, area: Rect, spec: Spec<'_>, content: impl FnOnce(&mut Ui), actions: impl FnOnce(&mut Ui)) -> bool {
    let ctx = ui.ctx().clone();
    let key = Id::unique(("vinemix-dialog-height", spec.id));
    let measured = ctx.data(|d| d.get_temp::<f32>(key));
    let width = spec.width.min(area.width() - 16.0).max(1.0);
    let height = spec.height.or(measured).unwrap_or(240.0).min(area.height() - 16.0).max(1.0);
    let ppp = ctx.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let min = area.center() - Vec2::new(width, height) / 2.0;
    let rect = Rect::from_min_size(Pos2::new(snap(min.x), snap(min.y)), Vec2::new(width, height));

    // Owner clicks dismiss and are consumed (registered first, so the window's
    // own widgets above it win their hit tests).
    let owner = ui.interact(area, Id::unique(("vinemix-dialog-owner", spec.id)), Sense::click());
    let outside = owner.clicked() && owner.interact_pointer_pos().is_some_and(|p| !rect.contains(p));
    // The window surface swallows clicks that miss its controls.
    let _ = ui.interact(rect, Id::unique(("vinemix-dialog-surface", spec.id)), Sense::click());

    let painter = ui.painter().clone();
    paint_scrim(ui, area);
    paint_surface(&painter, rect);

    let inner = rect.shrink(MARGIN);
    let fixed = spec.height.is_some();
    let footer_gap = if spec.footer { MARGIN } else { 0.0 };
    let content_rect = if fixed {
        Rect::from_min_max(inner.min, Pos2::new(inner.right(), (inner.bottom() - FOOTER - footer_gap).max(inner.top())))
    } else {
        Rect::from_min_size(inner.min, Vec2::new(inner.width(), area.height().max(inner.height())))
    };
    let mut builder = UiBuilder::new().max_rect(content_rect).layout(egui::Layout::top_down(egui::Align::Min));
    if !fixed && measured.is_none() {
        builder = builder.sizing_pass();
    }
    let mut body = ui.new_child(builder);
    body.spacing_mut().item_spacing = Vec2::ZERO;
    body.set_clip_rect(rect.intersect(ui.clip_rect()));
    content(&mut body);
    let footer_height = if spec.footer { FOOTER } else { 0.0 };
    let footer_top = if fixed { inner.bottom() - footer_height } else { body.min_rect().bottom() + footer_gap };
    let footer = Rect::from_min_size(Pos2::new(inner.left(), footer_top), Vec2::new(inner.width(), footer_height));
    let mut close = false;
    if spec.footer {
        let mut row = ui.new_child(UiBuilder::new().max_rect(footer).layout(egui::Layout::right_to_left(egui::Align::Center)));
        row.spacing_mut().item_spacing = Vec2::new(space::S, 0.0);
        row.set_clip_rect(rect.intersect(ui.clip_rect()));
        if !fixed && measured.is_none() {
            row.set_invisible();
        }
        close = button_with_id(&mut row, Id::unique(("vinemix-dialog-close", spec.id)), "Close", "Close", Variant::Secondary, spec.can_close)
            .tip_described("Close this window.", "Close this window. You can also press Escape or click the workspace.")
            .clicked();
        actions(&mut row);
    }

    if !fixed {
        let wanted = (footer.bottom() + MARGIN - rect.top()).ceil();
        if measured.is_none_or(|h| (h - wanted).abs() > 0.5) {
            ctx.data_mut(|d| d.insert_temp(key, wanted));
            ctx.request_discard("dialog sizing");
        }
    }
    let escape = ctx.input(|i| i.key_pressed(Key::Escape));
    spec.can_close && (close || outside || escape)
}

/// Forgets a window's measured height (call when its content changes size).
pub fn invalidate(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|d| d.remove::<f32>(Id::unique(("vinemix-dialog-height", id))));
}

/// A button's role, which sets its look. Every window button is the same
/// size: `CONTROL` high, 14 px padding and at least 80 px wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// The one main action of a window: brand fill.
    Primary,
    /// The default: filled face and a visible edge (Close).
    Secondary,
    /// A minor action: transparent until hovered.
    Quiet,
    /// A destructive choice: quiet, in the alert color.
    Danger,
}

impl Variant {
    pub fn style(self) -> ButtonStyle {
        let size = font_size::BODY;
        match self {
            Self::Primary => ButtonStyle::primary(size),
            Self::Secondary => ButtonStyle::console(size),
            Self::Quiet => ButtonStyle::toolbar(size),
            Self::Danger => ButtonStyle::danger(size),
        }
    }
}

const BUTTON_PADDING: f32 = space::L;
const BUTTON_MIN_WIDTH: f32 = 80.0;

/// A window button sized to its label.
pub fn button(ui: &mut Ui, label: &str, variant: Variant, enabled: bool) -> egui::Response {
    button_with_id(ui, Id::unique(("dialog-button", label)), label, label, variant, enabled)
}

/// A window button with a fixed identity, sized to `reserve` so a label
/// that changes (Copy, then Copied) keeps the button's width and focus.
pub fn button_with_id(ui: &mut Ui, id: Id, label: &str, reserve: &str, variant: Variant, enabled: bool) -> egui::Response {
    let font = theme::font(font_size::BODY, Weight::Regular);
    let text = widgets::text_width(ui.ctx(), label, font.clone()).max(widgets::text_width(ui.ctx(), reserve, font));
    let width = (text.ceil() + BUTTON_PADDING * 2.0).max(BUTTON_MIN_WIDTH);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, theme::CONTROL), Sense::hover());
    widgets::button(ui, id, rect, label, variant.style(), enabled, 1.0)
}

/// A full-width button with left-aligned text, for a stacked list of choices.
pub fn wide_button(ui: &mut Ui, label: &str, variant: Variant) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::CONTROL), Sense::hover());
    let style = variant.style();
    let response = widgets::button(ui, Id::unique(("dialog-wide", label)), rect, "", style, true, 1.0);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label));
    ui.painter().text(
        egui::pos2(rect.left() + space::M, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        theme::font(font_size::BODY, Weight::Regular),
        style.text,
    );
    response
}

/// A text link at `size` points: brand green, underlined on hover and
/// focus, with a focus ring.
pub fn link(ui: &mut Ui, label: &str, size: f32) -> egui::Response {
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), theme::font(size, Weight::Regular), theme::accent()));
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Link, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.galley(rect.min, galley, theme::accent());
        if response.hovered() || response.has_focus() {
            let y = rect.bottom() - 1.0;
            painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, theme::accent()));
        }
        if response.has_focus() {
            painter.rect_stroke(rect.expand(2.0), 2.0, Stroke::new(1.0, theme::focus()), egui::StrokeKind::Outside);
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Single-line text that sits in a row with links.
pub fn inline_text(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), theme::font(size, Weight::Regular), color));
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
}

/// A row of inline text and links, exactly as tall as its text.
pub fn inline_row<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 0.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            content(ui)
        })
        .inner
    })
    .inner
}

/// A disclosure row (a chevron and a 13 pt SemiBold label) that shows or
/// hides the content below it; returns true when toggled.
pub fn disclosure(ui: &mut Ui, id: Id, label: &str, open: &mut bool) -> bool {
    let font = theme::font(font_size::BODY, Weight::SemiBold);
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(label.to_owned(), font, theme::text()));
    let size = Vec2::new(16.0 + galley.size().x, galley.size().y.max(18.0));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label));
    response.ctx.accesskit_node_builder(response.id, |node| node.set_expanded(*open));
    let toggled = response.clicked();
    if toggled {
        *open = !*open;
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let color = if response.hovered() { theme::text() } else { theme::muted() };
        let c = Pos2::new(rect.left() + 5.0, rect.center().y);
        let points = if *open {
            vec![c + Vec2::new(-4.0, -2.0), c + Vec2::new(0.0, 2.0), c + Vec2::new(4.0, -2.0)]
        } else {
            vec![c + Vec2::new(-2.0, -4.0), c + Vec2::new(2.0, 0.0), c + Vec2::new(-2.0, 4.0)]
        };
        painter.add(egui::Shape::line(points, Stroke::new(1.4, color)));
        painter.galley(Pos2::new(rect.left() + 16.0, rect.center().y - galley.size().y / 2.0), galley, theme::text());
        if response.has_focus() {
            painter.rect_stroke(rect.expand(2.0), 2.0, Stroke::new(1.0, theme::focus()), egui::StrokeKind::Outside);
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    toggled
}

/// A row of tabs `CONTROL` high over a hairline rule; the selected tab is
/// underlined. Left and Right move between tabs. Returns true on a change.
pub fn tabs(ui: &mut Ui, id: Id, labels: &[&str], selected: &mut usize) -> bool {
    let font = theme::font(font_size::BODY, Weight::SemiBold);
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::CONTROL), Sense::hover());
    ui.painter().hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, theme::border()));
    let mut changed = false;
    let mut x = row.left();
    let count = labels.len();
    for (index, label) in labels.iter().enumerate() {
        let width = widgets::text_width(ui.ctx(), label, font.clone()).ceil() + 2.0 * space::M;
        let rect = Rect::from_min_size(Pos2::new(x, row.top()), Vec2::new(width, row.height()));
        x = rect.right() + space::XS;
        let response = ui.interact(rect, id.with(index), Sense::click());
        let is_selected = *selected == index;
        response.widget_info(|| egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, is_selected, *label));
        if response.clicked() && !is_selected {
            *selected = index;
            changed = true;
        }
        if response.has_focus() {
            // Consumed, or the next tab would see the same press and pass it on.
            let (left, right) = ui.input_mut(|i| {
                (i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft), i.consume_key(egui::Modifiers::NONE, Key::ArrowRight))
            });
            let next = if left && index > 0 {
                Some(index - 1)
            } else if right && index + 1 < count {
                Some(index + 1)
            } else {
                None
            };
            if left || right {
                // The lock below starts a frame after a tab gets focus.
                ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            if let Some(next) = next {
                *selected = next;
                changed = true;
                ui.memory_mut(|m| m.request_focus(id.with(next)));
            }
            ui.memory_mut(|m| m.set_focus_lock_filter(response.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
        }
        let painter = ui.painter();
        if response.hovered() && !is_selected {
            painter.rect_filled(rect.shrink2(Vec2::new(0.0, 3.0)), theme::RADIUS_CONTROL, theme::button_hover());
        }
        let color = if *selected == index || response.hovered() { theme::text() } else { theme::muted() };
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, *label, font.clone(), color);
        if *selected == index {
            painter.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 2.0), rect.right_bottom()), 0.0, theme::text());
        }
        if response.has_focus() {
            painter.rect_stroke(rect.shrink(2.0), 2.0, Stroke::new(1.0, theme::focus()), egui::StrokeKind::Inside);
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    changed
}

/// Wrapped text with an optional fixed line height.
pub fn text(ui: &mut Ui, text: &str, size: f32, weight: Weight, color: Color32, line_height: Option<f32>) -> egui::Response {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat { font_id: theme::font(size, weight), color, line_height, ..Default::default() });
    job.wrap.max_width = ui.available_width();
    ui.add(egui::Label::new(job).wrap())
}

/// Wrapped text that can be selected and copied.
pub fn selectable(ui: &mut Ui, text: &str, size: f32, color: Color32) -> egui::Response {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat { font_id: theme::font(size, Weight::Regular), color, ..Default::default() });
    job.wrap.max_width = ui.available_width();
    ui.add(egui::Label::new(job).wrap().selectable(true))
}

/// The window title: 20 pt SemiBold.
pub fn heading(ui: &mut Ui, title: &str) {
    text(ui, title, font_size::TITLE, Weight::SemiBold, theme::text(), None);
}

/// The muted line under a title, 4 px below it.
pub fn subtitle(ui: &mut Ui, line: &str) {
    ui.add_space(space::XS);
    text(ui, line, font_size::BODY, Weight::Regular, theme::muted(), None);
}

/// A section label inside a window ("What's new"): 12 pt SemiBold, muted,
/// 8 px above its content.
pub fn section_label(ui: &mut Ui, label: &str) {
    text(ui, label, font_size::CAPTION, Weight::SemiBold, theme::muted(), None);
    ui.add_space(space::S);
}

/// A 3 px indeterminate progress bar.
pub fn indeterminate(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 3.0), Sense::hover());
    paint_indeterminate(ui, rect, 1.0);
}

/// The moving bar of [`indeterminate`] in `rect`, faded by `opacity`.
pub fn paint_indeterminate(ui: &Ui, rect: Rect, opacity: f32) {
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, theme::border().gamma_multiply(opacity));
    let time = ui.input(|i| i.time) as f32;
    let span = rect.width() * 0.25;
    let phase = (time / 1.6).fract();
    let left = rect.left() - span + (rect.width() + span) * phase;
    let bar = Rect::from_min_max(Pos2::new(left.max(rect.left()), rect.top()), Pos2::new((left + span).min(rect.right()), rect.bottom()));
    if bar.width() > 0.0 {
        painter.rect_filled(bar, 0.0, theme::accent().gamma_multiply(opacity));
    }
    ui.ctx().request_repaint();
}

/// The scrollbar of a long read-only text: a 17 px lane with a square
/// 13 px grip (control border, muted on hover) and no track. Apply to a UI
/// that holds only text, since it restyles the widget states it contains.
pub fn text_scroll_style(ui: &mut Ui) {
    let style = ui.style_mut();
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 13.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 2.0,
        handle_min_length: 24.0,
        ..egui::style::ScrollStyle::solid()
    };
    style.visuals.extreme_bg_color = Color32::TRANSPARENT;
    let widgets = &mut style.visuals.widgets;
    widgets.inactive.bg_fill = theme::control_border();
    widgets.hovered.bg_fill = theme::muted();
    widgets.active.bg_fill = theme::muted();
    for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
        state.corner_radius = egui::CornerRadius::ZERO;
    }
}
