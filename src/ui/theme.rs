//! Color palette, status highlight colors, date labels, and instant theme switching.

use crate::models::Status;
use chrono::NaiveDate;
use eframe::egui::{self, vec2, Color32, Context, CornerRadius, Shadow, Stroke};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub danger: Color32,
    pub success: Color32,
}

impl Palette {
    pub fn dark() -> Self {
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

    pub fn light() -> Self {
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

    pub fn of(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

/// Highlight colour of a status (darker variants in light mode for readable text).
pub fn status_color(status: Status, dark: bool) -> Color32 {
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
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Text colour on top of a solid `status_color` fill.
pub fn on_status(pal: &Palette) -> Color32 {
    if pal.dark {
        Color32::from_rgb(20, 22, 26)
    } else {
        Color32::WHITE
    }
}

/// "Today", "Tomorrow", "Yesterday", "Sat, 05 Dec" (+ year when it is not the current one).
pub fn date_label(date: NaiveDate, today: NaiveDate) -> String {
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
pub fn date_tab_label(date: NaiveDate, today: NaiveDate) -> String {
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

pub fn apply_theme(ctx: &Context, dark: bool) {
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