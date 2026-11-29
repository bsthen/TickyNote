//! Bilingual (Khmer / English) Vector KPI summary cards, Donut status chart, and Daily Productivity dual-bar chart.

use super::{
    fonts::FontBook,
    km_month,
    pdf::{
        Rgba, VectorPage, ACCENT_GOLD, BLUE, BORDER_LIGHT, CARD_BG, GREEN, INK_DARK, INK_MUTED,
        ORANGE, PURPLE, RED, SLATE,
    },
    ReportPeriod,
};
use crate::models::{Status, Task};
use chrono::{Datelike, Duration, NaiveDate};
use std::collections::BTreeMap;

const KM_SHORT_WEEKDAYS: [&str; 7] = ["ចន្ទ", "អង្គារ", "ពុធ", "ព្រហ", "សុក្រ", "សៅរ៍", "អាទិត្យ"];

#[allow(clippy::too_many_arguments)]
pub fn draw_kpi_cards(
    p: &mut VectorPage,
    fonts: &mut FontBook,
    margin_x: f32,
    content_w: f32,
    y: f32,
    total: usize,
    done: usize,
    on_time_pct: usize,
    active: usize,
    overdue_urgent: usize,
    is_km: bool,
) -> f32 {
    let gap = 10.0;
    let card_w = (content_w - gap * 3.0) / 4.0;
    let card_h = 64.0;
    let comp_pct = if total == 0 {
        0
    } else {
        ((done as f32 / total as f32) * 100.0).round() as usize
    };

    let cards: [(&str, String, String, Rgba); 4] = if is_km {
        [
            (
                "អត្រាបញ្ចប់ការងារ",
                format!("{comp_pct}%"),
                format!("រួចរាល់ {done} ក្នុងចំណោម {total} ការងារ"),
                GREEN,
            ),
            (
                "បញ្ចប់ទាន់ពេលវេលា",
                if done == 0 {
                    "—".to_string()
                } else {
                    format!("{on_time_pct}%")
                },
                if done == 0 {
                    "មិនទាន់មានការងាររួចរាល់".to_string()
                } else {
                    "ទាន់ ឬមុនកាលកំណត់".to_string()
                },
                BLUE,
            ),
            (
                "កំពុងដំណើរការ / នៅសល់",
                active.to_string(),
                "ការងារដែលត្រូវអនុវត្តបន្ត".to_string(),
                ACCENT_GOLD,
            ),
            (
                "ហួសកាលកំណត់ / បន្ទាន់",
                overdue_urgent.to_string(),
                "ត្រូវការយកចិត្តទុកដាក់បន្ទាន់".to_string(),
                if overdue_urgent > 0 { RED } else { SLATE },
            ),
        ]
    } else {
        [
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
                    "On or before due date".to_string()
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
                "Needs immediate focus".to_string(),
                if overdue_urgent > 0 { RED } else { SLATE },
            ),
        ]
    };

    let title_sz = if is_km { 7.5 } else { 6.5 };
    let sub_sz = if is_km { 7.5 } else { 7.0 };

    for (i, (title, big_val, sub, accent)) in cards.iter().enumerate() {
        let cx = margin_x + (card_w + gap) * i as f32;
        p.fill_rounded_rect(cx, y, card_w, card_h, 6.0, CARD_BG);
        p.stroke_rounded_rect(cx, y, card_w, card_h, 6.0, 0.8, BORDER_LIGHT);
        p.fill_rounded_rect(cx + 8.0, y + 9.0, 2.5, card_h - 18.0, 1.2, *accent);

        p.draw_text(
            fonts,
            title,
            cx + 16.0,
            y + 7.5,
            card_w - 20.0,
            title_sz,
            10.0,
            true,
            INK_MUTED,
            true,
        );
        p.draw_text(
            fonts,
            big_val,
            cx + 16.0,
            y + 20.5,
            card_w - 20.0,
            18.0,
            22.0,
            true,
            INK_DARK,
            true,
        );
        p.draw_text(
            fonts,
            sub,
            cx + 16.0,
            y + 45.0,
            card_w - 20.0,
            sub_sz,
            10.5,
            false,
            INK_MUTED,
            true,
        );
    }

    y + card_h
}

#[allow(clippy::too_many_arguments)]
pub fn draw_charts_section(
    p: &mut VectorPage,
    fonts: &mut FontBook,
    margin_x: f32,
    content_w: f32,
    y: f32,
    tasks: &[&Task],
    period: ReportPeriod,
    today: NaiveDate,
    is_km: bool,
) -> f32 {
    let gap = 12.0;
    let left_w = (content_w - gap) * 0.45;
    let right_w = content_w - gap - left_w;
    let box_h = 166.0;

    // ── Left Card: Task Breakdown Donut Chart ──
    p.fill_rounded_rect(margin_x, y, left_w, box_h, 7.0, CARD_BG);
    p.stroke_rounded_rect(margin_x, y, left_w, box_h, 7.0, 0.8, BORDER_LIGHT);
    p.draw_text(
        fonts,
        if is_km { "ការបែងចែកការងារ" } else { "TASK BREAKDOWN" },
        margin_x + 12.0,
        y + 10.0,
        left_w - 24.0,
        if is_km { 9.2 } else { 8.5 },
        12.0,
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
        .filter(|t| !t.done && matches!(t.status, Status::Normal | Status::Low | Status::Medium))
        .count();

    let segments: [(&str, usize, Rgba); 5] = if is_km {
        [
            ("រួចរាល់", done_cnt, GREEN),
            ("កំពុងធ្វើ", in_prog, BLUE),
            ("ខ្ពស់ / បន្ទាន់", high_urg, ORANGE),
            ("ផ្អាកបណ្ដោះអាសន្ន", on_hold, PURPLE),
            ("ធម្មតា / មធ្យម", normal_low, SLATE),
        ]
    } else {
        [
            ("Completed", done_cnt, GREEN),
            ("In Progress", in_prog, BLUE),
            ("High / Urgent", high_urg, ORANGE),
            ("On Hold", on_hold, PURPLE),
            ("Normal / Medium", normal_low, SLATE),
        ]
    };

    let total = tasks.len().max(1);
    let donut_cx = margin_x + 62.0;
    let donut_cy = y + 94.0;
    let outer_r = 44.0;
    let inner_r = 26.5;

    if tasks.is_empty() {
        p.fill_donut_arc(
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
            p.fill_donut_arc(donut_cx, donut_cy, inner_r, outer_r, angle, angle + sweep, *col);
            angle += sweep;
        }
    }

    let pct = if tasks.is_empty() {
        0
    } else {
        ((done_cnt as f32 / tasks.len() as f32) * 100.0).round() as usize
    };
    p.draw_text_centered(
        fonts,
        &format!("{pct}%"),
        donut_cx,
        donut_cy - 9.0,
        48.0,
        12.0,
        14.0,
        true,
        INK_DARK,
    );
    p.draw_text_centered(
        fonts,
        if is_km { "រួចរាល់" } else { "DONE" },
        donut_cx,
        donut_cy + 5.0,
        44.0,
        if is_km { 7.2 } else { 6.5 },
        9.5,
        true,
        INK_MUTED,
    );

    let leg_x = margin_x + 118.0;
    let mut leg_y = y + 38.0;
    for (label, count, col) in &segments {
        p.fill_rounded_rect(leg_x, leg_y + 2.0, 7.5, 7.5, 1.8, *col);
        p.draw_text(
            fonts,
            &format!("{label}: {count}"),
            leg_x + 12.0,
            leg_y,
            left_w - 134.0,
            if is_km { 8.0 } else { 7.8 },
            11.5,
            false,
            INK_DARK,
            true,
        );
        leg_y += 20.0;
    }

    // ── Right Card: Daily Productivity Bar Chart ──
    let rx = margin_x + left_w + gap;
    p.fill_rounded_rect(rx, y, right_w, box_h, 7.0, CARD_BG);
    p.stroke_rounded_rect(rx, y, right_w, box_h, 7.0, 0.8, BORDER_LIGHT);
    p.draw_text(
        fonts,
        if is_km { "ផលិតភាពប្រចាំថ្ងៃ" } else { "DAILY PRODUCTIVITY" },
        rx + 12.0,
        y + 10.0,
        right_w - 132.0,
        if is_km { 9.2 } else { 8.5 },
        12.0,
        true,
        INK_DARK,
        true,
    );

    let bleg_x = rx + right_w - 118.0;
    p.fill_rounded_rect(bleg_x, y + 12.5, 7.0, 7.0, 1.5, SLATE);
    p.draw_text(
        fonts,
        if is_km { "បានដាក់" } else { "Assigned" },
        bleg_x + 10.0,
        y + 10.5,
        46.0,
        if is_km { 7.8 } else { 7.5 },
        10.5,
        false,
        INK_MUTED,
        true,
    );
    p.fill_rounded_rect(bleg_x + 58.0, y + 12.5, 7.0, 7.0, 1.5, GREEN);
    p.draw_text(
        fonts,
        if is_km { "រួចរាល់" } else { "Completed" },
        bleg_x + 68.0,
        y + 10.5,
        48.0,
        if is_km { 7.8 } else { 7.5 },
        10.5,
        false,
        INK_MUTED,
        true,
    );

    let buckets = build_daily_buckets(tasks, period, today, is_km);
    let max_val = buckets
        .iter()
        .map(|(_, a, d)| (*a).max(*d))
        .max()
        .unwrap_or(1)
        .max(1);

    let plot_x = rx + 28.0;
    let plot_y = y + 40.0;
    let plot_w = right_w - 40.0;
    let plot_h = 100.0;

    let grid_steps = 4usize;
    for s in 0..=grid_steps {
        let frac = s as f32 / grid_steps as f32;
        let gy = plot_y + plot_h * (1.0 - frac);
        p.draw_line(plot_x, gy, plot_x + plot_w, gy, 0.6, BORDER_LIGHT);
        let tick_val = ((max_val as f32) * frac).round() as usize;
        p.draw_text_right(
            fonts,
            &tick_val.to_string(),
            plot_x - 5.0,
            gy - 4.5,
            20.0,
            7.0,
            9.0,
            false,
            INK_MUTED,
        );
    }

    let n = buckets.len().max(1);
    let slot_w = plot_w / n as f32;
    let bar_w = (slot_w * 0.28).clamp(5.0, 14.0);
    let pair_gap = 2.5;

    for (i, (day_lbl, assigned, done_cnt)) in buckets.iter().enumerate() {
        let center_x = plot_x + slot_w * (i as f32 + 0.5);

        let ah = (*assigned as f32 / max_val as f32) * plot_h;
        if ah > 0.3 {
            p.fill_rounded_rect(
                center_x - bar_w - pair_gap * 0.5,
                plot_y + plot_h - ah,
                bar_w,
                ah,
                2.0,
                SLATE,
            );
        }

        let dh = (*done_cnt as f32 / max_val as f32) * plot_h;
        if dh > 0.3 {
            p.fill_rounded_rect(
                center_x + pair_gap * 0.5,
                plot_y + plot_h - dh,
                bar_w,
                dh,
                2.0,
                GREEN,
            );
        }

        p.draw_text_centered(
            fonts,
            day_lbl,
            center_x,
            plot_y + plot_h + 5.0,
            slot_w + 4.0,
            if is_km { 7.5 } else { 7.2 },
            10.0,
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
    is_km: bool,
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
            .map(|(d, (a, c))| {
                let lbl = if is_km {
                    KM_SHORT_WEEKDAYS[d.weekday().num_days_from_monday() as usize].to_string()
                } else {
                    d.format("%a").to_string()
                };
                (lbl, a, c)
            })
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
        .map(|(d, (a, c))| {
            let lbl = if is_km {
                format!("{:02} {}", d.day(), km_month(d.month()))
            } else {
                d.format("%d %b").to_string()
            };
            (lbl, *a, *c)
        })
        .collect()
}