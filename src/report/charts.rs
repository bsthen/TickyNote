//! KPI summary cards, Donut status chart, and Daily Productivity dual-bar chart.

use super::{
    canvas::{
        Canvas, Rgba, ACCENT_GOLD, BLUE, BORDER_LIGHT, CARD_BG, GREEN, INK_DARK, INK_MUTED,
        ORANGE, PURPLE, RED, SLATE,
    },
    ReportPeriod,
};
use crate::models::{Status, Task};
use chrono::{Datelike, Duration, NaiveDate};
use std::collections::BTreeMap;

pub fn draw_kpi_cards(
    c: &mut Canvas,
    margin_x: f32,
    content_w: f32,
    y: f32,
    total: usize,
    done: usize,
    on_time_pct: usize,
    active: usize,
    overdue_urgent: usize,
) -> f32 {
    let gap = 16.0;
    let card_w = (content_w - gap * 3.0) / 4.0;
    let card_h = 104.0;
    let comp_pct = if total == 0 {
        0
    } else {
        ((done as f32 / total as f32) * 100.0).round() as usize
    };

    let cards: [(&str, String, String, Rgba); 4] = [
        (
            "COMPLETION RATE",
            format!("{comp_pct}%"),
            format!("{done} of {total} tasks done"),
            GREEN,
        ),
        (
            "ON-TIME DELIVERY",
            if done == 0 {
                "—".to_string()
            } else {
                format!("{on_time_pct}%")
            },
            if done == 0 {
                "No completed tasks yet".to_string()
            } else {
                "Completed on or before due".to_string()
            },
            BLUE,
        ),
        (
            "ACTIVE / IN PROGRESS",
            active.to_string(),
            "Remaining action items".to_string(),
            ACCENT_GOLD,
        ),
        (
            "OVERDUE / URGENT",
            overdue_urgent.to_string(),
            "Needs immediate attention".to_string(),
            if overdue_urgent > 0 { RED } else { SLATE },
        ),
    ];

    for (i, (title, big_val, sub, accent)) in cards.iter().enumerate() {
        let cx = margin_x + (card_w + gap) * i as f32;
        c.fill_rounded_rect(cx, y, card_w, card_h, 10.0, CARD_BG);
        c.stroke_rounded_rect(cx, y, card_w, card_h, 10.0, 1.5, BORDER_LIGHT);
        c.fill_rounded_rect(cx + 14.0, y + 14.0, 4.0, card_h - 28.0, 2.0, *accent);

        c.draw_text(
            title,
            cx + 28.0,
            y + 14.0,
            card_w - 36.0,
            11.0,
            14.0,
            true,
            INK_MUTED,
            true,
        );
        c.draw_text(
            big_val,
            cx + 28.0,
            y + 34.0,
            card_w - 36.0,
            28.0,
            34.0,
            true,
            INK_DARK,
            true,
        );
        c.draw_text(
            sub,
            cx + 28.0,
            y + 74.0,
            card_w - 36.0,
            11.5,
            15.0,
            false,
            INK_MUTED,
            true,
        );
    }

    y + card_h
}

pub fn draw_charts_section(
    c: &mut Canvas,
    margin_x: f32,
    content_w: f32,
    y: f32,
    tasks: &[&Task],
    period: ReportPeriod,
    today: NaiveDate,
) -> f32 {
    let gap = 18.0;
    let left_w = (content_w - gap) * 0.44;
    let right_w = content_w - gap - left_w;
    let box_h = 268.0;

    // ── Left Card: Task Breakdown Donut Chart ──
    c.fill_rounded_rect(margin_x, y, left_w, box_h, 12.0, CARD_BG);
    c.stroke_rounded_rect(margin_x, y, left_w, box_h, 12.0, 1.5, BORDER_LIGHT);
    c.draw_text(
        "TASK BREAKDOWN",
        margin_x + 20.0,
        y + 16.0,
        left_w - 40.0,
        13.0,
        18.0,
        true,
        INK_DARK,
        true,
    );

    let done_cnt = tasks.iter().filter(|t| t.done).count();
    let in_prog = tasks
        .iter()
        .filter(|t| !t.done && t.status == Status::InProgress)
        .count();
    let high_urg = tasks
        .iter()
        .filter(|t| !t.done && matches!(t.status, Status::High | Status::Urgent))
        .count();
    let on_hold = tasks
        .iter()
        .filter(|t| !t.done && t.status == Status::OnHold)
        .count();
    let normal_low = tasks
        .iter()
        .filter(|t| {
            !t.done && matches!(t.status, Status::Normal | Status::Low | Status::Medium)
        })
        .count();

    let segments: [(&str, usize, Rgba); 5] = [
        ("Completed", done_cnt, GREEN),
        ("In Progress", in_prog, BLUE),
        ("High / Urgent", high_urg, ORANGE),
        ("On Hold", on_hold, PURPLE),
        ("Normal / Medium", normal_low, SLATE),
    ];

    let total = tasks.len().max(1);
    let donut_cx = margin_x + 112.0;
    let donut_cy = y + 150.0;
    let outer_r = 76.0;
    let inner_r = 46.0;

    if tasks.is_empty() {
        c.fill_donut_arc(
            donut_cx,
            donut_cy,
            inner_r,
            outer_r,
            0.0,
            std::f32::consts::TAU,
            BORDER_LIGHT,
        );
    } else {
        let mut angle = -std::f32::consts::FRAC_PI_2;
        for (_, count, col) in &segments {
            if *count == 0 {
                continue;
            }
            let sweep = (*count as f32 / total as f32) * std::f32::consts::TAU;
            c.fill_donut_arc(donut_cx, donut_cy, inner_r, outer_r, angle, angle + sweep, *col);
            angle += sweep;
        }
    }

    let pct = if tasks.is_empty() {
        0
    } else {
        ((done_cnt as f32 / tasks.len() as f32) * 100.0).round() as usize
    };
    c.draw_text_centered(
        &format!("{pct}%"),
        donut_cx,
        donut_cy - 14.0,
        80.0,
        19.0,
        22.0,
        true,
        INK_DARK,
    );
    c.draw_text_centered(
        "DONE",
        donut_cx,
        donut_cy + 8.0,
        70.0,
        10.0,
        13.0,
        true,
        INK_MUTED,
    );

    let leg_x = margin_x + 212.0;
    let mut leg_y = y + 62.0;
    for (label, count, col) in &segments {
        c.fill_rounded_rect(leg_x, leg_y + 3.0, 12.0, 12.0, 3.0, *col);
        c.draw_text(
            &format!("{label}: {count}"),
            leg_x + 20.0,
            leg_y,
            left_w - 224.0,
            12.5,
            18.0,
            false,
            INK_DARK,
            true,
        );
        leg_y += 32.0;
    }

    // ── Right Card: Daily Productivity Bar Chart ──
    let rx = margin_x + left_w + gap;
    c.fill_rounded_rect(rx, y, right_w, box_h, 12.0, CARD_BG);
    c.stroke_rounded_rect(rx, y, right_w, box_h, 12.0, 1.5, BORDER_LIGHT);
    c.draw_text(
        "DAILY PRODUCTIVITY",
        rx + 20.0,
        y + 16.0,
        right_w - 220.0,
        13.0,
        18.0,
        true,
        INK_DARK,
        true,
    );

    let bleg_x = rx + right_w - 196.0;
    c.fill_rounded_rect(bleg_x, y + 20.0, 11.0, 11.0, 2.5, SLATE);
    c.draw_text("Assigned", bleg_x + 16.0, y + 17.0, 75.0, 12.0, 15.0, false, INK_MUTED, true);
    c.fill_rounded_rect(bleg_x + 96.0, y + 20.0, 11.0, 11.0, 2.5, GREEN);
    c.draw_text("Completed", bleg_x + 112.0, y + 17.0, 80.0, 12.0, 15.0, false, INK_MUTED, true);

    let buckets = build_daily_buckets(tasks, period, today);
    let max_val = buckets
        .iter()
        .map(|(_, a, d)| (*a).max(*d))
        .max()
        .unwrap_or(1)
        .max(1);

    let plot_x = rx + 46.0;
    let plot_y = y + 68.0;
    let plot_w = right_w - 66.0;
    let plot_h = 164.0;

    let grid_steps = 4usize;
    for s in 0..=grid_steps {
        let frac = s as f32 / grid_steps as f32;
        let gy = plot_y + plot_h * (1.0 - frac);
        c.draw_line(plot_x, gy, plot_x + plot_w, gy, 1.0, BORDER_LIGHT);
        let tick_val = ((max_val as f32) * frac).round() as usize;
        c.draw_text_right(
            &tick_val.to_string(),
            plot_x - 8.0,
            gy - 7.0,
            34.0,
            11.0,
            14.0,
            false,
            INK_MUTED,
        );
    }

    let n = buckets.len().max(1);
    let slot_w = plot_w / n as f32;
    let bar_w = (slot_w * 0.28).clamp(8.0, 22.0);
    let pair_gap = 4.0;

    for (i, (day_lbl, assigned, done_cnt)) in buckets.iter().enumerate() {
        let center_x = plot_x + slot_w * (i as f32 + 0.5);

        let ah = (*assigned as f32 / max_val as f32) * plot_h;
        if ah > 0.5 {
            c.fill_rounded_rect(
                center_x - bar_w - pair_gap * 0.5,
                plot_y + plot_h - ah,
                bar_w,
                ah,
                3.0,
                SLATE,
            );
        }

        let dh = (*done_cnt as f32 / max_val as f32) * plot_h;
        if dh > 0.5 {
            c.fill_rounded_rect(
                center_x + pair_gap * 0.5,
                plot_y + plot_h - dh,
                bar_w,
                dh,
                3.0,
                GREEN,
            );
        }

        c.draw_text_centered(
            day_lbl,
            center_x,
            plot_y + plot_h + 8.0,
            slot_w + 6.0,
            11.5,
            15.0,
            false,
            INK_MUTED,
        );
    }

    y + box_h
}

fn build_daily_buckets(
    tasks: &[&Task],
    period: ReportPeriod,
    today: NaiveDate,
) -> Vec<(String, usize, usize)> {
    let mut map: BTreeMap<NaiveDate, (usize, usize)> = BTreeMap::new();

    if period == ReportPeriod::ThisWeek {
        let offset = today.weekday().num_days_from_monday() as i64;
        let mon = today - Duration::days(offset);
        for i in 0..7 {
            map.insert(mon + Duration::days(i), (0, 0));
        }
        for t in tasks {
            let eff = t.effective_date();
            if let Some(entry) = map.get_mut(&eff) {
                entry.0 += 1;
            }
            if t.done {
                let d_day = t.completed_at.map(|c| c.date_naive()).unwrap_or(eff);
                if let Some(entry) = map.get_mut(&d_day) {
                    entry.1 += 1;
                }
            }
        }
        return map
            .into_iter()
            .map(|(d, (a, c))| (d.format("%a").to_string(), a, c))
            .collect();
    }

    for t in tasks {
        let eff = t.effective_date();
        map.entry(eff).or_insert((0, 0)).0 += 1;
        if t.done {
            let d_day = t.completed_at.map(|c| c.date_naive()).unwrap_or(eff);
            map.entry(d_day).or_insert((0, 0)).1 += 1;
        }
    }

    if map.is_empty() {
        map.insert(today, (0, 0));
    }

    let all: Vec<(NaiveDate, (usize, usize))> = map.into_iter().collect();
    let slice = if all.len() > 7 {
        &all[all.len() - 7..]
    } else {
        &all[..]
    };

    slice
        .iter()
        .map(|(d, (a, c))| (d.format("%d %b").to_string(), *a, *c))
        .collect()
}