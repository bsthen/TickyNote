//! Main StickyApp controller, window shaping, expanded sidebar, and eframe::App loop.

mod modals;
mod task_list;
mod theme;
mod widgets;

use crate::{
    models::{logo_rgba, AppState, Status, Task, VERSION},
    report::{generate_kpi_pdf, ReportConfig, ReportPeriod, ReportScope},
};
use chrono::{Local, NaiveDate};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, Context, CornerRadius, CursorIcon, Frame, Layout, Margin,
    PointerButton, Rect, RichText, Sense, Shadow, Stroke, TextureHandle, Ui, UiBuilder, Vec2,
    ViewportCommand, WindowLevel,
};
use std::time::{Duration as StdDuration, Instant};
use theme::{apply_theme, Palette};
use widgets::{fmt_date, progress_bar};

/// Compact sticky-note size.
pub const MINIMAL_SIZE: [f32; 2] = [320.0, 460.0];
pub(super) const WINDOW_RADIUS: u8 = 16;
pub(super) const ROW_RADIUS: u8 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Filter {
    All,
    Active,
    Done,
}

impl Filter {
    pub(super) const ALL: [Filter; 3] = [Filter::All, Filter::Active, Filter::Done];

    pub(super) fn label(self) -> &'static str {
        match self {
            Filter::All => "All",
            Filter::Active => "Active",
            Filter::Done => "Done",
        }
    }

    pub(super) fn matches(self, task: &Task) -> bool {
        match self {
            Filter::All => true,
            Filter::Active => !task.done,
            Filter::Done => task.done,
        }
    }
}

pub(super) enum Action {
    Toggle(u64),
    Delete(u64),
    StartEdit(u64),
    SaveEdit,
    CancelEdit,
}

pub(super) struct EditDraft {
    pub id: u64,
    pub emoji: String,
    pub text: String,
    pub status: Status,
    pub date: Option<NaiveDate>,
    pub date_buf: String,
}

pub(super) struct PendingImport {
    pub tasks: Vec<Task>,
    pub file_name: String,
}

pub(super) struct PdfExportDraft {
    pub name: String,
    pub role: String,
    pub dept: String,
    pub period: ReportPeriod,
    pub scope: ReportScope,
    pub focus_name: bool,
}

pub(super) struct Notice {
    pub text: String,
    pub is_error: bool,
    pub until: Instant,
}

pub struct StickyApp {
    pub(super) state: AppState,
    pub(super) input: String,
    pub(super) new_emoji: String,
    pub(super) new_status: Status,
    pub(super) new_date: Option<NaiveDate>,
    pub(super) new_date_buf: String,
    pub(super) edit: Option<EditDraft>,
    pub(super) focus_edit: bool,
    pub(super) filter: Filter,
    pub(super) selected_date: Option<NaiveDate>,
    pub(super) expanded: bool,
    restore_size: Vec2,
    restore_pos: Option<egui::Pos2>,
    placed: bool,
    theme_applied: Option<bool>,
    settle_frames: u8,
    pub(super) logo: Option<TextureHandle>,
    pub(super) dragging_id: Option<u64>,
    pub(super) drop_slot: Option<usize>,
    pub(super) pending_import: Option<PendingImport>,
    pub(super) pdf_modal: Option<PdfExportDraft>,
    pub(super) notice: Option<Notice>,
    #[cfg_attr(not(windows), allow(dead_code))]
    hwnd: isize,
    #[cfg_attr(not(windows), allow(dead_code))]
    shape_applied: Option<(u32, u32, bool)>,
}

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
            pdf_modal: None,
            notice: None,
            hwnd,
            shape_applied: None,
        }
    }

    pub(super) fn persist(&self) {
        if let Err(err) = self.state.save() {
            eprintln!("tickynote: failed to save tasks: {err}");
        }
    }

    pub(super) fn has_modal(&self) -> bool {
        self.pending_import.is_some() || self.pdf_modal.is_some()
    }

    pub(super) fn set_notice(&mut self, ctx: &Context, text: impl Into<String>, is_error: bool) {
        self.notice = Some(Notice {
            text: text.into(),
            is_error,
            until: Instant::now() + StdDuration::from_secs(4),
        });
        ctx.request_repaint_after(StdDuration::from_secs(4));
    }

    pub(super) fn submit_input(&mut self) {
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

    pub(super) fn open_pdf_modal(&mut self, ctx: &Context) {
        let focus_name = self.state.reporter_name.trim().is_empty();
        self.pdf_modal = Some(PdfExportDraft {
            name: self.state.reporter_name.clone(),
            role: self.state.reporter_role.clone(),
            dept: self.state.reporter_dept.clone(),
            period: ReportPeriod::ThisWeek,
            scope: ReportScope::All,
            focus_name,
        });
        ctx.request_repaint();
    }

    pub(super) fn execute_pdf_export(&mut self, ctx: &Context, draft: PdfExportDraft) {
        self.state.reporter_name = draft.name.trim().to_string();
        self.state.reporter_role = draft.role.trim().to_string();
        self.state.reporter_dept = draft.dept.trim().to_string();
        self.persist();

        let default_filename = format!(
            "TickyNote_KPI_Report_{}.pdf",
            Local::now().format("%Y-%m-%d")
        );

        let was_pinned = self.state.pinned;
        if was_pinned {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
        }

        let picked = rfd::FileDialog::new()
            .set_title("Save KPI Report (PDF)")
            .set_file_name(&default_filename)
            .add_filter("PDF Document", &["pdf"])
            .save_file();

        if was_pinned {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        }

        let Some(path) = picked else {
            return;
        };

        let config = ReportConfig {
            author_name: self.state.reporter_name.clone(),
            author_role: self.state.reporter_role.clone(),
            author_dept: self.state.reporter_dept.clone(),
            period: draft.period,
            scope: draft.scope,
        };

        match generate_kpi_pdf(&path, &self.state.tasks, &config) {
            Ok(pages) => {
                let fname = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("report.pdf");
                self.set_notice(
                    ctx,
                    format!("Exported {pages}-page KPI PDF to {fname}"),
                    false,
                );
            }
            Err(err) => {
                self.set_notice(ctx, err, true);
            }
        }
    }

    pub(super) fn trigger_export(&mut self, ctx: &Context) {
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

    pub(super) fn trigger_import(&mut self, ctx: &Context) {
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
        unsafe {
            if self.expanded {
                SetWindowRgn(self.hwnd, 0, 1);
            } else {
                let d = (WINDOW_RADIUS as f32 * 2.0 * ppp).round() as i32;
                let rgn = CreateRoundRectRgn(0, 1, key.0 as i32 + 1, key.1 as i32 + 1, d, d);
                SetWindowRgn(self.hwnd, rgn, 1);
            }
        }
    }

    #[cfg(not(windows))]
    fn apply_window_shape(&mut self, _ctx: &Context) {}

    pub(super) fn toggle_pin(&mut self, ctx: &Context) {
        self.state.pinned = !self.state.pinned;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.state.pinned {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
        self.persist();
    }

    pub(super) fn toggle_theme(&mut self, ctx: &Context) {
        self.state.dark_mode = !self.state.dark_mode;
        apply_theme(ctx, self.state.dark_mode);
        self.theme_applied = Some(self.state.dark_mode);
        self.persist();
        ctx.request_repaint();
    }

    pub(super) fn toggle_expanded(&mut self, ctx: &Context) {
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

    pub(super) fn apply_action(&mut self, action: Action) {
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
        let mut want_pdf = false;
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
                ui.label(RichText::new("Reports & Backup").small().color(pal.dim));

                let full_w = ui.available_width();
                let pdf_btn = egui::Button::new(
                    RichText::new("📊 Export KPI Report (PDF)")
                        .size(12.0)
                        .strong()
                        .color(pal.accent_text),
                )
                .fill(pal.accent)
                .min_size(vec2(full_w, 28.0));
                if ui
                    .add_enabled(total > 0, pdf_btn)
                    .on_hover_text("Generate print-ready A4 KPI report with charts")
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    want_pdf = true;
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let btn_w = ((ui.available_width() - 6.0) * 0.5).max(80.0);
                    let exp = egui::Button::new(RichText::new("📤 Export JSON").size(11.5))
                        .min_size(vec2(btn_w, 25.0));
                    if ui
                        .add_enabled(total > 0, exp)
                        .on_hover_text("Save tasks as tasks.json")
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        want_export = true;
                    }
                    let imp = egui::Button::new(RichText::new("📥 Import JSON").size(11.5))
                        .min_size(vec2(btn_w, 25.0));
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
                        "Tips\n• Enter adds a task\n• Switch date tabs at top to view by day\n• Future tasks stay locked until Today\n• Drag ⋮⋮ handle to reorder tasks\n• Double-click a task to edit",
                    )
                    .small()
                    .color(pal.dim),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("TickyNote v{VERSION}"))
                        .small()
                        .color(pal.dim),
                );
            });

        if want_pdf {
            self.open_pdf_modal(ctx);
        }
        if want_export {
            self.trigger_export(ctx);
        }
        if want_import {
            self.trigger_import(ctx);
        }
    }

    fn resize_grip(&self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        if self.expanded || self.dragging_id.is_some() || self.has_modal() {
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

                let pal = Palette::of(self.state.dark_mode);
                let area = frame_out.response.rect;
                if self.pdf_modal.is_some() {
                    self.pdf_export_modal(ui, ctx, pal, area);
                } else if self.pending_import.is_some() {
                    self.import_confirm_modal(ui, ctx, pal, area);
                } else {
                    self.resize_grip(ui, ctx, pal);
                }
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
    }
}