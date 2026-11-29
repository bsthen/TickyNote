//! Bilingual (Khmer / English) Executive True-Vector A4 KPI Report generator with Kantumruy Pro support.

mod charts;
mod fonts;
mod pdf;

use crate::models::{logo_rgba, Status, Task, VERSION};
use charts::{draw_charts_section, draw_kpi_cards};
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use fonts::FontBook;
use pdf::{
    assemble_vector_pdf, Rgba, VectorPage, ACCENT_GOLD, BLUE, BORDER_LIGHT, CARD_BG, GREEN,
    INK_DARK, INK_MUTED, PAGE_H, PAGE_W,
};
use std::{fs, path::Path};

const MARGIN_X: f32 = 32.0;
const MARGIN_TOP: f32 = 28.0;
const MARGIN_BOTTOM: f32 = 36.0;
const CONTENT_W: f32 = PAGE_W - MARGIN_X * 2.0;

const KM_MONTHS: [&str; 12] = [
    "មករា",
    "កុម្ភៈ",
    "មីនា",
    "មេសា",
    "ឧសភា",
    "មិថុនា",
    "កក្កដា",
    "សីហា",
    "កញ្ញា",
    "តុលា",
    "វិច្ឆិកា",
    "ធ្នូ",
];

pub(crate) fn km_month(month: u32) -> &'static str {
    KM_MONTHS[(month.saturating_sub(1) as usize).min(11)]
}

fn format_date_localized(d: NaiveDate, is_km: bool) -> String {
    if is_km {
        format!("{:02} {} {}", d.day(), km_month(d.month()), d.year())
    } else {
        d.format("%d %b %Y").to_string()
    }
}

fn format_short_date_localized(d: NaiveDate, is_km: bool) -> String {
    if is_km {
        format!("{:02} {}", d.day(), km_month(d.month()))
    } else {
        d.format("%d %b").to_string()
    }
}

fn priority_label_localized(status: Status, is_km: bool) -> &'static str {
    if is_km {
        match status {
            Status::Normal => "ធម្មតា",
            Status::Low => "ទាប",
            Status::InProgress => "កំពុងធ្វើ",
            Status::Medium => "មធ្យម",
            Status::High => "ខ្ពស់",
            Status::Urgent => "បន្ទាន់",
            Status::OnHold => "ផ្អាកបណ្ដោះអាសន្ន",
        }
    } else {
        status.label()
    }
}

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

    pub fn label(self, is_km: bool) -> &'static str {
        if is_km {
            match self {
                ReportPeriod::Today => "ថ្ងៃនេះ",
                ReportPeriod::ThisWeek => "សប្តាហ៍នេះ",
                ReportPeriod::ThisMonth => "ខែនេះ",
                ReportPeriod::AllTasks => "ការងារទាំងអស់",
            }
        } else {
            match self {
                ReportPeriod::Today => "Today",
                ReportPeriod::ThisWeek => "This Week",
                ReportPeriod::ThisMonth => "This Month",
                ReportPeriod::AllTasks => "All Tasks",
            }
        }
    }

    pub fn range_text(self, today: NaiveDate, is_km: bool) -> String {
        match self {
            ReportPeriod::Today => format_date_localized(today, is_km),
            ReportPeriod::ThisWeek => {
                let offset = today.weekday().num_days_from_monday() as i64;
                let mon = today - Duration::days(offset);
                let sun = mon + Duration::days(6);
                if is_km {
                    format!(
                        "{:02} {} – {:02} {} {}",
                        mon.day(),
                        km_month(mon.month()),
                        sun.day(),
                        km_month(sun.month()),
                        sun.year()
                    )
                } else {
                    format!("{} – {}", mon.format("%d %b"), sun.format("%d %b %Y"))
                }
            }
            ReportPeriod::ThisMonth => {
                if is_km {
                    format!("{} {}", km_month(today.month()), today.year())
                } else {
                    today.format("%B %Y").to_string()
                }
            }
            ReportPeriod::AllTasks => {
                if is_km {
                    "កាលបរិច្ឆេទដែលបានកត់ត្រាទាំងអស់".to_string()
                } else {
                    "All Recorded Dates".to_string()
                }
            }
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
    pub is_km: bool,
}

pub fn generate_kpi_pdf(
    path: &Path,
    all_tasks: &[Task],
    config: &ReportConfig,
) -> Result<usize, String> {
    let is_km = config.is_km;
    if config.author_name.trim().is_empty() {
        return Err(if is_km {
            "សូមបញ្ចូលឈ្មោះអ្នករៀបចំរបាយការណ៍ជាមុនសិន។".to_string()
        } else {
            "Prepared by (Full Name) is required for the PDF report.".to_string()
        });
    }

    let now = Local::now();
    let today = now.date_naive();
    let generated_at = if is_km {
        format!(
            "{:02} {} {}, {:02}:{:02}",
            now.day(),
            km_month(now.month()),
            now.year(),
            now.hour(),
            now.minute()
        )
    } else {
        now.format("%d %b %Y, %H:%M").to_string()
    };

    let period_tasks: Vec<&Task> = all_tasks
        .iter()
        .filter(|t| config.period.matches(t, today))
        .collect();

    let mut fonts = FontBook::load(is_km)?;
    let logo = logo_rgba(128);
    let has_logo = logo.is_some();

    let mut pages: Vec<VectorPage> = Vec::new();
    let mut page = VectorPage::new();

    // 1. Header
    let mut y = draw_page_header(&mut page, &mut fonts, config, today, &generated_at, true, has_logo);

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
        &mut page,
        &mut fonts,
        MARGIN_X,
        CONTENT_W,
        y,
        total,
        done_tasks.len(),
        on_time_pct,
        pending_tasks.len(),
        overdue_urgent,
        is_km,
    );
    y += 14.0;

    // 3. Visual Charts (Donut + Daily Productivity Bar Chart)
    y = draw_charts_section(
        &mut page,
        &mut fonts,
        MARGIN_X,
        CONTENT_W,
        y,
        &period_tasks,
        config.period,
        today,
        is_km,
    );
    y += 18.0;

    // 4. Structured Task Breakdown Tables
    let show_completed = matches!(config.scope, ReportScope::All | ReportScope::CompletedOnly);
    let show_pending = matches!(config.scope, ReportScope::All | ReportScope::PendingOnly);

    if show_completed {
        let sec_title = if is_km {
            "ការងារដែលបានបញ្ចប់"
        } else {
            "COMPLETED TASKS"
        };
        y = draw_task_table(
            &mut page,
            &mut pages,
            &mut fonts,
            y,
            config,
            today,
            &generated_at,
            sec_title,
            GREEN,
            &done_tasks,
            true,
        );
        y += 16.0;
    }

    if show_pending {
        let sec_title = if is_km {
            "ការងារនៅសល់ និងត្រូវអនុវត្តបន្ត"
        } else {
            "PENDING & UPCOMING ACTION ITEMS"
        };
        y = draw_task_table(
            &mut page,
            &mut pages,
            &mut fonts,
            y,
            config,
            today,
            &generated_at,
            sec_title,
            BLUE,
            &pending_tasks,
            false,
        );
        y += 16.0;
    }

    // 5. Sign-off Box at bottom of final page
    if y + 76.0 > PAGE_H - MARGIN_BOTTOM {
        pages.push(page);
        page = VectorPage::new();
        y = draw_page_header(&mut page, &mut fonts, config, today, &generated_at, false, false);
    }
    draw_sign_off_box(&mut page, &mut fonts, y, config, today);

    pages.push(page);
    let page_count = pages.len();

    let logo_ref = logo.as_deref().map(|bytes| (bytes, 128u32, 128u32));
    let pdf_bytes = assemble_vector_pdf(&pages, &fonts, logo_ref)?;

    fs::write(path, pdf_bytes).map_err(|e| format!("Failed to save PDF: {e}"))?;
    Ok(page_count)
}

fn draw_page_header(
    p: &mut VectorPage,
    fonts: &mut FontBook,
    config: &ReportConfig,
    today: NaiveDate,
    generated_at: &str,
    full_header: bool,
    has_logo: bool,
) -> f32 {
    let is_km = config.is_km;
    let y = MARGIN_TOP;
    p.fill_rounded_rect(MARGIN_X, y, CONTENT_W, 3.5, 1.8, ACCENT_GOLD);

    let report_title = if is_km {
        "របាយការណ៍សមិទ្ធផលការងារ និង KPI"
    } else {
        "WORK & KPI PERFORMANCE REPORT"
    };

    if !full_header {
        p.draw_text(
            fonts,
            &format!("{report_title}  ·  {}", config.author_name.trim()),
            MARGIN_X,
            y + 10.0,
            CONTENT_W - 140.0,
            if is_km { 8.5 } else { 8.0 },
            11.5,
            true,
            INK_MUTED,
            true,
        );
        p.draw_text_right(
            fonts,
            &config.period.range_text(today, is_km),
            MARGIN_X + CONTENT_W,
            y + 10.0,
            135.0,
            if is_km { 8.5 } else { 8.0 },
            11.5,
            false,
            INK_MUTED,
        );
        return y + 28.0;
    }

    let top = y + 12.0;
    let mut title_x = MARGIN_X;
    if has_logo {
        p.draw_logo(MARGIN_X, top + 1.0, 26.0);
        title_x += 34.0;
    }

    p.draw_text(
        fonts,
        report_title,
        title_x,
        top,
        305.0,
        if is_km { 13.0 } else { 13.5 },
        17.5,
        true,
        INK_DARK,
        true,
    );

    let sub_line = if is_km {
        format!(
            "រយៈពេល៖ {} ({})   ·   បង្កើតនៅ៖ {generated_at}",
            config.period.label(true),
            config.period.range_text(today, true)
        )
    } else {
        format!(
            "Period: {} ({})   ·   Generated: {generated_at}",
            config.period.label(false),
            config.period.range_text(today, false)
        )
    };
    p.draw_text(
        fonts,
        &sub_line,
        title_x,
        top + 20.0,
        305.0,
        if is_km { 8.2 } else { 7.8 },
        11.0,
        false,
        INK_MUTED,
        true,
    );

    // Right Identity Card (Prepared by User)
    let id_w = 182.0;
    let id_h = 44.0;
    let id_x = MARGIN_X + CONTENT_W - id_w;
    p.fill_rounded_rect(id_x, top - 2.0, id_w, id_h, 5.0, CARD_BG);
    p.stroke_rounded_rect(id_x, top - 2.0, id_w, id_h, 5.0, 0.8, BORDER_LIGHT);

    p.draw_text(
        fonts,
        if is_km { "រៀបចំដោយ" } else { "PREPARED BY" },
        id_x + 9.0,
        top + 2.0,
        id_w - 18.0,
        if is_km { 7.2 } else { 6.2 },
        9.0,
        true,
        INK_MUTED,
        true,
    );
    p.draw_text(
        fonts,
        config.author_name.trim(),
        id_x + 9.0,
        top + 12.5,
        id_w - 18.0,
        9.5,
        12.5,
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
        if is_km {
            "ប្រព័ន្ធគ្រប់គ្រងការងារ TickyNote".to_string()
        } else {
            "TickyNote Workspace".to_string()
        }
    } else {
        meta_parts.join("  ·  ")
    };
    p.draw_text(
        fonts,
        &meta_line,
        id_x + 9.0,
        top + 26.5,
        id_w - 18.0,
        if is_km { 7.6 } else { 7.2 },
        10.0,
        false,
        INK_MUTED,
        true,
    );

    top + id_h + 12.0
}

#[allow(clippy::too_many_arguments)]
fn draw_task_table(
    page: &mut VectorPage,
    pages: &mut Vec<VectorPage>,
    fonts: &mut FontBook,
    mut y: f32,
    config: &ReportConfig,
    today: NaiveDate,
    generated_at: &str,
    section_title: &str,
    badge_color: Rgba,
    tasks: &[&Task],
    is_completed_table: bool,
) -> f32 {
    let is_km = config.is_km;
    if y + 54.0 > PAGE_H - MARGIN_BOTTOM {
        pages.push(std::mem::replace(page, VectorPage::new()));
        y = draw_page_header(page, fonts, config, today, generated_at, false, false);
    }

    page.fill_rounded_rect(MARGIN_X, y + 1.0, 3.5, 13.0, 1.8, badge_color);
    page.draw_text(
        fonts,
        &format!("{section_title} ({})", tasks.len()),
        MARGIN_X + 10.0,
        y,
        CONTENT_W - 14.0,
        if is_km { 10.0 } else { 9.5 },
        14.0,
        true,
        INK_DARK,
        true,
    );
    y += 19.0;

    y = draw_table_column_header(page, fonts, y, is_completed_table, is_km);

    if tasks.is_empty() {
        page.fill_rect(MARGIN_X, y, CONTENT_W, 25.0, CARD_BG);
        page.draw_text(
            fonts,
            if is_km {
                "មិនមានការងារក្នុងផ្នែកនេះសម្រាប់រយៈពេលដែលបានជ្រើសរើសទេ។"
            } else {
                "No tasks in this category for the selected period."
            },
            MARGIN_X + 10.0,
            y + 6.5,
            CONTENT_W - 20.0,
            if is_km { 8.4 } else { 8.0 },
            11.5,
            false,
            INK_MUTED,
            true,
        );
        return y + 25.0;
    }

    let col_num_w = 22.0;
    let col_prio_w = 78.0;
    let col_due_w = 78.0;
    let col_end_w = 96.0;
    let col_desc_w = CONTENT_W - col_num_w - col_prio_w - col_due_w - col_end_w - 20.0;

    for (idx, task) in tasks.iter().enumerate() {
        let clean_title = task.text.replace(['\r', '\n'], " ");
        let (_, text_h) = page.draw_text(
            fonts,
            &clean_title,
            0.0,
            0.0,
            col_desc_w,
            8.8,
            13.0,
            false,
            INK_DARK,
            false,
        );
        let row_h = (text_h + 11.0).max(24.0);

        if y + row_h > PAGE_H - MARGIN_BOTTOM {
            pages.push(std::mem::replace(page, VectorPage::new()));
            y = draw_page_header(page, fonts, config, today, generated_at, false, false);
            let cont_lbl = if is_km {
                format!("{section_title} (ត)")
            } else {
                format!("{section_title} (CONTINUED)")
            };
            page.draw_text(
                fonts,
                &cont_lbl,
                MARGIN_X,
                y,
                CONTENT_W,
                if is_km { 9.0 } else { 8.5 },
                12.0,
                true,
                INK_MUTED,
                true,
            );
            y += 16.0;
            y = draw_table_column_header(page, fonts, y, is_completed_table, is_km);
        }

        if idx % 2 == 1 {
            page.fill_rect(MARGIN_X, y, CONTENT_W, row_h, CARD_BG);
        }
        page.draw_line(
            MARGIN_X,
            y + row_h,
            MARGIN_X + CONTENT_W,
            y + row_h,
            0.6,
            BORDER_LIGHT,
        );

        let text_y = y + 5.5;
        let mut cx = MARGIN_X + 8.0;

        page.draw_text(
            fonts,
            &format!("{}", idx + 1),
            cx,
            text_y,
            col_num_w,
            8.5,
            12.0,
            false,
            INK_MUTED,
            true,
        );
        cx += col_num_w;

        page.draw_text(
            fonts,
            &clean_title,
            cx,
            text_y,
            col_desc_w,
            8.8,
            13.0,
            false,
            INK_DARK,
            true,
        );
        cx += col_desc_w + 8.0;

        let prio_rgb = match task.status {
            Status::Normal => INK_MUTED,
            Status::Low => (22, 150, 80),
            Status::InProgress => (37, 99, 235),
            Status::Medium => (180, 112, 0),
            Status::High => (218, 82, 8),
            Status::Urgent => (210, 35, 35),
            Status::OnHold => (116, 58, 230),
        };
        page.draw_text(
            fonts,
            priority_label_localized(task.status, is_km),
            cx,
            text_y,
            col_prio_w,
            if is_km { 8.0 } else { 8.2 },
            12.0,
            true,
            prio_rgb,
            true,
        );
        cx += col_prio_w;

        let due_str = task
            .date
            .map(|d| format_date_localized(d, is_km))
            .unwrap_or_else(|| {
                if is_km {
                    "គ្មានកាលបរិច្ឆេទ".to_string()
                } else {
                    "No date".to_string()
                }
            });
        let overdue = !task.done && task.date.is_some_and(|d| d < today);
        page.draw_text(
            fonts,
            &due_str,
            cx,
            text_y,
            col_due_w,
            if is_km { 8.0 } else { 8.2 },
            12.0,
            overdue,
            if overdue { (210, 35, 35) } else { INK_MUTED },
            true,
        );
        cx += col_due_w;

        if is_completed_table {
            let done_date = task.completed_at.map(|d| d.date_naive()).unwrap_or(today);
            let on_time = task.date.is_none_or(|due| done_date <= due);
            let (tag, tag_bg, tag_fg) = if on_time {
                (
                    if is_km { "ទាន់ពេល" } else { "ON TIME" },
                    (220, 252, 231, 255),
                    (21, 128, 61),
                )
            } else {
                (
                    if is_km { "យឺតពេល" } else { "LATE" },
                    (254, 243, 199, 255),
                    (180, 83, 9),
                )
            };
            let badge_w = if is_km { 48.0 } else { 44.0 };
            page.fill_rounded_rect(cx, text_y - 0.5, badge_w, 13.0, 3.0, tag_bg);
            page.draw_text_centered(
                fonts,
                tag,
                cx + badge_w * 0.5,
                text_y + 1.2,
                badge_w - 2.0,
                if is_km { 7.2 } else { 6.5 },
                9.5,
                true,
                tag_fg,
            );
            page.draw_text(
                fonts,
                &format_short_date_localized(done_date, is_km),
                cx + badge_w + 4.0,
                text_y + 0.5,
                44.0,
                if is_km { 7.6 } else { 7.5 },
                10.5,
                false,
                INK_MUTED,
                true,
            );
        } else {
            let (tag, tag_bg, tag_fg) = if overdue {
                (
                    if is_km { "ហួសកំណត់" } else { "OVERDUE" },
                    (254, 226, 226, 255),
                    (185, 28, 28),
                )
            } else if task.is_future(today) {
                (
                    if is_km { "បានកំណត់" } else { "SCHEDULED" },
                    (241, 245, 249, 255),
                    (71, 85, 105),
                )
            } else {
                (
                    if is_km { "កំពុងធ្វើ" } else { "ACTIVE" },
                    (219, 234, 254, 255),
                    (29, 78, 216),
                )
            };
            let badge_w = if is_km { 62.0 } else { 56.0 };
            page.fill_rounded_rect(cx, text_y - 0.5, badge_w, 13.0, 3.0, tag_bg);
            page.draw_text_centered(
                fonts,
                tag,
                cx + badge_w * 0.5,
                text_y + 1.2,
                badge_w - 2.0,
                if is_km { 7.2 } else { 6.5 },
                9.5,
                true,
                tag_fg,
            );
        }

        y += row_h;
    }

    y
}

fn draw_table_column_header(
    p: &mut VectorPage,
    fonts: &mut FontBook,
    y: f32,
    is_completed_table: bool,
    is_km: bool,
) -> f32 {
    let h = 21.0;
    p.fill_rounded_rect(MARGIN_X, y, CONTENT_W, h, 4.0, (241, 245, 249, 255));

    let col_num_w = 22.0;
    let col_prio_w = 78.0;
    let col_due_w = 78.0;
    let col_end_w = 96.0;
    let col_desc_w = CONTENT_W - col_num_w - col_prio_w - col_due_w - col_end_w - 20.0;

    let sz = if is_km { 8.0 } else { 7.2 };
    let ty = y + 5.0;
    let mut cx = MARGIN_X + 8.0;
    p.draw_text(fonts, "#", cx, ty, col_num_w, 7.2, 10.0, true, INK_MUTED, true);
    cx += col_num_w;
    p.draw_text(
        fonts,
        if is_km { "បរិយាយការងារ" } else { "TASK DESCRIPTION" },
        cx,
        ty,
        col_desc_w,
        sz,
        10.5,
        true,
        INK_MUTED,
        true,
    );
    cx += col_desc_w + 8.0;
    p.draw_text(
        fonts,
        if is_km { "អាទិភាព" } else { "PRIORITY" },
        cx,
        ty,
        col_prio_w,
        sz,
        10.5,
        true,
        INK_MUTED,
        true,
    );
    cx += col_prio_w;
    p.draw_text(
        fonts,
        if is_km { "កាលកំណត់" } else { "DUE DATE" },
        cx,
        ty,
        col_due_w,
        sz,
        10.5,
        true,
        INK_MUTED,
        true,
    );
    cx += col_due_w;
    let end_hdr = if is_km {
        if is_completed_table {
            "ការប្រគល់"
        } else {
            "ស្ថានភាព"
        }
    } else if is_completed_table {
        "DELIVERY"
    } else {
        "STATUS"
    };
    p.draw_text(fonts, end_hdr, cx, ty, col_end_w, sz, 10.5, true, INK_MUTED, true);

    y + h
}

fn draw_sign_off_box(
    p: &mut VectorPage,
    fonts: &mut FontBook,
    y: f32,
    config: &ReportConfig,
    today: NaiveDate,
) {
    let is_km = config.is_km;
    let box_h = 68.0;
    p.fill_rounded_rect(MARGIN_X, y, CONTENT_W, box_h, 6.0, CARD_BG);
    p.stroke_rounded_rect(MARGIN_X, y, CONTENT_W, box_h, 6.0, 0.8, BORDER_LIGHT);

    let mid_x = MARGIN_X + CONTENT_W * 0.5;

    p.draw_text(
        fonts,
        if is_km { "រៀបចំដោយ" } else { "PREPARED BY" },
        MARGIN_X + 14.0,
        y + 8.0,
        150.0,
        if is_km { 7.8 } else { 7.0 },
        10.0,
        true,
        INK_MUTED,
        true,
    );
    p.draw_text(
        fonts,
        config.author_name.trim(),
        MARGIN_X + 14.0,
        y + 21.0,
        mid_x - MARGIN_X - 28.0,
        10.5,
        14.0,
        true,
        INK_DARK,
        true,
    );
    let date_line = if is_km {
        format!("កាលបរិច្ឆេទ៖ {}", format_date_localized(today, true))
    } else {
        format!("Date: {}", today.format("%d %B %Y"))
    };
    p.draw_text(
        fonts,
        &date_line,
        MARGIN_X + 14.0,
        y + 39.5,
        180.0,
        if is_km { 8.2 } else { 7.8 },
        10.5,
        false,
        INK_MUTED,
        true,
    );

    p.draw_text(
        fonts,
        if is_km {
            "ត្រួតពិនិត្យ និងអនុម័តដោយ"
        } else {
            "REVIEWED / APPROVED BY"
        },
        mid_x + 14.0,
        y + 8.0,
        190.0,
        if is_km { 7.8 } else { 7.0 },
        10.0,
        true,
        INK_MUTED,
        true,
    );
    p.draw_line(
        mid_x + 14.0,
        y + 37.0,
        MARGIN_X + CONTENT_W - 16.0,
        y + 37.0,
        0.7,
        (160, 170, 185, 255),
    );
    p.draw_text(
        fonts,
        if is_km {
            "ហត្ថលេខា និងកាលបរិច្ឆេទ"
        } else {
            "Signature & Date"
        },
        mid_x + 14.0,
        y + 42.0,
        160.0,
        if is_km { 8.0 } else { 7.5 },
        10.0,
        false,
        INK_MUTED,
        true,
    );

    let footer_txt = if is_km {
        format!("បង្កើតដោយកម្មវិធី TickyNote v{VERSION}")
    } else {
        format!("Generated by TickyNote v{VERSION}")
    };
    p.draw_text_centered(
        fonts,
        &footer_txt,
        PAGE_W * 0.5,
        PAGE_H - 24.0,
        240.0,
        if is_km { 7.8 } else { 7.2 },
        10.0,
        false,
        INK_MUTED,
    );
}