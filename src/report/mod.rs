//! Executive A4 KPI Report generator with multi-page pagination and sign-off footer.

mod canvas;
mod charts;
mod pdf;

use crate::models::{logo_rgba, Status, Task, VERSION};
use canvas::{
    Canvas, Rgba, ACCENT_GOLD, BLUE, BORDER_LIGHT, CARD_BG, GREEN, INK_DARK, INK_MUTED,
};
use charts::{draw_charts_section, draw_kpi_cards};
use chrono::{Datelike, Duration, Local, NaiveDate};
use pdf::{assemble_pdf, PAGE_H, PAGE_W};
use std::{fs, path::Path};

const MARGIN_X: f32 = 64.0;
const MARGIN_TOP: f32 = 56.0;
const MARGIN_BOTTOM: f32 = 72.0;
const CONTENT_W: f32 = PAGE_W as f32 - MARGIN_X * 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportPeriod {
    Today,
    ThisWeek,
    ThisMonth,
    AllTasks,
}

impl ReportPeriod {
    pub const ALL: [ReportPeriod; 4] = [
        ReportPeriod::Today,
        ReportPeriod::ThisWeek,
        ReportPeriod::ThisMonth,
        ReportPeriod::AllTasks,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ReportPeriod::Today => "Today",
            ReportPeriod::ThisWeek => "This Week",
            ReportPeriod::ThisMonth => "This Month",
            ReportPeriod::AllTasks => "All Tasks",
        }
    }

    pub fn range_text(self, today: NaiveDate) -> String {
        match self {
            ReportPeriod::Today => today.format("%d %b %Y").to_string(),
            ReportPeriod::ThisWeek => {
                let offset = today.weekday().num_days_from_monday() as i64;
                let mon = today - Duration::days(offset);
                let sun = mon + Duration::days(6);
                format!("{} – {}", mon.format("%d %b"), sun.format("%d %b %Y"))
            }
            ReportPeriod::ThisMonth => today.format("%B %Y").to_string(),
            ReportPeriod::AllTasks => "All Recorded Dates".to_string(),
        }
    }

    pub fn matches(self, task: &Task, today: NaiveDate) -> bool {
        let d = task.effective_date();
        match self {
            ReportPeriod::Today => d == today,
            ReportPeriod::ThisWeek => {
                let offset = today.weekday().num_days_from_monday() as i64;
                let mon = today - Duration::days(offset);
                let sun = mon + Duration::days(6);
                d >= mon && d <= sun
            }
            ReportPeriod::ThisMonth => d.year() == today.year() && d.month() == today.month(),
            ReportPeriod::AllTasks => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportScope {
    All,
    CompletedOnly,
    PendingOnly,
}

impl ReportScope {
    pub const ALL: [ReportScope; 3] = [
        ReportScope::All,
        ReportScope::CompletedOnly,
        ReportScope::PendingOnly,
    ];
}

#[derive(Clone, Debug)]
pub struct ReportConfig {
    pub author_name: String,
    pub author_role: String,
    pub author_dept: String,
    pub period: ReportPeriod,
    pub scope: ReportScope,
}

pub fn generate_kpi_pdf(
    path: &Path,
    all_tasks: &[Task],
    config: &ReportConfig,
) -> Result<usize, String> {
    if config.author_name.trim().is_empty() {
        return Err("Prepared by (Full Name) is required for the PDF report.".to_string());
    }

    let today = Local::now().date_naive();
    let generated_at = Local::now().format("%d %b %Y, %H:%M").to_string();

    let period_tasks: Vec<&Task> = all_tasks
        .iter()
        .filter(|t| config.period.matches(t, today))
        .collect();

    let mut canvas = Canvas::new()?;
    let mut encoded_pages: Vec<Vec<u8>> = Vec::new();

    // 1. Header
    let mut y = draw_page_header(&mut canvas, config, today, &generated_at, true);

    // 2. 4 KPI Summary Cards
    let total = period_tasks.len();
    let done_tasks: Vec<&Task> = period_tasks.iter().copied().filter(|t| t.done).collect();
    let pending_tasks: Vec<&Task> = period_tasks.iter().copied().filter(|t| !t.done).collect();

    let on_time_cnt = done_tasks
        .iter()
        .filter(|t| {
            let done_day = t
                .completed_at
                .map(|c| c.date_naive())
                .unwrap_or_else(|| t.effective_date());
            t.date.is_none_or(|due| done_day <= due)
        })
        .count();
    let on_time_pct = if done_tasks.is_empty() {
        0
    } else {
        ((on_time_cnt as f32 / done_tasks.len() as f32) * 100.0).round() as usize
    };
    let overdue_urgent = pending_tasks
        .iter()
        .filter(|t| {
            t.date.is_some_and(|d| d < today)
                || matches!(t.status, Status::High | Status::Urgent)
        })
        .count();

    y = draw_kpi_cards(
        &mut canvas,
        MARGIN_X,
        CONTENT_W,
        y,
        total,
        done_tasks.len(),
        on_time_pct,
        pending_tasks.len(),
        overdue_urgent,
    );
    y += 22.0;

    // 3. Visual Charts (Donut + Daily Productivity Bar Chart)
    y = draw_charts_section(
        &mut canvas,
        MARGIN_X,
        CONTENT_W,
        y,
        &period_tasks,
        config.period,
        today,
    );
    y += 28.0;

    // 4. Structured Task Breakdown Tables
    let show_completed = matches!(config.scope, ReportScope::All | ReportScope::CompletedOnly);
    let show_pending = matches!(config.scope, ReportScope::All | ReportScope::PendingOnly);

    if show_completed {
        y = draw_task_table(
            &mut canvas,
            &mut encoded_pages,
            y,
            config,
            today,
            &generated_at,
            "COMPLETED TASKS",
            GREEN,
            &done_tasks,
            true,
        )?;
        y += 24.0;
    }

    if show_pending {
        y = draw_task_table(
            &mut canvas,
            &mut encoded_pages,
            y,
            config,
            today,
            &generated_at,
            "PENDING & UPCOMING ACTION ITEMS",
            BLUE,
            &pending_tasks,
            false,
        )?;
        y += 24.0;
    }

    // 5. Sign-off Box at bottom of final page
    if y + 130.0 > PAGE_H as f32 - MARGIN_BOTTOM {
        encoded_pages.push(canvas.encode_rgb_flate()?);
        canvas.reset_page();
        y = draw_page_header(&mut canvas, config, today, &generated_at, false);
    }
    draw_sign_off_box(&mut canvas, y, config, today);

    encoded_pages.push(canvas.encode_rgb_flate()?);
    let page_count = encoded_pages.len();
    let pdf_bytes = assemble_pdf(&encoded_pages);

    fs::write(path, pdf_bytes).map_err(|e| format!("Failed to save PDF: {e}"))?;
    Ok(page_count)
}

fn draw_page_header(
    c: &mut Canvas,
    config: &ReportConfig,
    today: NaiveDate,
    generated_at: &str,
    full_header: bool,
) -> f32 {
    let y = MARGIN_TOP;
    c.fill_rounded_rect(MARGIN_X, y, CONTENT_W, 6.0, 3.0, ACCENT_GOLD);

    if !full_header {
        c.draw_text(
            &format!(
                "WORK & KPI PERFORMANCE REPORT  ·  {}",
                config.author_name.trim()
            ),
            MARGIN_X,
            y + 18.0,
            CONTENT_W - 220.0,
            12.0,
            16.0,
            true,
            INK_MUTED,
            true,
        );
        c.draw_text_right(
            &config.period.range_text(today),
            MARGIN_X + CONTENT_W,
            y + 18.0,
            210.0,
            12.0,
            16.0,
            false,
            INK_MUTED,
        );
        return y + 48.0;
    }

    let top = y + 20.0;
    let mut title_x = MARGIN_X;
    if let Some(logo) = logo_rgba(48) {
        c.draw_rgba_image(&logo, 48, 48, MARGIN_X, top + 2.0, 44.0);
        title_x += 56.0;
    }

    c.draw_text(
        "WORK & KPI PERFORMANCE REPORT",
        title_x,
        top,
        620.0,
        22.0,
        28.0,
        true,
        INK_DARK,
        true,
    );
    c.draw_text(
        &format!(
            "Period: {} ({})   ·   Generated: {generated_at}",
            config.period.label(),
            config.period.range_text(today)
        ),
        title_x,
        top + 32.0,
        620.0,
        12.5,
        16.0,
        false,
        INK_MUTED,
        true,
    );

    // Right Identity Card (Prepared by User)
    let id_w = 340.0;
    let id_h = 68.0;
    let id_x = MARGIN_X + CONTENT_W - id_w;
    c.fill_rounded_rect(id_x, top - 4.0, id_w, id_h, 8.0, CARD_BG);
    c.stroke_rounded_rect(id_x, top - 4.0, id_w, id_h, 8.0, 1.2, BORDER_LIGHT);

    c.draw_text(
        "PREPARED BY",
        id_x + 14.0,
        top + 4.0,
        id_w - 28.0,
        10.0,
        13.0,
        true,
        INK_MUTED,
        true,
    );
    c.draw_text(
        config.author_name.trim(),
        id_x + 14.0,
        top + 20.0,
        id_w - 28.0,
        15.0,
        19.0,
        true,
        INK_DARK,
        true,
    );

    let mut meta_parts = Vec::new();
    if !config.author_role.trim().is_empty() {
        meta_parts.push(config.author_role.trim());
    }
    if !config.author_dept.trim().is_empty() {
        meta_parts.push(config.author_dept.trim());
    }
    let meta_line = if meta_parts.is_empty() {
        "TickyNote Workspace".to_string()
    } else {
        meta_parts.join("  ·  ")
    };
    c.draw_text(
        &meta_line,
        id_x + 14.0,
        top + 42.0,
        id_w - 28.0,
        11.5,
        15.0,
        false,
        INK_MUTED,
        true,
    );

    top + id_h + 18.0
}

#[allow(clippy::too_many_arguments)]
fn draw_task_table(
    c: &mut Canvas,
    encoded_pages: &mut Vec<Vec<u8>>,
    mut y: f32,
    config: &ReportConfig,
    today: NaiveDate,
    generated_at: &str,
    section_title: &str,
    badge_color: Rgba,
    tasks: &[&Task],
    is_completed_table: bool,
) -> Result<f32, String> {
    if y + 90.0 > PAGE_H as f32 - MARGIN_BOTTOM {
        encoded_pages.push(c.encode_rgb_flate()?);
        c.reset_page();
        y = draw_page_header(c, config, today, generated_at, false);
    }

    c.fill_rounded_rect(MARGIN_X, y + 2.0, 6.0, 20.0, 3.0, badge_color);
    c.draw_text(
        &format!("{section_title} ({})", tasks.len()),
        MARGIN_X + 16.0,
        y,
        CONTENT_W - 20.0,
        15.5,
        22.0,
        true,
        INK_DARK,
        true,
    );
    y += 30.0;

    y = draw_table_column_header(c, y, is_completed_table);

    if tasks.is_empty() {
        c.fill_rect(MARGIN_X, y, CONTENT_W, 40.0, CARD_BG);
        c.draw_text(
            "No tasks in this category for the selected period.",
            MARGIN_X + 14.0,
            y + 11.0,
            CONTENT_W - 28.0,
            13.0,
            18.0,
            false,
            INK_MUTED,
            true,
        );
        return Ok(y + 40.0);
    }

    let col_num_w = 42.0;
    let col_prio_w = 115.0;
    let col_due_w = 125.0;
    let col_end_w = 155.0;
    let col_desc_w = CONTENT_W - col_num_w - col_prio_w - col_due_w - col_end_w - 36.0;

    for (idx, task) in tasks.iter().enumerate() {
        let clean_title = task.text.replace(['\r', '\n'], " ");
        let (_, text_h) = c.draw_text(
            &clean_title,
            0.0,
            0.0,
            col_desc_w,
            14.0,
            19.0,
            false,
            INK_DARK,
            false,
        );
        let row_h = (text_h + 18.0).max(38.0);

        if y + row_h > PAGE_H as f32 - MARGIN_BOTTOM {
            encoded_pages.push(c.encode_rgb_flate()?);
            c.reset_page();
            y = draw_page_header(c, config, today, generated_at, false);
            c.draw_text(
                &format!("{section_title} (CONTINUED)"),
                MARGIN_X,
                y,
                CONTENT_W,
                14.0,
                18.0,
                true,
                INK_MUTED,
                true,
            );
            y += 24.0;
            y = draw_table_column_header(c, y, is_completed_table);
        }

        if idx % 2 == 1 {
            c.fill_rect(MARGIN_X, y, CONTENT_W, row_h, CARD_BG);
        }
        c.draw_line(
            MARGIN_X,
            y + row_h,
            MARGIN_X + CONTENT_W,
            y + row_h,
            1.0,
            BORDER_LIGHT,
        );

        let text_y = y + 9.0;
        let mut cx = MARGIN_X + 12.0;

        c.draw_text(
            &format!("{}", idx + 1),
            cx,
            text_y,
            col_num_w,
            13.5,
            18.0,
            false,
            INK_MUTED,
            true,
        );
        cx += col_num_w;

        c.draw_text(
            &clean_title,
            cx,
            text_y,
            col_desc_w,
            14.0,
            19.0,
            false,
            INK_DARK,
            true,
        );
        cx += col_desc_w + 12.0;

        let prio_rgb = match task.status {
            Status::Normal => INK_MUTED,
            Status::Low => (22, 150, 80),
            Status::InProgress => (37, 99, 235),
            Status::Medium => (180, 112, 0),
            Status::High => (218, 82, 8),
            Status::Urgent => (210, 35, 35),
            Status::OnHold => (116, 58, 230),
        };
        c.draw_text(
            task.status.label(),
            cx,
            text_y,
            col_prio_w,
            13.0,
            18.0,
            true,
            prio_rgb,
            true,
        );
        cx += col_prio_w;

        let due_str = task
            .date
            .map(|d| d.format("%d %b %Y").to_string())
            .unwrap_or_else(|| "No date".to_string());
        let overdue = !task.done && task.date.is_some_and(|d| d < today);
        c.draw_text(
            &due_str,
            cx,
            text_y,
            col_due_w,
            13.0,
            18.0,
            overdue,
            if overdue { (210, 35, 35) } else { INK_MUTED },
            true,
        );
        cx += col_due_w;

        if is_completed_table {
            let done_date = task.completed_at.map(|d| d.date_naive()).unwrap_or(today);
            let on_time = task.date.is_none_or(|due| done_date <= due);
            let (tag, tag_bg, tag_fg) = if on_time {
                ("ON TIME", (220, 252, 231, 255), (21, 128, 61))
            } else {
                ("LATE", (254, 243, 199, 255), (180, 83, 9))
            };
            c.fill_rounded_rect(cx, text_y - 1.0, 74.0, 20.0, 5.0, tag_bg);
            c.draw_text_centered(tag, cx + 37.0, text_y + 2.0, 70.0, 10.5, 14.0, true, tag_fg);
            c.draw_text(
                &done_date.format("%d %b").to_string(),
                cx + 82.0,
                text_y + 1.0,
                70.0,
                12.0,
                16.0,
                false,
                INK_MUTED,
                true,
            );
        } else {
            let (tag, tag_bg, tag_fg) = if overdue {
                ("OVERDUE", (254, 226, 226, 255), (185, 28, 28))
            } else if task.is_future(today) {
                ("SCHEDULED", (241, 245, 249, 255), (71, 85, 105))
            } else {
                ("ACTIVE", (219, 234, 254, 255), (29, 78, 216))
            };
            c.fill_rounded_rect(cx, text_y - 1.0, 92.0, 20.0, 5.0, tag_bg);
            c.draw_text_centered(tag, cx + 46.0, text_y + 2.0, 88.0, 10.5, 14.0, true, tag_fg);
        }

        y += row_h;
    }

    Ok(y)
}

fn draw_table_column_header(c: &mut Canvas, y: f32, is_completed_table: bool) -> f32 {
    let h = 32.0;
    c.fill_rounded_rect(MARGIN_X, y, CONTENT_W, h, 6.0, (241, 245, 249, 255));

    let col_num_w = 42.0;
    let col_prio_w = 115.0;
    let col_due_w = 125.0;
    let col_end_w = 155.0;
    let col_desc_w = CONTENT_W - col_num_w - col_prio_w - col_due_w - col_end_w - 36.0;

    let ty = y + 8.0;
    let mut cx = MARGIN_X + 12.0;
    c.draw_text("#", cx, ty, col_num_w, 12.0, 16.0, true, INK_MUTED, true);
    cx += col_num_w;
    c.draw_text("TASK DESCRIPTION", cx, ty, col_desc_w, 12.0, 16.0, true, INK_MUTED, true);
    cx += col_desc_w + 12.0;
    c.draw_text("PRIORITY", cx, ty, col_prio_w, 12.0, 16.0, true, INK_MUTED, true);
    cx += col_prio_w;
    c.draw_text("DUE DATE", cx, ty, col_due_w, 12.0, 16.0, true, INK_MUTED, true);
    cx += col_due_w;
    c.draw_text(
        if is_completed_table { "DELIVERY" } else { "STATUS" },
        cx,
        ty,
        col_end_w,
        12.0,
        16.0,
        true,
        INK_MUTED,
        true,
    );

    y + h
}

fn draw_sign_off_box(c: &mut Canvas, y: f32, config: &ReportConfig, today: NaiveDate) {
    let box_h = 112.0;
    c.fill_rounded_rect(MARGIN_X, y, CONTENT_W, box_h, 10.0, CARD_BG);
    c.stroke_rounded_rect(MARGIN_X, y, CONTENT_W, box_h, 10.0, 1.5, BORDER_LIGHT);

    let mid_x = MARGIN_X + CONTENT_W * 0.5;

    c.draw_text(
        "PREPARED BY",
        MARGIN_X + 20.0,
        y + 14.0,
        240.0,
        11.5,
        15.0,
        true,
        INK_MUTED,
        true,
    );
    c.draw_text(
        config.author_name.trim(),
        MARGIN_X + 20.0,
        y + 34.0,
        mid_x - MARGIN_X - 40.0,
        16.0,
        20.0,
        true,
        INK_DARK,
        true,
    );
    c.draw_text(
        &format!("Date: {}", today.format("%d %B %Y")),
        MARGIN_X + 20.0,
        y + 62.0,
        240.0,
        12.5,
        16.0,
        false,
        INK_MUTED,
        true,
    );

    c.draw_text(
        "REVIEWED / APPROVED BY",
        mid_x + 20.0,
        y + 14.0,
        260.0,
        11.5,
        15.0,
        true,
        INK_MUTED,
        true,
    );
    c.draw_line(
        mid_x + 20.0,
        y + 58.0,
        MARGIN_X + CONTENT_W - 24.0,
        y + 58.0,
        1.2,
        (160, 170, 185, 255),
    );
    c.draw_text(
        "Signature & Date",
        mid_x + 20.0,
        y + 66.0,
        200.0,
        12.0,
        15.0,
        false,
        INK_MUTED,
        true,
    );

    c.draw_text_centered(
        &format!("Generated by TickyNote v{VERSION}"),
        PAGE_W as f32 * 0.5,
        PAGE_H as f32 - 44.0,
        360.0,
        11.5,
        15.0,
        false,
        INK_MUTED,
    );
}