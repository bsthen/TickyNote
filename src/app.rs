//! UI: custom title bar, task list, emoji picker, theming and window behaviour.

use crate::models::{sanitize_text, AppState, Task};
use chrono::Local;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Context, CornerRadius, CursorIcon, Frame, Id, Key,
    Layout, Margin, PointerButton, Rect, Response, RichText, Sense, Shadow, Stroke, Ui, UiBuilder,
    Vec2, ViewportCommand, WindowLevel,
};

/// Compact sticky-note size.
pub const MINIMAL_SIZE: [f32; 2] = [320.0, 460.0];
const EMOJIS: [&str; 12] = [
    "📌", "🔥", "✅", "⚡", "💻", "🚀", "📅", "⚠", "🎯", "💡", "🛠", "📝",
];
const WINDOW_RADIUS: u8 = 16;

// ───────────────────────────── theme ─────────────────────────────

#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    card: Color32,
    card_hover: Color32,
    border: Color32,
    text: Color32,
    dim: Color32,
    accent: Color32,
    accent_text: Color32,
    danger: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(30, 34, 40),
            card: Color32::from_rgb(40, 45, 53),
            card_hover: Color32::from_rgb(50, 56, 66),
            border: Color32::from_rgb(62, 69, 80),
            text: Color32::from_rgb(230, 233, 238),
            dim: Color32::from_rgb(140, 148, 160),
            accent: Color32::from_rgb(245, 196, 81),
            accent_text: Color32::from_rgb(30, 26, 12),
            danger: Color32::from_rgb(235, 99, 99),
        }
    }

    fn light() -> Self {
        Self {
            bg: Color32::from_rgb(247, 244, 236),
            card: Color32::from_rgb(255, 255, 255),
            card_hover: Color32::from_rgb(240, 236, 224),
            border: Color32::from_rgb(222, 216, 200),
            text: Color32::from_rgb(38, 42, 48),
            dim: Color32::from_rgb(122, 126, 134),
            accent: Color32::from_rgb(224, 160, 20),
            accent_text: Color32::from_rgb(40, 28, 0),
            danger: Color32::from_rgb(214, 69, 69),
        }
    }

    fn of(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

fn apply_theme(ctx: &Context, dark: bool) {
    let pal = Palette::of(dark);
    let theme = if dark { egui::Theme::Dark } else { egui::Theme::Light };
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };

    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = pal.card;
    v.extreme_bg_color = pal.card;
    v.faint_bg_color = pal.card_hover;
    v.override_text_color = Some(pal.text);
    v.selection.bg_fill = pal.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, pal.accent);
    v.hyperlink_color = pal.accent;
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(12);
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };

    let radius = CornerRadius::same(8);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = radius;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    v.widgets.inactive.bg_fill = pal.card;
    v.widgets.inactive.weak_bg_fill = pal.card;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    v.widgets.hovered.bg_fill = pal.card_hover;
    v.widgets.hovered.weak_bg_fill = pal.card_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.accent);
    v.widgets.active.bg_fill = pal.card_hover;
    v.widgets.active.weak_bg_fill = pal.card_hover;
    v.widgets.active.bg_stroke = Stroke::new(1.0, pal.accent);

    ctx.set_theme(theme);
    ctx.set_visuals_of(theme, v);

    ctx.style_mut_of(theme, |style| {
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(8.0, 4.0);
        style.interaction.selectable_labels = false;
    });
}

// ───────────────────────────── small widgets ─────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Close,
    Minimize,
    Expand,
    Restore,
    Pin,
    Sun,
    Moon,
    Edit,
    Save,
    Add,
    Smile,
}

/// A 26×26 painted icon button. `alpha` < 1 fades it (used for hover-revealed buttons).
fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    pal: &Palette,
    active: bool,
    alpha: f32,
    tip: &str,
    danger: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if alpha > 0.01 {
        let hovered = resp.hovered();
        let (bg, fg) = if icon == Icon::Add {
            let a = if hovered { pal.accent.gamma_multiply(0.85) } else { pal.accent };
            (a, pal.accent_text)
        } else if hovered && danger {
            (pal.danger, Color32::WHITE)
        } else if active {
            (pal.accent.gamma_multiply(0.22), pal.accent)
        } else if hovered {
            (pal.card_hover, pal.text)
        } else {
            (Color32::TRANSPARENT, pal.dim)
        };
        let bg = bg.gamma_multiply(alpha);
        let fg = fg.gamma_multiply(alpha);
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(7), bg);
        let c = rect.center();
        let st = Stroke::new(1.6, fg);
        match icon {
            Icon::Close => {
                p.line_segment([c + vec2(-4.5, -4.5), c + vec2(4.5, 4.5)], st);
                p.line_segment([c + vec2(-4.5, 4.5), c + vec2(4.5, -4.5)], st);
            }
            Icon::Minimize => {
                p.line_segment([c + vec2(-5.0, 3.0), c + vec2(5.0, 3.0)], st);
            }
            Icon::Expand => {
                p.rect_stroke(
                    Rect::from_center_size(c, vec2(10.0, 10.0)),
                    CornerRadius::same(2),
                    st,
                    egui::StrokeKind::Middle,
                );
            }
            Icon::Restore => {
                p.rect_stroke(
                    Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(8.0, 8.0)),
                    CornerRadius::same(2),
                    st,
                    egui::StrokeKind::Middle,
                );
                p.line_segment([c + vec2(-0.5, -5.5), c + vec2(5.5, -5.5)], st);
                p.line_segment([c + vec2(5.5, -5.5), c + vec2(5.5, 0.5)], st);
            }
            Icon::Pin => {
                p.text(c, Align2::CENTER_CENTER, "📌", egui::FontId::proportional(14.0), fg);
            }
            Icon::Sun => {
                p.circle_stroke(c, 3.6, st);
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    let d = vec2(a.cos(), a.sin());
                    p.line_segment([c + d * 6.0, c + d * 8.0], Stroke::new(1.3, fg));
                }
            }
            Icon::Moon => {
                // Crescent drawn as a polyline along the outer and inner arcs.
                let mut pts = Vec::new();
                let (start, end) = (0.55_f32, 5.75_f32);
                for i in 0..=18 {
                    let a = start + (end - start) * i as f32 / 18.0;
                    pts.push(c + vec2(a.cos(), a.sin()) * 6.5);
                }
                let off = vec2(3.0, -2.0);
                for i in (0..=18).rev() {
                    let a = start + 0.45 + (end - start - 0.9) * i as f32 / 18.0;
                    pts.push(c + off + vec2(a.cos(), a.sin()) * 5.0);
                }
                p.add(egui::Shape::line(pts, st));
            }
            Icon::Edit => {
                p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], Stroke::new(2.4, fg));
                p.line_segment([c + vec2(-5.5, 6.0), c + vec2(-1.0, 6.0)], Stroke::new(1.2, fg));
            }
            Icon::Save => {
                p.line_segment([c + vec2(-5.0, 0.5), c + vec2(-1.5, 4.0)], st);
                p.line_segment([c + vec2(-1.5, 4.0), c + vec2(5.0, -4.0)], st);
            }
            Icon::Add => {
                let st = Stroke::new(2.0, fg);
                p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], st);
                p.line_segment([c + vec2(0.0, -5.0), c + vec2(0.0, 5.0)], st);
            }
            Icon::Smile => {
                p.circle_stroke(c, 8.0, st);
                p.circle_filled(c + vec2(-3.0, -2.5), 1.1, fg);
                p.circle_filled(c + vec2(3.0, -2.5), 1.1, fg);
                let pts: Vec<_> = (0..=8)
                    .map(|i| {
                        let a = 0.25 * std::f32::consts::PI
                            + 0.5 * std::f32::consts::PI * i as f32 / 8.0;
                        c + vec2(a.cos(), a.sin()) * 4.6
                    })
                    .collect();
                p.add(egui::Shape::line(pts, Stroke::new(1.3, fg)));
            }
        }
    }
    resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand)
}

/// Custom round checkbox.
fn check_box(ui: &mut Ui, done: bool, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    let c = rect.center();
    let p = ui.painter();
    let r = 8.5;
    if done {
        p.circle_filled(c, r, pal.accent);
        let st = Stroke::new(2.0, pal.accent_text);
        p.line_segment([c + vec2(-3.8, 0.2), c + vec2(-1.0, 3.0)], st);
        p.line_segment([c + vec2(-1.0, 3.0), c + vec2(4.0, -3.0)], st);
    } else {
        let col = if resp.hovered() { pal.accent } else { pal.dim };
        p.circle_stroke(c, r, Stroke::new(1.6, col));
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

// ───────────────────────────── app state ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Active,
    Done,
}

impl Filter {
    const ALL: [Filter; 3] = [Filter::All, Filter::Active, Filter::Done];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Active => "Active",
            Filter::Done => "Done",
        }
    }

    fn matches(self, task: &Task) -> bool {
        match self {
            Filter::All => true,
            Filter::Active => !task.done,
            Filter::Done => task.done,
        }
    }
}

enum Action {
    Toggle(u64),
    Delete(u64),
    StartEdit(u64),
    SaveEdit,
    CancelEdit,
}

pub struct StickyApp {
    state: AppState,
    input: String,
    editing: Option<u64>,
    edit_buf: String,
    focus_edit: bool,
    filter: Filter,
    expanded: bool,
    restore_size: Vec2,
    restore_pos: Option<egui::Pos2>,
    placed: bool,
    theme_applied: Option<bool>,
    settle_frames: u8,
}

impl StickyApp {
    pub fn new(state: AppState) -> Self {
        Self {
            state,
            input: String::new(),
            editing: None,
            edit_buf: String::new(),
            focus_edit: false,
            filter: Filter::All,
            expanded: false,
            restore_size: vec2(MINIMAL_SIZE[0], MINIMAL_SIZE[1]),
            restore_pos: None,
            placed: false,
            theme_applied: None,
            settle_frames: 0,
        }
    }

    fn persist(&self) {
        if let Err(err) = self.state.save() {
            eprintln!("tickynote: failed to save tasks: {err}");
        }
    }

    fn submit_input(&mut self) {
        if self.state.add_task(&self.input) {
            self.input.clear();
            self.persist();
        }
    }

    fn insert_emoji(&mut self, emoji: &str) {
        let mut rest = sanitize_text(&self.input);
        for e in EMOJIS {
            if let Some(stripped) = rest.strip_prefix(e) {
                rest = stripped.trim_start().to_string();
                break;
            }
        }
        self.input = if rest.is_empty() {
            format!("{emoji} ")
        } else {
            format!("{emoji} {rest}")
        };
    }

    fn toggle_pin(&mut self, ctx: &Context) {
        self.state.pinned = !self.state.pinned;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.state.pinned {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
        self.persist();
    }

    fn toggle_theme(&mut self) {
        self.state.dark_mode = !self.state.dark_mode;
        self.persist();
    }

    fn toggle_expanded(&mut self, ctx: &Context) {
        if !self.expanded {
            let (inner, outer) = ctx.input(|i| {
                let vp = i.viewport();
                (vp.inner_rect, vp.outer_rect)
            });
            if let Some(r) = inner {
                self.restore_size = r.size();
            }
            self.restore_pos = outer.map(|r| r.min);
            self.expanded = true;
            self.settle_frames = 12;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        } else {
            self.expanded = false;
            self.settle_frames = 12;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.restore_size));
            if let Some(pos) = self.restore_pos {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            }
        }
    }

    /// Places the sticky note near the right edge of the primary monitor once the
    /// monitor size is known (it is not available on the very first frame).
    fn place_near_right_edge(&mut self, ctx: &Context) {
        if self.placed {
            return;
        }
        let monitor = ctx.input(|i| i.viewport().monitor_size);
        if let Some(m) = monitor {
            if m.x > 0.0 && m.y > 0.0 {
                let x = (m.x - MINIMAL_SIZE[0] - 24.0).max(0.0);
                let y = ((m.y - MINIMAL_SIZE[1]) * 0.25).max(24.0);
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(x, y)));
                self.placed = true;
            }
        }
        ctx.request_repaint();
    }

    fn apply_action(&mut self, action: Action) {
        match action {
            Action::Toggle(id) => {
                self.state.toggle(id);
                self.persist();
            }
            Action::Delete(id) => {
                self.state.delete(id);
                if self.editing == Some(id) {
                    self.editing = None;
                }
                self.persist();
            }
            Action::StartEdit(id) => {
                if let Some(t) = self.state.tasks.iter().find(|t| t.id == id) {
                    self.edit_buf = t.text.clone();
                    self.editing = Some(id);
                    self.focus_edit = true;
                }
            }
            Action::SaveEdit => {
                if let Some(id) = self.editing.take() {
                    let buf = std::mem::take(&mut self.edit_buf);
                    self.state.edit(id, &buf);
                    self.persist();
                }
            }
            Action::CancelEdit => {
                self.editing = None;
                self.edit_buf.clear();
            }
        }
    }

    // ───────────────────────── UI pieces ─────────────────────────

    fn title_bar(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let width = ui.available_width();
        let (rect, drag) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click_and_drag());
        if drag.drag_started_by(PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            self.toggle_expanded(ctx);
        }

        let c = pos2(rect.left() + 9.0, rect.center().y);
        ui.painter().circle_filled(c, 5.0, pal.accent);
        ui.painter().text(
            pos2(rect.left() + 22.0, rect.center().y),
            Align2::LEFT_CENTER,
            "TickyNote",
            egui::FontId::proportional(14.5),
            pal.text,
        );

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(ui, Icon::Close, &pal, false, 1.0, "Close", true).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                if icon_button(ui, Icon::Minimize, &pal, false, 1.0, "Minimize", false).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                let (icon, tip) = if self.expanded {
                    (Icon::Restore, "Back to sticky size")
                } else {
                    (Icon::Expand, "Expand to full workspace")
                };
                if icon_button(ui, icon, &pal, false, 1.0, tip, false).clicked() {
                    self.toggle_expanded(ctx);
                }
                let tip = if self.state.pinned { "Unpin (stop floating on top)" } else { "Pin on top" };
                if icon_button(ui, Icon::Pin, &pal, self.state.pinned, 1.0, tip, false).clicked() {
                    self.toggle_pin(ctx);
                }
                let (icon, tip) = if self.state.dark_mode {
                    (Icon::Sun, "Switch to light mode")
                } else {
                    (Icon::Moon, "Switch to dark mode")
                };
                if icon_button(ui, icon, &pal, false, 1.0, tip, false).clicked() {
                    self.toggle_theme();
                }
            },
        );
    }

    fn heading(&self, ui: &mut Ui, pal: Palette) {
        let total = self.state.tasks.len();
        let done = self.state.done_count();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(Local::now().format("%A, %d %b").to_string())
                    .size(17.0)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{done}/{total} done")).small().color(pal.dim));
            });
        });
        progress_bar(ui, if total == 0 { 0.0 } else { done as f32 / total as f32 }, &pal);
    }

    fn filter_chips(&mut self, ui: &mut Ui) {
        for f in Filter::ALL {
            if ui.selectable_label(self.filter == f, f.label()).clicked() {
                self.filter = f;
            }
        }
    }

    fn input_row(&mut self, ui: &mut Ui, pal: Palette) {
        ui.horizontal(|ui| {
            let emoji_btn = icon_button(ui, Icon::Smile, &pal, false, 1.0, "Add an emoji tag", false);
            egui::Popup::from_toggle_button_response(&emoji_btn)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                .align(egui::RectAlign::TOP_START)
                .show(|ui| {
                    ui.set_min_width(190.0);
                    ui.label(RichText::new("Tag your task").small().color(pal.dim));
                    egui::Grid::new("emoji_grid").spacing([4.0, 4.0]).show(ui, |ui| {
                        for (i, e) in EMOJIS.iter().enumerate() {
                            let b = egui::Button::new(RichText::new(*e).size(18.0))
                                .min_size(vec2(28.0, 28.0))
                                .frame(false);
                            if ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.insert_emoji(e);
                            }
                            if (i + 1) % 6 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                });

            let w = (ui.available_width() - 26.0 - ui.spacing().item_spacing.x).max(40.0);
            let edit = egui::TextEdit::singleline(&mut self.input)
                .hint_text("Add a task…")
                .desired_width(w)
                .margin(vec2(8.0, 6.0));
            let r = ui.add(edit);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let add = icon_button(ui, Icon::Add, &pal, true, 1.0, "Add task (Enter)", false);
            if enter || add.clicked() {
                self.submit_input();
                r.request_focus();
            }
        });
    }

    fn clear_row(&mut self, ui: &mut Ui, pal: Palette) {
        let done = self.state.done_count();
        ui.horizontal(|ui| {
            let btn = egui::Button::new(
                RichText::new(format!("Clear completed ({done})")).small().color(pal.dim),
            )
            .frame(false);
            if ui
                .add_enabled(done > 0, btn)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                self.state.clear_completed();
                self.persist();
            }
            if !self.expanded {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for f in Filter::ALL.into_iter().rev() {
                        if ui.selectable_label(self.filter == f, f.label()).clicked() {
                            self.filter = f;
                        }
                    }
                });
            }
        });
    }

    fn task_list(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let ids: Vec<u64> = self
            .state
            .tasks
            .iter()
            .filter(|t| self.filter.matches(t))
            .map(|t| t.id)
            .collect();

        let mut pending: Option<Action> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if ids.is_empty() {
                    ui.add_space(36.0);
                    ui.vertical_centered(|ui| {
                        let msg = if self.state.tasks.is_empty() {
                            "No tasks yet.\nType below and press Enter."
                        } else {
                            "Nothing in this view."
                        };
                        ui.label(RichText::new(msg).color(pal.dim));
                    });
                }
                for id in ids {
                    let Some(task) = self.state.tasks.iter().find(|t| t.id == id).cloned() else {
                        continue;
                    };
                    if let Some(a) = self.task_row(ui, ctx, &task, pal) {
                        pending = Some(a);
                    }
                    ui.add_space(2.0);
                }
            });

        if let Some(action) = pending {
            self.apply_action(action);
        }
    }

    fn task_row(&mut self, ui: &mut Ui, ctx: &Context, task: &Task, pal: Palette) -> Option<Action> {
        let mut action: Option<Action> = None;
        let hover_id = Id::unique(("row_hover", task.id));
        let was_hover = ctx.data(|d| d.get_temp::<bool>(hover_id)).unwrap_or(false);
        let editing = self.editing == Some(task.id);
        let fill = if was_hover || editing { pal.card_hover } else { pal.card };

        let inner = Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(8, 6))
            .stroke(Stroke::new(1.0, if editing { pal.accent } else { pal.border }))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if check_box(ui, task.done, &pal).clicked() {
                        action = Some(Action::Toggle(task.id));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if editing {
                            if icon_button(ui, Icon::Save, &pal, true, 1.0, "Save", false).clicked() {
                                action = Some(Action::SaveEdit);
                            }
                            let edit = egui::TextEdit::singleline(&mut self.edit_buf)
                                .desired_width(f32::INFINITY)
                                .margin(vec2(6.0, 4.0));
                            let r = ui.add(edit);
                            if self.focus_edit {
                                r.request_focus();
                                self.focus_edit = false;
                            }
                            if r.lost_focus() && action.is_none() {
                                if ui.input(|i| i.key_pressed(Key::Escape)) {
                                    action = Some(Action::CancelEdit);
                                } else {
                                    action = Some(Action::SaveEdit);
                                }
                            }
                        } else {
                            let a = if was_hover { 1.0 } else { 0.0 };
                            if icon_button(ui, Icon::Close, &pal, false, a, "Delete", true).clicked() {
                                action = Some(Action::Delete(task.id));
                            }
                            if icon_button(ui, Icon::Edit, &pal, false, a, "Edit (or double-click)", false)
                                .clicked()
                            {
                                action = Some(Action::StartEdit(task.id));
                            }
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                let mut text = RichText::new(&task.text).size(14.5);
                                text = if task.done {
                                    text.strikethrough().color(pal.dim)
                                } else {
                                    text.color(pal.text)
                                };
                                let label = ui.add(egui::Label::new(text).wrap().sense(Sense::click()));
                                if label.double_clicked() {
                                    action = Some(Action::StartEdit(task.id));
                                }
                                if self.expanded {
                                    let mut meta =
                                        format!("Added {}", task.created_at.format("%d %b, %H:%M"));
                                    if let Some(c) = task.completed_at {
                                        meta.push_str(&format!("  ·  Done {}", c.format("%d %b, %H:%M")));
                                    }
                                    ui.label(RichText::new(meta).size(11.0).color(pal.dim));
                                }
                            });
                        }
                    });
                });
            });

        let hovered = ui.rect_contains_pointer(inner.response.rect);
        if hovered != was_hover {
            ctx.data_mut(|d| d.insert_temp(hover_id, hovered));
            ctx.request_repaint();
        }
        action
    }

    fn list_pane(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        self.heading(ui, pal);
        ui.add_space(4.0);
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            self.input_row(ui, pal);
            ui.add_space(2.0);
            self.clear_row(ui, pal);
            self.task_list(ui, ctx, pal);
        });
    }

    fn sidebar(&mut self, ui: &mut Ui, pal: Palette) {
        let total = self.state.tasks.len();
        let done = self.state.done_count();
        let active = self.state.active_count();
        let pct = if total == 0 { 0.0 } else { done as f32 / total as f32 };

        Frame::new()
            .fill(pal.card)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .stroke(Stroke::new(1.0, pal.border))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Overview").size(16.0).strong());
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("{:.0}%", pct * 100.0))
                        .size(34.0)
                        .strong()
                        .color(pal.accent),
                );
                progress_bar(ui, pct, &pal);
                ui.add_space(8.0);
                for (name, value) in [
                    ("Total tasks", total),
                    ("Active", active),
                    ("Completed", done),
                    ("Added today", self.state.added_today()),
                    ("Completed today", self.state.completed_today()),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).color(pal.dim));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(value.to_string()).strong());
                        });
                    });
                }
                ui.add_space(10.0);
                ui.label(RichText::new("Show").small().color(pal.dim));
                ui.horizontal(|ui| self.filter_chips(ui));
                ui.add_space(10.0);
                ui.label(
                    RichText::new(
                        "Tips\n• Enter adds a task\n• Double-click a task to edit\n• Double-click the title bar to restore\n• 📌 keeps the note above other apps",
                    )
                    .small()
                    .color(pal.dim),
                );
            });
    }

    fn resize_grip(&self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        if self.expanded {
            return;
        }
        let win = ctx.content_rect();
        let rect = Rect::from_min_max(win.max - vec2(20.0, 20.0), win.max - vec2(2.0, 2.0));
        let resp = ui
            .interact(rect, Id::unique("resize_grip"), Sense::drag())
            .on_hover_cursor(CursorIcon::ResizeNwSe);
        if resp.drag_started_by(PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(egui::ResizeDirection::SouthEast));
        }
        let st = Stroke::new(1.2, pal.dim);
        let br = rect.max - vec2(4.0, 4.0);
        for k in [4.0, 8.0, 12.0] {
            ui.painter().line_segment([br + vec2(-k, 0.0), br + vec2(0.0, -k)], st);
        }
    }
}

fn progress_bar(ui: &mut Ui, ratio: f32, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), pal.border);
    if ratio > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * ratio.clamp(0.0, 1.0)).max(5.0));
        p.rect_filled(fill, CornerRadius::same(3), pal.accent);
    }
}

// ───────────────────────────── eframe glue ─────────────────────────────

impl eframe::App for StickyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        self.place_near_right_edge(ctx);

        if self.theme_applied != Some(self.state.dark_mode) {
            apply_theme(ctx, self.state.dark_mode);
            self.theme_applied = Some(self.state.dark_mode);
        }
        let pal = Palette::of(self.state.dark_mode);

        // Keep our "expanded" flag in sync if the OS un-maximised the window itself.
        if self.settle_frames > 0 {
            self.settle_frames -= 1;
        } else if self.expanded {
            if let Some(false) = ctx.input(|i| i.viewport().maximized) {
                self.expanded = false;
            }
        }

        let (outer_margin, radius) = if self.expanded { (0, 0) } else { (8, WINDOW_RADIUS) };

        egui::CentralPanel::default()
            .frame(Frame::NONE.inner_margin(Margin::same(outer_margin)))
            .show(root, |ui| {
                Frame::new()
                    .fill(pal.bg)
                    .corner_radius(CornerRadius::same(radius))
                    .stroke(Stroke::new(1.0, pal.border))
                    .shadow(Shadow {
                        offset: [0, 2],
                        blur: 8,
                        spread: 0,
                        color: Color32::from_black_alpha(if self.expanded { 0 } else { 80 }),
                    })
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());

                        self.title_bar(ui, ctx, pal);
                        let sep = ui.available_rect_before_wrap();
                        ui.painter().hline(
                            sep.x_range(),
                            sep.top(),
                            Stroke::new(1.0, pal.border),
                        );
                        ui.add_space(8.0);

                        if self.expanded {
                            let avail = ui.available_rect_before_wrap();
                            let side_w = 280.0_f32.min(avail.width() * 0.4);
                            let left = Rect::from_min_max(
                                avail.min,
                                pos2(avail.max.x - side_w - 16.0, avail.max.y),
                            );
                            let right = Rect::from_min_max(pos2(avail.max.x - side_w, avail.min.y), avail.max);
                            ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
                                self.list_pane(ui, ctx, pal);
                            });
                            ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
                                self.sidebar(ui, pal);
                            });
                        } else {
                            self.list_pane(ui, ctx, pal);
                        }
                    });
                self.resize_grip(ui, ctx, pal);
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
    }
}
