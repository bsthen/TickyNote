//! UI: custom title bar, dynamic date tabs, future-task lock, task list, drag-and-drop reordering, smart JSON import/export, emoji picker, theming and window behaviour.

use crate::models::{AppState, Status, Task, EMOJIS, VERSION};
use chrono::{Duration, Local, NaiveDate};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Context, CornerRadius, CursorIcon, Frame, Key,
    Layout, Margin, PointerButton, Rect, Response, RichText, Sense, Shadow, Stroke, StrokeKind,
    TextureHandle, Ui, UiBuilder, Vec2, ViewportCommand, WindowLevel,
};
use std::{
    cmp::Reverse,
    collections::BTreeMap,
    time::{Duration as StdDuration, Instant},
};

/// Compact sticky-note size.
pub const MINIMAL_SIZE: [f32; 2] = [320.0, 460.0];
const WINDOW_RADIUS: u8 = 16;
const ROW_RADIUS: u8 = 10;

/// Decodes `assets/logo.png` and resizes it to `size`×`size` RGBA (Lanczos, so it stays
/// crisp when drawn small). Returns `None` if decoding fails; the app then runs without a logo.
pub fn logo_rgba(size: u32) -> Option<Vec<u8>> {
    let img = image::load_from_memory_with_format(
        include_bytes!("../assets/logo.png"),
        image::ImageFormat::Png,
    )
    .ok()?;
    let img = image::imageops::resize(&img.to_rgba8(), size, size, image::imageops::FilterType::Lanczos3);
    Some(img.into_raw())
}

// ───────────────────────────── theme ─────────────────────────────

#[derive(Clone, Copy)]
struct Palette {
    dark: bool,
    bg: Color32,
    card: Color32,
    card_hover: Color32,
    border: Color32,
    text: Color32,
    dim: Color32,
    accent: Color32,
    accent_text: Color32,
    danger: Color32,
    success: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            dark: true,
            bg: Color32::from_rgb(30, 34, 40),
            card: Color32::from_rgb(40, 45, 53),
            card_hover: Color32::from_rgb(50, 56, 66),
            border: Color32::from_rgb(62, 69, 80),
            text: Color32::from_rgb(230, 233, 238),
            dim: Color32::from_rgb(140, 148, 160),
            accent: Color32::from_rgb(245, 196, 81),
            accent_text: Color32::from_rgb(30, 26, 12),
            danger: Color32::from_rgb(235, 99, 99),
            success: Color32::from_rgb(74, 190, 130),
        }
    }

    fn light() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(247, 244, 236),
            card: Color32::from_rgb(255, 255, 255),
            card_hover: Color32::from_rgb(240, 236, 224),
            border: Color32::from_rgb(222, 216, 200),
            text: Color32::from_rgb(38, 42, 48),
            dim: Color32::from_rgb(122, 126, 134),
            accent: Color32::from_rgb(224, 160, 20),
            accent_text: Color32::from_rgb(40, 28, 0),
            danger: Color32::from_rgb(214, 69, 69),
            success: Color32::from_rgb(22, 150, 80),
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

/// Highlight colour of a status (darker variants in light mode for readable text).
fn status_color(status: Status, dark: bool) -> Color32 {
    let (d, l) = match status {
        Status::Normal => ((140, 148, 160), (100, 110, 125)),
        Status::Low => ((74, 190, 130), (22, 150, 80)),
        Status::InProgress => ((96, 165, 250), (37, 99, 235)),
        Status::Medium => ((250, 190, 40), (176, 112, 0)),
        Status::High => ((251, 125, 40), (218, 82, 8)),
        Status::Urgent => ((239, 80, 80), (210, 35, 35)),
        Status::OnHold => ((170, 140, 250), (116, 58, 230)),
    };
    let (r, g, b) = if dark { d } else { l };
    Color32::from_rgb(r, g, b)
}

/// Linear blend of two opaque colours (`t` = 0 → `a`, 1 → `b`).
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Text colour on top of a solid `status_color` fill.
fn on_status(pal: &Palette) -> Color32 {
    if pal.dark {
        Color32::from_rgb(20, 22, 26)
    } else {
        Color32::WHITE
    }
}

/// "Today", "Tomorrow", "Yesterday", "Sat, 05 Dec" (+ year when it is not the current one).
fn date_label(date: NaiveDate, today: NaiveDate) -> String {
    match (date - today).num_days() {
        0 => "Today".to_string(),
        1 => "Tomorrow".to_string(),
        -1 => "Yesterday".to_string(),
        _ if date.format("%Y").to_string() == today.format("%Y").to_string() => {
            date.format("%a, %d %b").to_string()
        }
        _ => date.format("%d %b %Y").to_string(),
    }
}

/// Compact date tab label: "Today", "Tomorrow", "Yesterday", "25 Nov" (+ year if different).
fn date_tab_label(date: NaiveDate, today: NaiveDate) -> String {
    match (date - today).num_days() {
        0 => "Today".to_string(),
        1 => "Tomorrow".to_string(),
        -1 => "Yesterday".to_string(),
        _ if date.format("%Y").to_string() == today.format("%Y").to_string() => {
            date.format("%d %b").to_string()
        }
        _ => date.format("%d %b %y").to_string(),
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
        // Disable widget color transition animations so TextEdit, ComboBox, and Label text
        // switch instantaneously in sync with custom painted backgrounds.
        style.animation_time = 0.0;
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
    More,
    Edit,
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
    icon_button_sized(ui, 26.0, icon, pal, active, alpha, tip, danger)
}

fn icon_button_sized(
    ui: &mut Ui,
    size: f32,
    icon: Icon,
    pal: &Palette,
    active: bool,
    alpha: f32,
    tip: &str,
    danger: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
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
                p.text(c, Align2::CENTER_CENTER, "📌", egui::FontId::proportional(13.5), fg);
            }
            Icon::More => {
                for dx in [-4.5_f32, 0.0, 4.5] {
                    p.circle_filled(c + vec2(dx, 0.0), 1.5, fg);
                }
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
                let (big_r, small_r, d) = (7.0_f32, 6.0_f32, 4.4_f32);
                let u = vec2(1.0, -1.0).normalized();
                let th = u.y.atan2(u.x);
                let a = (big_r * big_r - small_r * small_r + d * d) / (2.0 * d);
                let alpha = (a / big_r).clamp(-1.0, 1.0).acos();
                let h = (big_r * big_r - a * a).max(0.0).sqrt();
                let gamma = h.atan2(d - a);
                let o = c - u * 1.2;
                let i_c = o + u * d;
                let tau = std::f32::consts::TAU;
                let n = 20usize;
                let outer = |t: f32| {
                    let ang = th + alpha + (tau - 2.0 * alpha) * t;
                    o + vec2(ang.cos(), ang.sin()) * big_r
                };
                let inner = |t: f32| {
                    let ang = th + std::f32::consts::PI - gamma + 2.0 * gamma * t;
                    i_c + vec2(ang.cos(), ang.sin()) * small_r
                };
                let mut mesh = egui::epaint::Mesh::default();
                let mut outline = Vec::with_capacity(2 * (n + 1));
                for i in 0..=n {
                    let pt = outer(i as f32 / n as f32);
                    mesh.colored_vertex(pt, fg);
                    outline.push(pt);
                }
                for i in 0..=n {
                    mesh.colored_vertex(inner(i as f32 / n as f32), fg);
                }
                for i in (0..=n).rev() {
                    outline.push(inner(i as f32 / n as f32));
                }
                for i in 0..n as u32 {
                    let (o0, o1, i0, i1) = (i, i + 1, n as u32 + 1 + i, n as u32 + 2 + i);
                    mesh.add_triangle(o0, o1, i0);
                    mesh.add_triangle(o1, i1, i0);
                }
                p.add(egui::Shape::mesh(mesh));
                p.add(egui::Shape::closed_line(outline, Stroke::new(1.0, fg)));
            }
            Icon::Edit => {
                p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], Stroke::new(2.4, fg));
                p.line_segment([c + vec2(-5.5, 6.0), c + vec2(-1.0, 6.0)], Stroke::new(1.2, fg));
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

/// Custom round checkbox (20×20). When `locked` is true (future task), renders a dashed
/// disabled ring and explains on hover that the date must be changed to Today first.
fn check_box(ui: &mut Ui, done: bool, locked: bool, pal: &Palette) -> Response {
    let sense = if locked { Sense::hover() } else { Sense::click() };
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), sense);
    let c = rect.center();
    let p = ui.painter();
    let r = 8.0;
    if done {
        p.circle_filled(c, r, pal.accent);
        let st = Stroke::new(2.0, pal.accent_text);
        p.line_segment([c + vec2(-3.6, 0.2), c + vec2(-0.9, 2.8)], st);
        p.line_segment([c + vec2(-0.9, 2.8), c + vec2(3.8, -2.8)], st);
        resp.on_hover_cursor(CursorIcon::PointingHand)
    } else if locked {
        // Dashed ring + subtle center dot to indicate scheduled/locked future task.
        let col = pal.dim.gamma_multiply(0.55);
        let st = Stroke::new(1.4, col);
        let segs = 10usize;
        let step = std::f32::consts::TAU / segs as f32;
        for i in 0..segs {
            let a0 = i as f32 * step;
            let a1 = a0 + step * 0.52;
            p.line_segment(
                [c + vec2(a0.cos(), a0.sin()) * r, c + vec2(a1.cos(), a1.sin()) * r],
                st,
            );
        }
        p.circle_filled(c, 1.8, col);
        resp.on_hover_text("Future task — edit date to Today to mark done")
            .on_hover_cursor(CursorIcon::NotAllowed)
    } else {
        let col = if resp.hovered() { pal.accent } else { pal.dim };
        p.circle_stroke(c, r, Stroke::new(1.6, col));
        resp.on_hover_cursor(CursorIcon::PointingHand)
    }
}

/// Small rounded label, e.g. the status or date under a task.
fn chip(ui: &mut Ui, text: String, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.16))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).color(color));
        });
}

/// Selectable coloured status button used in the edit panel.
fn status_pill(ui: &mut Ui, pal: &Palette, status: Status, selected: bool) -> Response {
    let col = status_color(status, pal.dark);
    let (fill, txt, stroke) = if selected {
        (col, on_status(pal), col)
    } else {
        (col.gamma_multiply(0.14), col, col.gamma_multiply(0.5))
    };
    ui.add(
        egui::Button::new(RichText::new(status.label()).size(11.5).color(txt))
            .fill(fill)
            .stroke(Stroke::new(1.0, stroke))
            .corner_radius(CornerRadius::same(10))
            .min_size(vec2(0.0, 22.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// 26×26 button showing the chosen emoji (or the smiley icon when none is set).
fn emoji_button(ui: &mut Ui, pal: &Palette, current: &str, tip: &str) -> Response {
    if current.is_empty() {
        return icon_button(ui, Icon::Smile, pal, false, 1.0, tip, false);
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), pal.card_hover);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        current,
        egui::FontId::proportional(16.0),
        pal.text,
    );
    resp.on_hover_text(tip).on_hover_cursor(CursorIcon::PointingHand)
}

/// Emoji grid + "No emoji". Returns `true` when the selection changed.
fn emoji_grid(ui: &mut Ui, pal: &Palette, current: &mut String) -> bool {
    let mut changed = false;
    ui.label(RichText::new("Tag your task").small().color(pal.dim));
    egui::Grid::new("emoji_grid").spacing([4.0, 4.0]).show(ui, |ui| {
        for (i, e) in EMOJIS.iter().enumerate() {
            let sel = current.as_str() == *e;
            let mut b = egui::Button::new(RichText::new(*e).size(18.0))
                .min_size(vec2(28.0, 28.0))
                .frame(sel);
            if sel {
                b = b.fill(pal.accent.gamma_multiply(0.3));
            }
            if ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                *current = e.to_string();
                changed = true;
            }
            if (i + 1) % 8 == 0 {
                ui.end_row();
            }
        }
    });
    if ui.small_button("No emoji").clicked() {
        current.clear();
        changed = true;
    }
    changed
}

fn parse_date(buf: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(buf.trim(), "%Y-%m-%d").ok()
}

fn fmt_date(date: Option<NaiveDate>) -> String {
    date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

/// Date editor: `<` / `>` step one day, the field accepts `YYYY-MM-DD`, plus quick buttons.
fn date_editor(ui: &mut Ui, pal: &Palette, date: &mut Option<NaiveDate>, buf: &mut String) {
    let today = Local::now().date_naive();
    ui.horizontal(|ui| {
        if ui.add(egui::Button::new("<").min_size(vec2(24.0, 24.0))).clicked() {
            *date = Some(date.unwrap_or(today) - Duration::days(1));
            *buf = fmt_date(*date);
        }
        let invalid = !buf.trim().is_empty() && parse_date(buf).is_none();
        let field = egui::TextEdit::singleline(buf)
            .hint_text("YYYY-MM-DD")
            .desired_width(88.0)
            .text_color(if invalid { pal.danger } else { pal.text });
        if ui.add(field).changed() {
            if let Some(d) = parse_date(buf) {
                *date = Some(d);
            } else if buf.trim().is_empty() {
                *date = None;
            }
        }
        if ui.add(egui::Button::new(">").min_size(vec2(24.0, 24.0))).clicked() {
            *date = Some(date.unwrap_or(today) + Duration::days(1));
            *buf = fmt_date(*date);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let quick: [(&str, Option<NaiveDate>); 4] = [
            ("Today", Some(today)),
            ("Tomorrow", Some(today + Duration::days(1))),
            ("Next week", Some(today + Duration::days(7))),
            ("No date", None),
        ];
        for (label, value) in quick {
            if ui.small_button(label).clicked() {
                *date = value;
                *buf = fmt_date(value);
            }
        }
    });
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

/// Values being edited in a task's edit panel.
struct EditDraft {
    id: u64,
    emoji: String,
    text: String,
    status: Status,
    date: Option<NaiveDate>,
    date_buf: String,
}

/// Validated tasks waiting for user confirmation (Smart Merge vs. Replace) when existing tasks exist.
struct PendingImport {
    tasks: Vec<Task>,
    file_name: String,
}

/// Temporary notification banner shown after export/import actions.
struct Notice {
    text: String,
    is_error: bool,
    until: Instant,
}

pub struct StickyApp {
    state: AppState,
    input: String,
    new_emoji: String,
    new_status: Status,
    new_date: Option<NaiveDate>,
    new_date_buf: String,
    edit: Option<EditDraft>,
    focus_edit: bool,
    filter: Filter,
    /// Selected date tab (`None` = All dates; `Some(d)` = only tasks on date `d`).
    selected_date: Option<NaiveDate>,
    expanded: bool,
    restore_size: Vec2,
    restore_pos: Option<egui::Pos2>,
    placed: bool,
    theme_applied: Option<bool>,
    settle_frames: u8,
    logo: Option<TextureHandle>,
    /// Currently dragged task ID (when reordering via the `⋮⋮` handle).
    dragging_id: Option<u64>,
    /// Target insertion slot (`0..=tasks.len()`) while dragging.
    drop_slot: Option<usize>,
    /// Pending import awaiting Merge/Replace confirmation.
    pending_import: Option<PendingImport>,
    /// Short-lived status banner for export/import feedback.
    notice: Option<Notice>,
    /// Native window handle (Windows only, 0 elsewhere) used to shape the window.
    #[cfg_attr(not(windows), allow(dead_code))]
    hwnd: isize,
    #[cfg_attr(not(windows), allow(dead_code))]
    shape_applied: Option<(u32, u32, bool)>,
}

/// On Windows the window is cut to a rounded rectangle by the OS (`SetWindowRgn`), so it
/// looks right even when the GL driver gives no per-pixel transparency (black box).
const SHAPED: bool = cfg!(windows);

impl StickyApp {
    pub fn new(state: AppState, ctx: &Context, hwnd: isize) -> Self {
        const LOGO_PX: usize = 64;
        let logo = logo_rgba(LOGO_PX as u32).map(|rgba| {
            let img = egui::ColorImage::from_rgba_unmultiplied([LOGO_PX, LOGO_PX], &rgba);
            ctx.load_texture("logo", img, egui::TextureOptions::LINEAR)
        });
        let today = Local::now().date_naive();
        Self {
            state,
            input: String::new(),
            new_emoji: String::new(),
            new_status: Status::Normal,
            new_date: Some(today),
            new_date_buf: fmt_date(Some(today)),
            edit: None,
            focus_edit: false,
            filter: Filter::All,
            selected_date: None,
            expanded: false,
            restore_size: vec2(MINIMAL_SIZE[0], MINIMAL_SIZE[1]),
            restore_pos: None,
            placed: false,
            theme_applied: None,
            settle_frames: 0,
            logo,
            dragging_id: None,
            drop_slot: None,
            pending_import: None,
            notice: None,
            hwnd,
            shape_applied: None,
        }
    }

    fn persist(&self) {
        if let Err(err) = self.state.save() {
            eprintln!("tickynote: failed to save tasks: {err}");
        }
    }

    fn set_notice(&mut self, ctx: &Context, text: impl Into<String>, is_error: bool) {
        self.notice = Some(Notice {
            text: text.into(),
            is_error,
            until: Instant::now() + StdDuration::from_secs(4),
        });
        ctx.request_repaint_after(StdDuration::from_secs(4));
    }

    fn submit_input(&mut self) {
        if self
            .state
            .add_task(&self.input, &self.new_emoji, self.new_status, self.new_date)
        {
            self.input.clear();
            self.new_emoji.clear();
            self.new_status = Status::Normal;
            self.persist();
        }
    }

    /// Opens the OS Save dialog to export current tasks as `tasks.json`.
    fn trigger_export(&mut self, ctx: &Context) {
        let was_pinned = self.state.pinned;
        if was_pinned {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        }

        let picked = rfd::FileDialog::new()
            .set_title("Export TickyNote Tasks")
            .set_file_name("tasks.json")
            .add_filter("JSON file", &["json"])
            .save_file();

        if was_pinned {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        }

        if let Some(path) = picked {
            match self.state.export_to(&path) {
                Ok(()) => {
                    let count = self.state.tasks.len();
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("tasks.json");
                    self.set_notice(ctx, format!("Exported {count} task(s) to {name}"), false);
                }
                Err(err) => {
                    self.set_notice(ctx, err, true);
                }
            }
        }
    }

    /// Opens the OS Open dialog to import and validate `tasks.json`.
    /// Imports immediately if the current list is empty; otherwise prompts Smart Merge vs. Replace.
    fn trigger_import(&mut self, ctx: &Context) {
        let was_pinned = self.state.pinned;
        if was_pinned {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        }

        let picked = rfd::FileDialog::new()
            .set_title("Import TickyNote Tasks")
            .add_filter("JSON file", &["json"])
            .pick_file();

        if was_pinned {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        }

        let Some(path) = picked else {
            return;
        };

        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("tasks.json")
            .to_string();

        match AppState::load_import_file(&path) {
            Ok(imported) => {
                if self.state.tasks.is_empty() {
                    let count = self.state.replace_tasks(imported);
                    self.edit = None;
                    self.filter = Filter::All;
                    self.selected_date = None;
                    self.persist();
                    self.set_notice(
                        ctx,
                        format!("Imported {count} task(s) from {file_name}"),
                        false,
                    );
                } else {
                    self.pending_import = Some(PendingImport {
                        tasks: imported,
                        file_name,
                    });
                    ctx.request_repaint();
                }
            }
            Err(err) => {
                self.set_notice(ctx, format!("Import failed: {err}"), true);
            }
        }
    }

    /// Cuts the native window to a rounded rectangle and clips off the top 1px row (`y = 0`)
    /// where Windows 10 DWM draws a thin white border line on frameless windows.
    #[cfg(windows)]
    fn apply_window_shape(&mut self, ctx: &Context) {
        #[link(name = "gdi32")]
        extern "system" {
            fn CreateRoundRectRgn(l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> isize;
        }
        #[link(name = "user32")]
        extern "system" {
            fn SetWindowRgn(hwnd: isize, rgn: isize, redraw: i32) -> i32;
        }
        if self.hwnd == 0 {
            return;
        }
        let ppp = ctx.pixels_per_point();
        let size = ctx.content_rect().size();
        let key = ((size.x * ppp).round() as u32, (size.y * ppp).round() as u32, self.expanded);
        if self.shape_applied == Some(key) || key.0 == 0 || key.1 == 0 {
            return;
        }
        self.shape_applied = Some(key);
        // SAFETY: plain Win32 calls on our own window; after a successful SetWindowRgn
        // the system owns the region handle, so it must not be freed here.
        unsafe {
            if self.expanded {
                SetWindowRgn(self.hwnd, 0, 1); // maximised: full rectangle
            } else {
                let d = (WINDOW_RADIUS as f32 * 2.0 * ppp).round() as i32;
                // Start at `t = 1` to physically clip the 1px Windows 10 DWM top border line.
                let rgn = CreateRoundRectRgn(0, 1, key.0 as i32 + 1, key.1 as i32 + 1, d, d);
                SetWindowRgn(self.hwnd, rgn, 1);
            }
        }
    }

    #[cfg(not(windows))]
    fn apply_window_shape(&mut self, _ctx: &Context) {}

    fn toggle_pin(&mut self, ctx: &Context) {
        self.state.pinned = !self.state.pinned;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.state.pinned {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
        self.persist();
    }

    fn toggle_theme(&mut self, ctx: &Context) {
        self.state.dark_mode = !self.state.dark_mode;
        apply_theme(ctx, self.state.dark_mode);
        self.theme_applied = Some(self.state.dark_mode);
        self.persist();
        ctx.request_repaint();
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
                if self.state.toggle(id) {
                    self.persist();
                }
            }
            Action::Delete(id) => {
                self.state.delete(id);
                if self.edit.as_ref().is_some_and(|d| d.id == id) {
                    self.edit = None;
                }
                self.persist();
            }
            Action::StartEdit(id) => {
                self.dragging_id = None;
                self.drop_slot = None;
                if let Some(t) = self.state.tasks.iter().find(|t| t.id == id) {
                    self.edit = Some(EditDraft {
                        id,
                        emoji: t.emoji.clone(),
                        text: t.text.clone(),
                        status: t.status,
                        date: t.date,
                        date_buf: fmt_date(t.date),
                    });
                    self.focus_edit = true;
                }
            }
            Action::SaveEdit => {
                if let Some(d) = self.edit.take() {
                    if self.state.update(d.id, &d.emoji, &d.text, d.status, d.date) {
                        self.persist();
                    } else {
                        self.edit = Some(d);
                    }
                }
            }
            Action::CancelEdit => {
                self.edit = None;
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

        let text_x;
        if let Some(tex) = &self.logo {
            let img = Rect::from_min_size(pos2(rect.left(), rect.center().y - 10.0), vec2(20.0, 20.0));
            ui.painter().image(
                tex.id(),
                img,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            text_x = img.right() + 6.0;
        } else {
            ui.painter()
                .circle_filled(pos2(rect.left() + 9.0, rect.center().y), 5.0, pal.accent);
            text_x = rect.left() + 22.0;
        }
        let title = ui.painter().text(
            pos2(text_x, rect.center().y),
            Align2::LEFT_CENTER,
            "TickyNote",
            egui::FontId::proportional(14.5),
            pal.text,
        );
        // Hide version tag when narrowed below 305px so header buttons never overlap.
        if width >= 305.0 {
            ui.painter().text(
                pos2(title.right() + 5.0, rect.center().y + 1.0),
                Align2::LEFT_CENTER,
                format!("v{VERSION}"),
                egui::FontId::proportional(10.5),
                pal.dim,
            );
        }

        let mut want_export = false;
        let mut want_import = false;

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let btn_sz = 24.0;
                if icon_button_sized(ui, btn_sz, Icon::Close, &pal, false, 1.0, "Close", true)
                    .clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                if icon_button_sized(
                    ui,
                    btn_sz,
                    Icon::Minimize,
                    &pal,
                    false,
                    1.0,
                    "Minimize",
                    false,
                )
                .clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                let (icon, tip) = if self.expanded {
                    (Icon::Restore, "Back to sticky size")
                } else {
                    (Icon::Expand, "Expand to full workspace")
                };
                if icon_button_sized(ui, btn_sz, icon, &pal, false, 1.0, tip, false).clicked() {
                    self.toggle_expanded(ctx);
                }

                // Compact `⋯` menu keeps minimal header clean while offering Import / Export.
                let more_btn = icon_button_sized(
                    ui,
                    btn_sz,
                    Icon::More,
                    &pal,
                    false,
                    1.0,
                    "More options (Import / Export)",
                    false,
                );
                egui::Popup::from_toggle_button_response(&more_btn)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                    .align(egui::RectAlign::BOTTOM_END)
                    .show(|ui| {
                        ui.set_min_width(185.0);
                        ui.style_mut().spacing.item_spacing.y = 4.0;
                        let export_btn = egui::Button::new(
                            RichText::new("📤  Export tasks.json…").size(12.5),
                        )
                        .frame(false)
                        .min_size(vec2(175.0, 26.0));
                        if ui
                            .add_enabled(!self.state.tasks.is_empty(), export_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            want_export = true;
                        }

                        let import_btn = egui::Button::new(
                            RichText::new("📥  Import tasks.json…").size(12.5),
                        )
                        .frame(false)
                        .min_size(vec2(175.0, 26.0));
                        if ui
                            .add(import_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            want_import = true;
                        }
                    });

                let tip = if self.state.pinned {
                    "Unpin (stop floating on top)"
                } else {
                    "Pin on top"
                };
                if icon_button_sized(
                    ui,
                    btn_sz,
                    Icon::Pin,
                    &pal,
                    self.state.pinned,
                    1.0,
                    tip,
                    false,
                )
                .clicked()
                {
                    self.toggle_pin(ctx);
                }
                let (icon, tip) = if self.state.dark_mode {
                    (Icon::Sun, "Switch to light mode")
                } else {
                    (Icon::Moon, "Switch to dark mode")
                };
                if icon_button_sized(ui, btn_sz, icon, &pal, false, 1.0, tip, false).clicked() {
                    self.toggle_theme(ctx);
                }
            },
        );

        if want_export {
            self.trigger_export(ctx);
        }
        if want_import {
            self.trigger_import(ctx);
        }
    }

    fn notice_banner(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let Some(n) = &self.notice else {
            return;
        };
        if Instant::now() >= n.until {
            self.notice = None;
            return;
        }
        ctx.request_repaint_after(StdDuration::from_millis(250));

        let accent = if n.is_error { pal.danger } else { pal.success };
        let fill = mix(pal.card, accent, 0.16);
        let text = n.text.clone();
        let mut dismiss = false;

        Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(8))
            .stroke(Stroke::new(1.0, accent.gamma_multiply(0.6)))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let msg_w = (ui.available_width() - 22.0).max(60.0);
                    ui.allocate_ui_with_layout(
                        vec2(msg_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&text).size(11.5).color(pal.text),
                                )
                                .wrap(),
                            );
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close = egui::Button::new(RichText::new("×").size(13.0).color(pal.dim))
                            .frame(false)
                            .min_size(vec2(16.0, 16.0));
                        if ui.add(close).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            dismiss = true;
                        }
                    });
                });
            });

        if dismiss {
            self.notice = None;
        }
    }

    fn import_confirm_modal(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette, area: Rect) {
        let Some(pending) = &self.pending_import else {
            return;
        };
        let import_count = pending.tasks.len();
        let existing_count = self.state.tasks.len();
        let file_name = pending.file_name.clone();

        ui.painter().rect_filled(
            area,
            CornerRadius::same(if self.expanded { 0 } else { WINDOW_RADIUS }),
            Color32::from_black_alpha(150),
        );
        let _ = ui.interact(area, ui.make_persistent_id("import_backdrop"), Sense::click());

        let modal_w = (area.width() - 28.0).clamp(240.0, 320.0);
        let modal_h = 212.0_f32;
        let modal_rect = Rect::from_center_size(area.center(), vec2(modal_w, modal_h));

        let mut choice: Option<Option<bool>> = None;

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(modal_rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                Frame::new()
                    .fill(pal.card)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.2, pal.accent))
                    .shadow(Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(130),
                    })
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        let inner_w = (modal_w - 28.0).max(180.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 8.0;

                        ui.label(
                            RichText::new("Import Tasks")
                                .size(15.0)
                                .strong()
                                .color(pal.text),
                        );

                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Found {import_count} task(s) in \"{file_name}\". Smart Merge skips duplicates and updates completed tasks; Replace overwrites all {existing_count} existing task(s)."
                                ))
                                .size(12.0)
                                .color(pal.dim),
                            )
                            .wrap(),
                        );

                        ui.add_space(2.0);

                        let merge_btn = egui::Button::new(
                            RichText::new("Smart Merge (No duplicates)")
                                .size(12.5)
                                .strong()
                                .color(pal.accent_text),
                        )
                        .fill(pal.accent)
                        .min_size(vec2(inner_w, 28.0));
                        if ui
                            .add(merge_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            choice = Some(Some(true));
                        }

                        let replace_btn = egui::Button::new(
                            RichText::new("Replace all existing tasks")
                                .size(12.0)
                                .color(pal.danger),
                        )
                        .fill(pal.danger.gamma_multiply(0.14))
                        .stroke(Stroke::new(1.0, pal.danger.gamma_multiply(0.6)))
                        .min_size(vec2(inner_w, 26.0));
                        if ui
                            .add(replace_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            choice = Some(Some(false));
                        }

                        let cancel_btn =
                            egui::Button::new(RichText::new("Cancel").size(12.0).color(pal.dim))
                                .frame(false)
                                .min_size(vec2(inner_w, 22.0));
                        if ui
                            .add(cancel_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                            || ui.input(|i| i.key_pressed(Key::Escape))
                        {
                            choice = Some(None);
                        }
                    });
            },
        );

        if let Some(decision) = choice {
            if let Some(pending) = self.pending_import.take() {
                match decision {
                    Some(true) => {
                        let report = self.state.merge_tasks(pending.tasks);
                        self.persist();
                        self.set_notice(
                            ctx,
                            format!(
                                "Merged: {} added, {} updated, {} skipped",
                                report.added, report.updated, report.skipped
                            ),
                            false,
                        );
                    }
                    Some(false) => {
                        let count = self.state.replace_tasks(pending.tasks);
                        self.edit = None;
                        self.filter = Filter::All;
                        self.selected_date = None;
                        self.persist();
                        self.set_notice(
                            ctx,
                            format!("Replaced with {count} task(s) from {}", pending.file_name),
                            false,
                        );
                    }
                    None => {}
                }
            }
        }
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

    /// Dynamic horizontal scrollable date tabs showing ONLY dates that have tasks:
    /// `All (N)` -> `Today` -> upcoming dates (asc) -> past dates (desc, newest first).
    fn date_tabs_bar(&mut self, ui: &mut Ui, pal: Palette) {
        if self.state.tasks.is_empty() {
            self.selected_date = None;
            return;
        }

        let today = Local::now().date_naive();
        let mut counts: BTreeMap<NaiveDate, usize> = BTreeMap::new();
        for t in &self.state.tasks {
            *counts.entry(t.effective_date()).or_insert(0) += 1;
        }

        // Automatically clear filter if the last task on the selected date was deleted/moved.
        if self.selected_date.is_some_and(|d| !counts.contains_key(&d)) {
            self.selected_date = None;
        }

        let mut tabs: Vec<(NaiveDate, usize)> = counts.into_iter().collect();
        tabs.sort_by_key(|(d, _)| {
            if *d == today {
                (0u8, *d, Reverse(*d))
            } else if *d > today {
                (1u8, *d, Reverse(today))
            } else {
                (2u8, today, Reverse(*d))
            }
        });

        let total = self.state.tasks.len();
        egui::ScrollArea::horizontal()
            .id_salt("date_tabs")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    let all_sel = self.selected_date.is_none();
                    let all_btn = egui::Button::new(
                        RichText::new(format!("All ({total})"))
                            .size(11.5)
                            .strong()
                            .color(if all_sel { pal.accent_text } else { pal.text }),
                    )
                    .fill(if all_sel { pal.accent } else { pal.card })
                    .stroke(if all_sel {
                        Stroke::NONE
                    } else {
                        Stroke::new(1.0, pal.border)
                    })
                    .corner_radius(CornerRadius::same(10))
                    .min_size(vec2(0.0, 22.0));

                    if ui
                        .add(all_btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.selected_date = None;
                        self.dragging_id = None;
                        self.drop_slot = None;
                        self.new_date = Some(today);
                        self.new_date_buf = fmt_date(Some(today));
                    }

                    for (date, count) in tabs {
                        let sel = self.selected_date == Some(date);
                        let is_future = date > today;
                        let label = format!("{} ({count})", date_tab_label(date, today));
                        let txt_col = if sel {
                            pal.accent_text
                        } else if is_future {
                            pal.dim
                        } else {
                            pal.text
                        };
                        let mut rt = RichText::new(label).size(11.5).color(txt_col);
                        if sel {
                            rt = rt.strong();
                        }
                        let btn = egui::Button::new(rt)
                            .fill(if sel { pal.accent } else { pal.card })
                            .stroke(if sel {
                                Stroke::NONE
                            } else {
                                Stroke::new(1.0, pal.border)
                            })
                            .corner_radius(CornerRadius::same(10))
                            .min_size(vec2(0.0, 22.0));

                        let resp = ui.add(btn).on_hover_cursor(CursorIcon::PointingHand);
                        let resp = if is_future {
                            resp.on_hover_text("Scheduled future tasks")
                        } else {
                            resp
                        };
                        if resp.clicked() {
                            self.selected_date = Some(date);
                            self.dragging_id = None;
                            self.drop_slot = None;
                            self.new_date = Some(date);
                            self.new_date_buf = fmt_date(Some(date));
                        }
                    }
                });
            });
    }

    fn filter_chips(&mut self, ui: &mut Ui) {
        for f in Filter::ALL {
            if ui.selectable_label(self.filter == f, f.label()).clicked() {
                self.filter = f;
                self.dragging_id = None;
                self.drop_slot = None;
            }
        }
    }

    /// Two rows laid out bottom-up (the parent layout is bottom-up): the text field sits at
    /// the bottom, the emoji / status / date row right above it.
    fn input_row(&mut self, ui: &mut Ui, pal: Palette) {
        // Bottom row: text + add button.
        ui.horizontal(|ui| {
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
        ui.add_space(4.0);
        // Row above: emoji · status · date for the next task.
        ui.horizontal(|ui| {
            let eb = emoji_button(ui, &pal, &self.new_emoji, "Add an emoji tag");
            egui::Popup::from_toggle_button_response(&eb)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                .align(egui::RectAlign::TOP_START)
                .show(|ui| {
                    ui.set_min_width(190.0);
                    emoji_grid(ui, &pal, &mut self.new_emoji);
                });

            let col = status_color(self.new_status, pal.dark);
            egui::ComboBox::from_id_salt("new_status")
                .width(88.0)
                .selected_text(RichText::new(self.new_status.label()).color(col))
                .show_ui(ui, |ui| {
                    for s in Status::ALL {
                        ui.selectable_value(
                            &mut self.new_status,
                            s,
                            RichText::new(s.label()).color(status_color(s, pal.dark)),
                        );
                    }
                });

            let today = Local::now().date_naive();
            let label = self
                .new_date
                .map(|d| date_label(d, today))
                .unwrap_or_else(|| "No date".to_string());
            let db = ui.add(
                egui::Button::new(RichText::new(format!("📅 {label}")).size(12.5))
                    .min_size(vec2(0.0, 24.0)),
            );
            egui::Popup::from_toggle_button_response(&db)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .align(egui::RectAlign::TOP_START)
                .show(|ui| {
                    ui.set_min_width(200.0);
                    ui.label(RichText::new("Task date").small().color(pal.dim));
                    date_editor(ui, &pal, &mut self.new_date, &mut self.new_date_buf);
                });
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
                            self.dragging_id = None;
                            self.drop_slot = None;
                        }
                    }
                });
            }
        });
    }

    fn task_list(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let can_reorder = self.filter == Filter::All
            && self.selected_date.is_none()
            && self.edit.is_none()
            && self.pending_import.is_none()
            && self.state.tasks.len() > 1;
        if !can_reorder {
            self.dragging_id = None;
            self.drop_slot = None;
        }

        let ids: Vec<u64> = self
            .state
            .tasks
            .iter()
            .filter(|t| {
                self.filter.matches(t)
                    && self.selected_date.is_none_or(|d| t.effective_date() == d)
            })
            .map(|t| t.id)
            .collect();

        // Capture exact list width before entering ScrollArea so no card can ever widen the
        // scroll content or spill into the expanded sidebar.
        let list_w = ui.available_width().max(120.0);
        let mut pending: Option<Action> = None;
        let mut row_rects: Vec<(u64, Rect)> = Vec::with_capacity(ids.len());

        let scroll_out = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Force top-down layout and lock both min and max width to `list_w`.
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_min_width(list_w);
                    ui.set_max_width(list_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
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
                        let Some(task) = self.state.tasks.iter().find(|t| t.id == id).cloned()
                        else {
                            continue;
                        };
                        let (a, rect) = self.task_row(ui, ctx, &task, pal, can_reorder, list_w);
                        if a.is_some() {
                            pending = a;
                        }
                        row_rects.push((id, rect));
                        // Fixed gap between rows: borders never touch or overlap.
                        ui.add_space(6.0);
                    }

                    // Draw drop target indicator line while dragging a task.
                    if let Some(drag_id) = self.dragging_id {
                        ctx.set_cursor_icon(CursorIcon::Grabbing);
                        let pointer_y = ctx
                            .input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
                            .map(|p| p.y);
                        if let (Some(py), false) = (pointer_y, row_rects.is_empty()) {
                            let mut slot = row_rects.len();
                            for (i, (_id, rect)) in row_rects.iter().enumerate() {
                                if py < rect.center().y {
                                    slot = i;
                                    break;
                                }
                            }
                            self.drop_slot = Some(slot);

                            // Only draw the line if the drop slot actually moves the item.
                            let from_idx = row_rects.iter().position(|(id, _)| *id == drag_id);
                            let would_move = from_idx
                                .is_some_and(|f| slot != f && slot != f + 1);
                            if would_move {
                                let y = if slot == 0 {
                                    row_rects[0].1.top() - 3.0
                                } else if slot < row_rects.len() {
                                    (row_rects[slot - 1].1.bottom() + row_rects[slot].1.top())
                                        * 0.5
                                } else {
                                    row_rects.last().unwrap().1.bottom() + 3.0
                                };
                                let x_range = row_rects[0].1.x_range();
                                let p = ui.painter();
                                p.line_segment(
                                    [pos2(x_range.min + 4.0, y), pos2(x_range.max - 4.0, y)],
                                    Stroke::new(2.0, pal.accent),
                                );
                                p.circle_filled(pos2(x_range.min + 4.0, y), 3.0, pal.accent);
                                p.circle_filled(pos2(x_range.max - 4.0, y), 3.0, pal.accent);
                            }
                        }
                    }
                });
            });

        // Gentle auto-scroll when dragging near the top or bottom edge of the scroll viewport.
        if self.dragging_id.is_some() {
            let vp = scroll_out.inner_rect;
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
                let edge = 26.0;
                if pos.y < vp.top() + edge {
                    ui.scroll_with_delta(vec2(0.0, 6.0));
                    ctx.request_repaint();
                } else if pos.y > vp.bottom() - edge {
                    ui.scroll_with_delta(vec2(0.0, -6.0));
                    ctx.request_repaint();
                }
            }
        }

        // Complete the reorder when the mouse button is released.
        if let Some(drag_id) = self.dragging_id {
            let still_down = ctx.input(|i| i.pointer.primary_down());
            if !still_down {
                if let (Some(from_idx), Some(to_slot)) = (
                    self.state.tasks.iter().position(|t| t.id == drag_id),
                    self.drop_slot,
                ) {
                    if self.state.move_task(from_idx, to_slot) {
                        self.persist();
                    }
                }
                self.dragging_id = None;
                self.drop_slot = None;
                ctx.request_repaint();
            }
        }

        if let Some(action) = pending {
            self.apply_action(action);
        }
    }

    /// Edit panel shown in place of a task row: emoji, text, status, date.
    fn edit_panel(&mut self, ui: &mut Ui, pal: Palette, card_w: f32) -> (Option<Action>, Rect) {
        let Some(mut d) = self.edit.take() else {
            return (None, Rect::NOTHING);
        };
        let focus = std::mem::take(&mut self.focus_edit);
        let mut action: Option<Action> = None;

        let inner = Frame::new()
            .fill(pal.card_hover)
            .corner_radius(CornerRadius::same(ROW_RADIUS))
            .inner_margin(Margin::same(9))
            .show(ui, |ui| {
                let inner_w = (card_w - 18.0).max(80.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);

                ui.horizontal(|ui| {
                    let eb = emoji_button(ui, &pal, &d.emoji, "Change emoji");
                    egui::Popup::from_toggle_button_response(&eb)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                        .show(|ui| {
                            ui.set_min_width(190.0);
                            emoji_grid(ui, &pal, &mut d.emoji);
                        });
                    let w = ui.available_width();
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut d.text)
                            .desired_width(w)
                            .margin(vec2(6.0, 4.0)),
                    );
                    if focus {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        action = Some(Action::SaveEdit);
                    }
                });

                ui.add_space(2.0);
                ui.label(RichText::new("Status").small().color(pal.dim));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    for s in Status::ALL {
                        if status_pill(ui, &pal, s, d.status == s).clicked() {
                            d.status = s;
                        }
                    }
                });

                ui.add_space(2.0);
                ui.label(RichText::new("Date").small().color(pal.dim));
                date_editor(ui, &pal, &mut d.date, &mut d.date_buf);

                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let save = egui::Button::new(
                        RichText::new("Save").strong().color(pal.accent_text),
                    )
                    .fill(pal.accent)
                    .min_size(vec2(64.0, 24.0));
                    if ui.add(save).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        action = Some(Action::SaveEdit);
                    }
                    if ui
                        .add(egui::Button::new("Cancel").min_size(vec2(64.0, 24.0)))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        action = Some(Action::CancelEdit);
                    }
                    if d.text.trim().is_empty() {
                        ui.label(RichText::new("Text can't be empty").small().color(pal.danger));
                    }
                });

                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    action = Some(Action::CancelEdit);
                }
            });

        let rect = inner.response.rect;
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(ROW_RADIUS),
            Stroke::new(1.0, pal.accent),
            StrokeKind::Inside,
        );
        if focus {
            ui.scroll_to_rect(rect, Some(Align::Center));
        }
        self.edit = Some(d);
        (action, rect)
    }

    fn task_row(
        &mut self,
        ui: &mut Ui,
        ctx: &Context,
        task: &Task,
        pal: Palette,
        can_reorder: bool,
        card_w: f32,
    ) -> (Option<Action>, Rect) {
        if self.edit.as_ref().is_some_and(|d| d.id == task.id) {
            return self.edit_panel(ui, pal, card_w);
        }

        let mut action: Option<Action> = None;
        let hover_id = ui.make_persistent_id(("row_hover", task.id));
        let was_hover =
            ctx.data(|d| d.get_temp::<bool>(hover_id)).unwrap_or(false) && self.pending_import.is_none();
        let is_dragging = self.dragging_id == Some(task.id);
        let today = Local::now().date_naive();
        let is_future = !task.done && task.is_future(today);

        let sc = status_color(task.status, pal.dark);
        let tinted = task.status != Status::Normal;
        let base = if tinted {
            mix(pal.card, sc, if pal.dark { 0.12 } else { 0.10 })
        } else {
            pal.card
        };
        let fill = if is_dragging {
            mix(base, pal.accent, 0.10)
        } else {
            match (was_hover && self.dragging_id.is_none(), tinted) {
                (false, _) => base,
                (true, true) => mix(base, sc, 0.07),
                (true, false) => pal.card_hover,
            }
        };
        let fill = if is_future && !was_hover {
            mix(pal.bg, fill, 0.72)
        } else {
            fill
        };
        let border = if is_dragging {
            pal.accent
        } else if tinted {
            mix(pal.border, sc, 0.45)
        } else {
            pal.border
        };
        let border = if is_future && !was_hover {
            border.gamma_multiply(0.65)
        } else {
            border
        };

        let left_margin: i8 = if can_reorder { 7 } else { 12 };
        let right_margin: i8 = 8;
        let mut handle_hovered = false;

        let has_chips = tinted || task.date.is_some();
        let v_offset = match (has_chips, self.expanded) {
            (false, false) => 0.0,
            (true, false) => 10.0,
            (false, true) => 8.0,
            (true, true) => 18.0,
        };

        let inner = Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(ROW_RADIUS))
            .inner_margin(Margin { left: left_margin, right: right_margin, top: 8, bottom: 8 })
            .show(ui, |ui| {
                let inner_w = (card_w - left_margin as f32 - right_margin as f32).max(80.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.spacing_mut().item_spacing.x = 6.0;

                let gap = 6.0_f32;
                let handle_w = if can_reorder { 12.0 } else { 0.0 };
                let check_w = 20.0_f32;
                let has_emoji = !task.emoji.is_empty();
                let emoji_w = if has_emoji { 18.0 } else { 0.0 };
                let actions_w = if was_hover && self.dragging_id.is_none() {
                    54.0
                } else {
                    0.0
                };

                let mut used_w = check_w;
                if can_reorder {
                    used_w += handle_w + gap;
                }
                if has_emoji {
                    used_w += emoji_w + gap;
                }
                if actions_w > 0.0 {
                    used_w += actions_w + gap;
                }
                let text_w = (inner_w - used_w).max(60.0);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;

                    if can_reorder {
                        let (_hrect, hresp) = ui.allocate_exact_size(
                            vec2(handle_w, v_offset + 20.0),
                            Sense::click_and_drag(),
                        );
                        handle_hovered = hresp.hovered();
                        let hresp = if is_dragging {
                            hresp.on_hover_cursor(CursorIcon::Grabbing)
                        } else {
                            hresp
                                .on_hover_text("Drag to reorder")
                                .on_hover_cursor(CursorIcon::Grab)
                        };
                        if hresp.drag_started_by(PointerButton::Primary) {
                            self.dragging_id = Some(task.id);
                        }
                    }

                    // Vertically centered round checkbox (locked for future tasks).
                    ui.allocate_ui_with_layout(
                        vec2(check_w, v_offset + 20.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add_space(v_offset);
                            if check_box(ui, task.done, is_future, &pal).clicked() && !is_future {
                                action = Some(Action::Toggle(task.id));
                            }
                        },
                    );

                    if has_emoji {
                        ui.allocate_ui_with_layout(
                            vec2(emoji_w, v_offset + 20.0),
                            Layout::top_down(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_space(v_offset);
                                let (erect, eresp) =
                                    ui.allocate_exact_size(vec2(emoji_w, 20.0), Sense::click());
                                let alpha = if task.done || is_future { 0.55 } else { 1.0 };
                                ui.painter().text(
                                    pos2(erect.center().x, erect.center().y + 0.5),
                                    Align2::CENTER_CENTER,
                                    &task.emoji,
                                    egui::FontId::proportional(14.0),
                                    pal.text.gamma_multiply(alpha),
                                );
                                if eresp.double_clicked() {
                                    action = Some(Action::StartEdit(task.id));
                                }
                            },
                        );
                    }

                    let display_text = task.text.replace(['\r', '\n'], " ");

                    let text_origin = ui.cursor().min;
                    let text_out = ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(Rect::from_min_size(text_origin, vec2(text_w, 10_000.0)))
                            .layout(Layout::top_down(Align::Min)),
                        |ui| {
                            ui.set_min_width(text_w);
                            ui.set_max_width(text_w);
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.add_space(1.0);
                            let mut text = RichText::new(&display_text).size(14.0);
                            text = if task.done {
                                text.strikethrough().color(pal.dim)
                            } else if is_future {
                                text.color(pal.dim)
                            } else {
                                text.color(pal.text)
                            };
                            let label =
                                ui.add(egui::Label::new(text).truncate().sense(Sense::click()));
                            if label.double_clicked() {
                                action = Some(Action::StartEdit(task.id));
                            }

                            if has_chips {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(5.0, 3.0);
                                    let fade = if task.done || is_future { 0.55 } else { 1.0 };
                                    if tinted {
                                        chip(
                                            ui,
                                            task.status.label().to_string(),
                                            sc.gamma_multiply(fade),
                                        );
                                    }
                                    if let Some(d) = task.date {
                                        let overdue = d < today && !task.done;
                                        let col = if overdue {
                                            pal.danger
                                        } else if d == today {
                                            pal.accent
                                        } else {
                                            pal.dim
                                        };
                                        chip(
                                            ui,
                                            format!("📅 {}", date_label(d, today)),
                                            col.gamma_multiply(fade),
                                        );
                                    }
                                });
                            }
                            if self.expanded {
                                let mut meta =
                                    format!("Added {}", task.created_at.format("%d %b, %H:%M"));
                                if let Some(c) = task.completed_at {
                                    meta.push_str(&format!("  ·  Done {}", c.format("%d %b, %H:%M")));
                                }
                                ui.label(RichText::new(meta).size(11.0).color(pal.dim));
                            }
                        },
                    );
                    let _ = text_out;

                    if actions_w > 0.0 {
                        let btn_offset = (v_offset - 3.0).max(0.0);
                        ui.allocate_ui_with_layout(
                            vec2(actions_w, btn_offset + 26.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_space(btn_offset);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if icon_button(
                                        ui,
                                        Icon::Edit,
                                        &pal,
                                        false,
                                        1.0,
                                        "Edit (or double-click)",
                                        false,
                                    )
                                    .clicked()
                                    {
                                        action = Some(Action::StartEdit(task.id));
                                    }
                                    if icon_button(ui, Icon::Close, &pal, false, 1.0, "Delete", true)
                                        .clicked()
                                    {
                                        action = Some(Action::Delete(task.id));
                                    }
                                });
                            },
                        );
                    }
                });
            });

        let rect = inner.response.rect;
        let p = ui.painter();
        if tinted {
            let bar_clip = Rect::from_min_max(rect.min, pos2(rect.min.x + 5.0, rect.max.y));
            let clipped = p.with_clip_rect(bar_clip);
            clipped.rect_filled(
                rect,
                CornerRadius::same(ROW_RADIUS),
                sc.gamma_multiply(if task.done || is_future { 0.45 } else { 1.0 }),
            );
        }
        if can_reorder {
            let grip_alpha = if is_dragging || handle_hovered {
                1.0
            } else if was_hover {
                0.85
            } else {
                0.32
            };
            let grip_col = if is_dragging || handle_hovered {
                pal.accent
            } else {
                pal.dim
            }
            .gamma_multiply(grip_alpha);
            let gc = pos2(rect.left() + left_margin as f32 + 6.0, rect.center().y);
            for dy in [-4.5_f32, 0.0, 4.5] {
                for dx in [-2.0_f32, 2.0] {
                    p.circle_filled(gc + vec2(dx, dy), 1.2, grip_col);
                }
            }
        }
        let stroke_w = if is_dragging { 1.5 } else { 1.0 };
        p.rect_stroke(
            rect,
            CornerRadius::same(ROW_RADIUS),
            Stroke::new(stroke_w, border),
            StrokeKind::Inside,
        );

        let hovered = ui.rect_contains_pointer(rect) && self.pending_import.is_none();
        if hovered != was_hover {
            ctx.data_mut(|d| d.insert_temp(hover_id, hovered));
            ctx.request_repaint();
        }
        (action, rect)
    }

    fn list_pane(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        self.heading(ui, pal);
        if !self.state.tasks.is_empty() {
            ui.add_space(6.0);
            self.date_tabs_bar(ui, pal);
        }
        ui.add_space(4.0);
        if self.notice.is_some() {
            self.notice_banner(ui, ctx, pal);
            ui.add_space(4.0);
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(12.0);
            self.input_row(ui, pal);
            ui.add_space(4.0);
            self.clear_row(ui, pal);
            self.task_list(ui, ctx, pal);
        });
    }

    fn sidebar(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let total = self.state.tasks.len();
        let done = self.state.done_count();
        let active = self.state.active_count();
        let pct = if total == 0 { 0.0 } else { done as f32 / total as f32 };
        let mut want_export = false;
        let mut want_import = false;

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
                ui.label(RichText::new("Backup & Transfer").small().color(pal.dim));
                ui.horizontal(|ui| {
                    let btn_w = ((ui.available_width() - 6.0) * 0.5).max(80.0);
                    let exp = egui::Button::new(RichText::new("📤 Export").size(12.0))
                        .min_size(vec2(btn_w, 26.0));
                    if ui
                        .add_enabled(total > 0, exp)
                        .on_hover_text("Save tasks as tasks.json")
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        want_export = true;
                    }
                    let imp = egui::Button::new(RichText::new("📥 Import").size(12.0))
                        .min_size(vec2(btn_w, 26.0));
                    if ui
                        .add(imp)
                        .on_hover_text("Load tasks from a tasks.json file")
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        want_import = true;
                    }
                });

                ui.add_space(10.0);
                ui.label(
                    RichText::new(
                        "Tips\n• Enter adds a task\n• Switch date tabs at top to view by day\n• Future tasks stay locked until Today\n• Drag ⋮⋮ handle to reorder tasks\n• Double-click a task to edit\n• 📌 keeps the note above other apps",
                    )
                    .small()
                    .color(pal.dim),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("TickyNote v{VERSION}"))
                        .small()
                        .color(pal.dim),
                );
            });

        if want_export {
            self.trigger_export(ctx);
        }
        if want_import {
            self.trigger_import(ctx);
        }
    }

    fn resize_grip(&self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        if self.expanded || self.dragging_id.is_some() || self.pending_import.is_some() {
            return;
        }
        let win = ctx.content_rect();
        let rect = Rect::from_min_max(win.max - vec2(20.0, 20.0), win.max - vec2(2.0, 2.0));
        let resp = ui
            .interact(rect, ui.make_persistent_id("resize_grip"), Sense::drag())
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

        if self.settle_frames > 0 {
            self.settle_frames -= 1;
        } else if self.expanded {
            if let Some(false) = ctx.input(|i| i.viewport().maximized) {
                self.expanded = false;
            }
        }

        self.apply_window_shape(ctx);
        let (outer_margin, radius) = if self.expanded {
            (Margin::ZERO, 0)
        } else if SHAPED {
            (Margin { left: 0, right: 0, top: 1, bottom: 0 }, WINDOW_RADIUS)
        } else {
            (Margin::same(8), WINDOW_RADIUS)
        };

        egui::CentralPanel::default()
            .frame(Frame::NONE.inner_margin(outer_margin))
            .show(root, |ui| {
                let frame_out = Frame::new()
                    .fill(pal.bg)
                    .corner_radius(CornerRadius::same(radius))
                    .stroke(Stroke::new(1.0, pal.border))
                    .shadow(Shadow {
                        offset: [0, 2],
                        blur: 8,
                        spread: 0,
                        color: Color32::from_black_alpha(if self.expanded || SHAPED { 0 } else { 80 }),
                    })
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());

                        self.title_bar(ui, ctx, pal);
                        let pal = Palette::of(self.state.dark_mode);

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
                                self.sidebar(ui, ctx, pal);
                            });
                        } else {
                            self.list_pane(ui, ctx, pal);
                        }
                    });

                if self.pending_import.is_some() {
                    let pal = Palette::of(self.state.dark_mode);
                    self.import_confirm_modal(ui, ctx, pal, frame_out.response.rect);
                } else {
                    self.resize_grip(ui, ctx, pal);
                }
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
    }
}