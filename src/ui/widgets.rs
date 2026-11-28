//! Reusable custom painted widgets: icons, checkboxes, chips, status pills, emoji picker, and date editor.

use super::theme::{on_status, status_color, Palette};
use crate::models::{Status, EMOJIS};
use chrono::{Duration, Local, NaiveDate};
use eframe::egui::{
    self, vec2, Align2, Color32, CornerRadius, CursorIcon, Frame, Margin, Rect, Response,
    RichText, Sense, Stroke, Ui,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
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
pub fn icon_button(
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

pub fn icon_button_sized(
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
pub fn check_box(ui: &mut Ui, done: bool, locked: bool, pal: &Palette) -> Response {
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
pub fn chip(ui: &mut Ui, text: String, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(0.16))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).color(color));
        });
}

/// Selectable coloured status button used in the edit panel.
pub fn status_pill(ui: &mut Ui, pal: &Palette, status: Status, selected: bool) -> Response {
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
pub fn emoji_button(ui: &mut Ui, pal: &Palette, current: &str, tip: &str) -> Response {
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
pub fn emoji_grid(ui: &mut Ui, pal: &Palette, current: &mut String) -> bool {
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

pub fn parse_date(buf: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(buf.trim(), "%Y-%m-%d").ok()
}

pub fn fmt_date(date: Option<NaiveDate>) -> String {
    date.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

/// Date editor: `<` / `>` step one day, the field accepts `YYYY-MM-DD`, plus quick buttons.
pub fn date_editor(ui: &mut Ui, pal: &Palette, date: &mut Option<NaiveDate>, buf: &mut String) {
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

pub fn progress_bar(ui: &mut Ui, ratio: f32, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), pal.border);
    if ratio > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * ratio.clamp(0.0, 1.0)).max(5.0));
        p.rect_filled(fill, CornerRadius::same(3), pal.accent);
    }
}