//! Converts Rust `AppState` tasks, date tabs, status colors, and enterprise KPI metrics into Slint UI models.

use super::{DateTabItem, TaskItem};
use crate::models::{AppState, Status, Task};
use chrono::{Local, NaiveDate};
use slint::{Color, SharedString};
use std::{cmp::Reverse, collections::BTreeMap};

pub struct WorkspaceMetrics {
    pub on_time_rate_text: String,
    pub urgent_high: i32,
    pub in_progress: i32,
    pub normal_low: i32,
    pub on_hold: i32,
    pub overdue: i32,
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

pub fn status_from_index(idx: i32) -> Status {
    Status::ALL.get(idx.max(0) as usize).copied().unwrap_or(Status::Normal)
}

pub fn status_to_index(status: Status) -> i32 {
    Status::ALL.iter().position(|s| *s == status).unwrap_or(0) as i32
}

fn status_rgb(status: Status, dark: bool) -> (u8, u8, u8) {
    let (d, l) = match status {
        Status::Normal => ((140, 148, 160), (100, 110, 125)),
        Status::Low => ((70, 194, 133), (22, 150, 80)),
        Status::InProgress => ((96, 165, 250), (37, 99, 235)),
        Status::Medium => ((245, 196, 81), (180, 112, 0)),
        Status::High => ((251, 146, 60), (218, 82, 8)),
        Status::Urgent => ((239, 107, 107), (210, 35, 35)),
        Status::OnHold => ((167, 139, 250), (116, 58, 230)),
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

    let mut out = Vec::with_capacity(sorted.len() + 1);
    out.push(DateTabItem {
        key: SharedString::new(),
        label: SharedString::from(format!("All ({})", state.tasks.len())),
        selected: selected_date.is_none(),
        is_future: false,
    });

    for (d, cnt) in sorted {
        out.push(DateTabItem {
            key: SharedString::from(d.format("%Y-%m-%d").to_string()),
            label: SharedString::from(format!("{} ({cnt})", date_tab_label(d, today))),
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
) -> Vec<TaskItem> {
    let today = Local::now().date_naive();
    let dark = state.dark_mode;
    let bg_rgb = if dark { (24, 27, 32) } else { (245, 243, 237) };
    let card_rgb = if dark { (38, 43, 52) } else { (255, 255, 255) };
    let border_rgb = if dark { (54, 61, 73) } else { (222, 217, 204) };

    state
        .tasks
        .iter()
        .filter(|t| match filter_idx {
            1 => !t.done,
            2 => t.done,
            _ => true,
        })
        .filter(|t| selected_date.is_none_or(|d| t.effective_date() == d))
        .map(|t| to_task_item(t, today, dark, bg_rgb, card_rgb, border_rgb))
        .collect()
}

fn to_task_item(
    task: &Task,
    today: NaiveDate,
    dark: bool,
    bg_rgb: (u8, u8, u8),
    card_rgb: (u8, u8, u8),
    border_rgb: (u8, u8, u8),
) -> TaskItem {
    let locked = !task.done && task.is_future(today);
    let tinted = task.status != Status::Normal;
    let sc = status_rgb(task.status, dark);

    let mut card = if tinted {
        mix_rgb(card_rgb, sc, if dark { 0.11 } else { 0.09 })
    } else {
        card_rgb
    };
    if locked {
        card = mix_rgb(bg_rgb, card, 0.72);
    }

    let border = if tinted {
        mix_rgb(border_rgb, sc, 0.42)
    } else {
        border_rgb
    };

    let (has_date, d_label, d_col) = if let Some(d) = task.date {
        let overdue = d < today && !task.done;
        let col = if overdue {
            if dark { Color::from_rgb_u8(239, 107, 107) } else { Color::from_rgb_u8(214, 69, 69) }
        } else if d == today {
            if dark { Color::from_rgb_u8(245, 196, 81) } else { Color::from_rgb_u8(223, 160, 18) }
        } else if dark {
            Color::from_rgb_u8(139, 148, 163)
        } else {
            Color::from_rgb_u8(110, 117, 130)
        };
        (true, date_label(d, today), col)
    } else {
        (false, String::new(), Color::from_rgb_u8(139, 148, 163))
    };

    let mut meta = format!("Created {}", task.created_at.format("%d %b, %H:%M"));
    if let Some(c) = task.completed_at {
        meta.push_str(&format!("  ·  Completed {}", c.format("%d %b, %H:%M")));
    }

    TaskItem {
        id: task.id as i32,
        text: SharedString::from(task.text.replace(['\r', '\n'], " ")),
        emoji: SharedString::from(&task.emoji),
        done: task.done,
        locked,
        status_label: SharedString::from(task.status.label()),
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