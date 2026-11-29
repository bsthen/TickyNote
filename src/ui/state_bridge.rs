//! Converts Rust `AppState` tasks, date tabs, calendar grids, and KPI metrics into bilingual Slint UI models.

use super::{CalendarDayItem, DateTabItem, TaskItem};
use crate::models::{AppState, Status, Task};
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use slint::{Color, SharedString};
use std::{cmp::Reverse, collections::BTreeMap};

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

const KM_WEEKDAYS: [&str; 7] = [
    "អាទិត្យ",
    "ចន្ទ",
    "អង្គារ",
    "ពុធ",
    "ព្រហស្បតិ៍",
    "សុក្រ",
    "សៅរ៍",
];

pub struct WorkspaceMetrics {
    pub on_time_rate_text: String,
    pub urgent_high: i32,
    pub in_progress: i32,
    pub normal_low: i32,
    pub on_hold: i32,
    pub overdue: i32,
}

pub fn format_heading_date(is_km: bool) -> String {
    let now = Local::now();
    if is_km {
        let wd = KM_WEEKDAYS[now.weekday().num_days_from_sunday() as usize];
        let month = KM_MONTHS[(now.month() - 1) as usize];
        format!("ថ្ងៃ{wd}, {:02} {month}", now.day())
    } else {
        now.format("%A, %d %b").to_string()
    }
}

pub fn shift_year_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total_months = year * 12 + (month as i32 - 1) + delta;
    let new_year = total_months.div_euclid(12);
    let new_month = (total_months.rem_euclid(12) + 1) as u32;
    (new_year, new_month)
}

pub fn build_calendar_days(
    year: i32,
    month: u32,
    selected: Option<NaiveDate>,
    is_km: bool,
) -> (String, Vec<CalendarDayItem>) {
    let today = Local::now().date_naive();
    let first_day = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(today);
    let label = if is_km {
        format!("{} {}", KM_MONTHS[(month - 1) as usize], year)
    } else {
        first_day.format("%B %Y").to_string()
    };
    let offset = first_day.weekday().num_days_from_sunday() as i64;
    let grid_start = first_day - Duration::days(offset);

    let mut days = Vec::with_capacity(42);
    for i in 0..42 {
        let d = grid_start + Duration::days(i);
        days.push(CalendarDayItem {
            day: d.day() as i32,
            date_str: SharedString::from(d.format("%Y-%m-%d").to_string()),
            in_month: d.month() == month && d.year() == year,
            is_today: d == today,
            is_selected: selected == Some(d),
        });
    }
    (label, days)
}

pub fn compute_workspace_metrics(state: &AppState) -> WorkspaceMetrics {
    let today = Local::now().date_naive();
    let done_tasks: Vec<&Task> = state.tasks.iter().filter(|t| t.done).collect();
    let active_tasks: Vec<&Task> = state.tasks.iter().filter(|t| !t.done).collect();

    let on_time_rate_text = if done_tasks.is_empty() {
        "—".to_string()
    } else {
        let on_time = done_tasks
            .iter()
            .filter(|t| {
                let done_day = t
                    .completed_at
                    .map(|c| c.date_naive())
                    .unwrap_or_else(|| t.effective_date());
                t.date.is_none_or(|due| done_day <= due)
            })
            .count();
        let pct = ((on_time as f32 / done_tasks.len() as f32) * 100.0).round() as usize;
        format!("{pct}%")
    };

    let urgent_high = active_tasks
        .iter()
        .filter(|t| matches!(t.status, Status::Urgent | Status::High))
        .count() as i32;
    let in_progress = active_tasks
        .iter()
        .filter(|t| t.status == Status::InProgress)
        .count() as i32;
    let normal_low = active_tasks
        .iter()
        .filter(|t| matches!(t.status, Status::Normal | Status::Low | Status::Medium))
        .count() as i32;
    let on_hold = active_tasks
        .iter()
        .filter(|t| t.status == Status::OnHold)
        .count() as i32;
    let overdue = active_tasks
        .iter()
        .filter(|t| t.date.is_some_and(|d| d < today))
        .count() as i32;

    WorkspaceMetrics {
        on_time_rate_text,
        urgent_high,
        in_progress,
        normal_low,
        on_hold,
        overdue,
    }
}

pub fn date_label(date: NaiveDate, today: NaiveDate, is_km: bool) -> String {
    if is_km {
        let month = KM_MONTHS[(date.month() - 1) as usize];
        let wd = KM_WEEKDAYS[date.weekday().num_days_from_sunday() as usize];
        match (date - today).num_days() {
            0 => "ថ្ងៃនេះ".to_string(),
            1 => "ថ្ងៃស្អែក".to_string(),
            -1 => "ម្សិលមិញ".to_string(),
            _ if date.year() == today.year() => format!("{wd}, {:02} {month}", date.day()),
            _ => format!("{:02} {month} {}", date.day(), date.year()),
        }
    } else {
        match (date - today).num_days() {
            0 => "Today".to_string(),
            1 => "Tomorrow".to_string(),
            -1 => "Yesterday".to_string(),
            _ if date.year() == today.year() => date.format("%a, %d %b").to_string(),
            _ => date.format("%d %b %Y").to_string(),
        }
    }
}

pub fn date_tab_label(date: NaiveDate, today: NaiveDate, is_km: bool) -> String {
    if is_km {
        let month = KM_MONTHS[(date.month() - 1) as usize];
        match (date - today).num_days() {
            0 => "ថ្ងៃនេះ".to_string(),
            1 => "ថ្ងៃស្អែក".to_string(),
            -1 => "ម្សិលមិញ".to_string(),
            _ if date.year() == today.year() => format!("{:02} {month}", date.day()),
            _ => format!("{:02} {month} {}", date.day(), date.year()),
        }
    } else {
        match (date - today).num_days() {
            0 => "Today".to_string(),
            1 => "Tomorrow".to_string(),
            -1 => "Yesterday".to_string(),
            _ if date.year() == today.year() => date.format("%d %b").to_string(),
            _ => date.format("%d %b %y").to_string(),
        }
    }
}

pub fn status_label_localized(status: Status, is_km: bool) -> &'static str {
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

pub fn status_from_index(idx: i32) -> Status {
    Status::ALL.get(idx.max(0) as usize).copied().unwrap_or(Status::Normal)
}

pub fn status_to_index(status: Status) -> i32 {
    Status::ALL.iter().position(|s| *s == status).unwrap_or(0) as i32
}

fn status_rgb(status: Status, dark: bool) -> (u8, u8, u8) {
    let (d, l) = match status {
        Status::Normal => ((161, 161, 170), (113, 113, 122)),
        Status::Low => ((74, 222, 128), (22, 163, 74)),
        Status::InProgress => ((96, 165, 250), (37, 99, 235)),
        Status::Medium => ((251, 191, 36), (180, 112, 0)),
        Status::High => ((251, 146, 60), (217, 119, 6)),
        Status::Urgent => ((248, 113, 113), (220, 38, 38)),
        Status::OnHold => ((192, 132, 252), (124, 58, 237)),
    };
    if dark { d } else { l }
}

fn mix_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

pub fn build_date_tabs(
    state: &AppState,
    selected_date: &mut Option<NaiveDate>,
    is_km: bool,
) -> Vec<DateTabItem> {
    if state.tasks.is_empty() {
        *selected_date = None;
        return Vec::new();
    }

    let today = Local::now().date_naive();
    let mut counts: BTreeMap<NaiveDate, usize> = BTreeMap::new();
    for t in &state.tasks {
        *counts.entry(t.effective_date()).or_insert(0) += 1;
    }

    if selected_date.is_some_and(|d| !counts.contains_key(&d)) {
        *selected_date = None;
    }

    let mut sorted: Vec<(NaiveDate, usize)> = counts.into_iter().collect();
    sorted.sort_by_key(|(d, _)| {
        if *d == today {
            (0u8, *d, Reverse(*d))
        } else if *d > today {
            (1u8, *d, Reverse(today))
        } else {
            (2u8, today, Reverse(*d))
        }
    });

    let all_prefix = if is_km { "ទាំងអស់" } else { "All" };
    let mut out = Vec::with_capacity(sorted.len() + 1);
    out.push(DateTabItem {
        key: SharedString::new(),
        label: SharedString::from(format!("{all_prefix} ({})", state.tasks.len())),
        selected: selected_date.is_none(),
        is_future: false,
    });

    for (d, cnt) in sorted {
        out.push(DateTabItem {
            key: SharedString::from(d.format("%Y-%m-%d").to_string()),
            label: SharedString::from(format!("{} ({cnt})", date_tab_label(d, today, is_km))),
            selected: *selected_date == Some(d),
            is_future: d > today,
        });
    }
    out
}

pub fn build_task_items(
    state: &AppState,
    filter_idx: i32,
    selected_date: Option<NaiveDate>,
    is_km: bool,
) -> Vec<TaskItem> {
    let today = Local::now().date_naive();
    let dark = state.dark_mode;
    let bg_rgb = if dark { (9, 9, 11) } else { (250, 250, 250) };
    let card_rgb = if dark { (24, 24, 27) } else { (255, 255, 255) };
    let border_rgb = if dark { (39, 39, 42) } else { (228, 228, 231) };

    state
        .tasks
        .iter()
        .filter(|t| match filter_idx {
            1 => !t.done,
            2 => t.done,
            _ => true,
        })
        .filter(|t| selected_date.is_none_or(|d| t.effective_date() == d))
        .map(|t| to_task_item(t, today, dark, is_km, bg_rgb, card_rgb, border_rgb))
        .collect()
}

fn to_task_item(
    task: &Task,
    today: NaiveDate,
    dark: bool,
    is_km: bool,
    bg_rgb: (u8, u8, u8),
    card_rgb: (u8, u8, u8),
    border_rgb: (u8, u8, u8),
) -> TaskItem {
    let locked = !task.done && task.is_future(today);
    let tinted = task.status != Status::Normal;
    let sc = status_rgb(task.status, dark);

    let mut card = if tinted {
        mix_rgb(card_rgb, sc, if dark { 0.08 } else { 0.06 })
    } else {
        card_rgb
    };
    if locked {
        card = mix_rgb(bg_rgb, card, 0.72);
    }

    let border = if tinted {
        mix_rgb(border_rgb, sc, 0.38)
    } else {
        border_rgb
    };

    let (has_date, d_label, d_col) = if let Some(d) = task.date {
        let overdue = d < today && !task.done;
        let col = if overdue {
            if dark { Color::from_rgb_u8(248, 113, 113) } else { Color::from_rgb_u8(220, 38, 38) }
        } else if d == today {
            if dark { Color::from_rgb_u8(250, 250, 250) } else { Color::from_rgb_u8(24, 24, 27) }
        } else if dark {
            Color::from_rgb_u8(161, 161, 170)
        } else {
            Color::from_rgb_u8(113, 113, 122)
        };
        (true, date_label(d, today, is_km), col)
    } else {
        (false, String::new(), Color::from_rgb_u8(161, 161, 170))
    };

    let meta = if is_km {
        let cm = KM_MONTHS[(task.created_at.month() - 1) as usize];
        let mut s = format!(
            "បង្កើត {:02} {cm}, {:02}:{:02}",
            task.created_at.day(),
            task.created_at.hour(),
            task.created_at.minute()
        );
        if let Some(c) = task.completed_at {
            let dm = KM_MONTHS[(c.month() - 1) as usize];
            s.push_str(&format!(
                "  ·  រួចរាល់ {:02} {dm}, {:02}:{:02}",
                c.day(),
                c.hour(),
                c.minute()
            ));
        }
        s
    } else {
        let mut s = format!("Created {}", task.created_at.format("%d %b, %H:%M"));
        if let Some(c) = task.completed_at {
            s.push_str(&format!("  ·  Completed {}", c.format("%d %b, %H:%M")));
        }
        s
    };

    TaskItem {
        id: task.id as i32,
        text: SharedString::from(task.text.replace(['\r', '\n'], " ")),
        emoji: SharedString::from(&task.emoji),
        done: task.done,
        locked,
        status_label: SharedString::from(status_label_localized(task.status, is_km)),
        has_status: tinted,
        status_color: Color::from_rgb_u8(sc.0, sc.1, sc.2),
        card_tint: Color::from_rgb_u8(card.0, card.1, card.2),
        border_tint: Color::from_rgb_u8(border.0, border.1, border.2),
        date_label: SharedString::from(d_label),
        has_date,
        date_color: d_col,
        meta_text: SharedString::from(meta),
    }
}