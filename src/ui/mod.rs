//! Slint CPU-rendered Enterprise UI controller, bilingual (Khmer/English) support, calendar picker, and non-blocking dialogs.

mod state_bridge;

use crate::{
    models::{AppState, Status, Task, EMOJIS, VERSION},
    report::{generate_kpi_pdf, ReportConfig, ReportPeriod, ReportScope},
};
use chrono::{Datelike, Duration, Local, NaiveDate};
use i_slint_backend_winit::WinitWindowAccessor;
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, SharedString, VecModel};
use state_bridge::{
    build_calendar_days, build_date_tabs, build_task_items, compute_workspace_metrics, date_label,
    format_heading_date, shift_year_month, status_from_index, status_to_index,
};
use std::{
    cell::RefCell,
    fs,
    path::PathBuf,
    rc::Rc,
    sync::mpsc,
    time::{Duration as StdDuration, Instant},
};

slint::include_modules!();

type ImportOutcome = Result<(Vec<Task>, String), String>;

fn language_pref_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));

    base.map(|dir| dir.join("TickyNote").join("lang.txt"))
}

fn load_language_pref() -> bool {
    language_pref_path()
        .and_then(|p| fs::read_to_string(p).ok())
        .is_some_and(|s| s.trim().eq_ignore_ascii_case("km"))
}

fn save_language_pref(is_km: bool) {
    if let Some(path) = language_pref_path() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, if is_km { "km" } else { "en" });
    }
}

struct UiController {
    state: AppState,
    is_km: bool,
    selected_date: Option<NaiveDate>,
    new_date: Option<NaiveDate>,
    edit_id: Option<u64>,
    edit_date: Option<NaiveDate>,
    cal_year: i32,
    cal_month: u32,
    pending_import: Option<(Vec<Task>, String)>,
    import_rx: Option<mpsc::Receiver<ImportOutcome>>,
    notice_until: Option<Instant>,
}

impl UiController {
    fn persist(&self) {
        if let Err(err) = self.state.save() {
            eprintln!("tickynote: failed to save tasks: {err}");
        }
    }

    fn sync_calendar_ui(&self, ui: &AppWindow) {
        let target = if ui.get_date_picker_for_edit() {
            self.edit_date
        } else {
            self.new_date
        };
        let (label, days) = build_calendar_days(self.cal_year, self.cal_month, target, self.is_km);
        ui.set_calendar_month_label(SharedString::from(label));
        ui.set_calendar_days(ModelRc::new(VecModel::from(days)));
    }

    fn apply_picker_target(&mut self, ui: &AppWindow, next_date: Option<NaiveDate>, sync_buf: bool) {
        let today = Local::now().date_naive();
        if let Some(d) = next_date {
            self.cal_year = d.year();
            self.cal_month = d.month();
        }
        if ui.get_date_picker_for_edit() {
            self.edit_date = next_date;
            let lbl = next_date
                .map(|d| date_label(d, today, self.is_km))
                .unwrap_or_else(|| {
                    if self.is_km {
                        "គ្មានកាលបរិច្ឆេទ".to_string()
                    } else {
                        "No date".to_string()
                    }
                });
            ui.set_edit_date_label(SharedString::from(lbl));
        } else {
            self.new_date = next_date;
            let lbl = next_date
                .map(|d| date_label(d, today, self.is_km))
                .unwrap_or_else(|| {
                    if self.is_km {
                        "គ្មានកាលបរិច្ឆេទ".to_string()
                    } else {
                        "No date".to_string()
                    }
                });
            ui.set_new_date_label(SharedString::from(lbl));
        }
        if sync_buf {
            ui.set_picker_date_buf(SharedString::from(
                next_date
                    .map(|d| d.format("%Y-%m-%d").to_string())
                    .unwrap_or_default(),
            ));
        }
        self.sync_calendar_ui(ui);
    }

    fn refresh_ui(&mut self, ui: &AppWindow) {
        let today = Local::now().date_naive();
        ui.set_dark_mode(self.state.dark_mode);
        ui.set_is_khmer(self.is_km);
        ui.set_pinned(self.state.pinned);
        ui.invoke_apply_color_scheme(self.state.dark_mode);

        let total = self.state.tasks.len();
        let done = self.state.done_count();
        let active = self.state.active_count();
        let ratio = if total == 0 { 0.0 } else { done as f32 / total as f32 };
        let metrics = compute_workspace_metrics(&self.state);

        ui.set_heading_date(SharedString::from(format_heading_date(self.is_km)));
        let summary = if self.is_km {
            format!("រួចរាល់ {done}/{total}")
        } else {
            format!("{done}/{total} done")
        };
        ui.set_done_summary(SharedString::from(summary));
        ui.set_progress_ratio(ratio);
        ui.set_total_count(total as i32);
        ui.set_active_count(active as i32);
        ui.set_done_count(done as i32);
        ui.set_added_today_count(self.state.added_today() as i32);
        ui.set_completed_today_count(self.state.completed_today() as i32);
        ui.set_on_time_rate_text(SharedString::from(metrics.on_time_rate_text));
        ui.set_urgent_high_count(metrics.urgent_high);
        ui.set_in_progress_count(metrics.in_progress);
        ui.set_normal_low_count(metrics.normal_low);
        ui.set_on_hold_count(metrics.on_hold);
        ui.set_overdue_count(metrics.overdue);
        ui.set_version_text(SharedString::from(format!("v{VERSION}")));

        let tabs = build_date_tabs(&self.state, &mut self.selected_date, self.is_km);
        ui.set_date_tabs(ModelRc::new(VecModel::from(tabs)));

        let filter_idx = ui.get_filter_index();
        let items = build_task_items(&self.state, filter_idx, self.selected_date, self.is_km);
        ui.set_tasks(ModelRc::new(VecModel::from(items)));

        let can_reorder = filter_idx == 0 && self.selected_date.is_none() && total > 1;
        ui.set_can_reorder(can_reorder);

        let nd_lbl = self
            .new_date
            .map(|d| date_label(d, today, self.is_km))
            .unwrap_or_else(|| {
                if self.is_km {
                    "គ្មានកាលបរិច្ឆេទ".to_string()
                } else {
                    "No date".to_string()
                }
            });
        ui.set_new_date_label(SharedString::from(nd_lbl));
    }

    fn show_notice(&mut self, ui: &AppWindow, text: impl Into<String>, is_error: bool) {
        self.notice_until = Some(Instant::now() + StdDuration::from_secs(4));
        ui.set_notice_text(SharedString::from(text.into()));
        ui.set_notice_is_error(is_error);
        ui.set_notice_visible(true);
    }
}

fn row_height_px(task: &Task, scale: f32, is_wide: bool) -> f32 {
    let has_chips = task.status != Status::Normal || task.date.is_some();
    let base = if has_chips { 60.0 } else { 40.0 };
    base * scale + if is_wide { 14.0 * scale } else { 0.0 }
}

pub fn run(state: AppState) -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let today = Local::now().date_naive();
    let initial_km = load_language_pref();

    let emoji_rows: Vec<ModelRc<SharedString>> = EMOJIS
        .chunks(8)
        .map(|chunk| {
            let row: Vec<SharedString> = chunk.iter().map(|e| SharedString::from(*e)).collect();
            ModelRc::new(VecModel::from(row))
        })
        .collect();
    ui.set_emoji_rows(ModelRc::new(VecModel::from(emoji_rows)));
    ui.set_picker_date_buf(SharedString::from(today.format("%Y-%m-%d").to_string()));

    let ctrl = Rc::new(RefCell::new(UiController {
        state,
        is_km: initial_km,
        selected_date: None,
        new_date: Some(today),
        edit_id: None,
        edit_date: None,
        cal_year: today.year(),
        cal_month: today.month(),
        pending_import: None,
        import_rx: None,
        notice_until: None,
    }));

    {
        let mut c = ctrl.borrow_mut();
        c.refresh_ui(&ui);
        c.sync_calendar_ui(&ui);
    }

    ui.show()?;
    configure_responsive_window(&ui, &ctrl);
    {
        let ui_weak = ui.as_weak();
        let ctrl = Rc::clone(&ctrl);
        slint::Timer::single_shot(StdDuration::from_millis(30), move || {
            if let Some(ui) = ui_weak.upgrade() {
                configure_responsive_window(&ui, &ctrl);
            }
        });
    }

    // ── Thread-safe notice bridge for background workers ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_show_status_notice(move |msg, is_err| {
            if let Some(ui) = ui_weak.upgrade() {
                ctrl.borrow_mut().show_notice(&ui, msg.to_string(), is_err);
            }
        });
    }

    // ── Poll background JSON import channel safely on Main Thread ──
    let import_poll_timer = slint::Timer::default();
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        import_poll_timer.start(
            slint::TimerMode::Repeated,
            StdDuration::from_millis(100),
            move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                let received = {
                    let mut c = ctrl.borrow_mut();
                    match c.import_rx.as_ref().map(|rx| rx.try_recv()) {
                        Some(Ok(outcome)) => {
                            c.import_rx = None;
                            Some(outcome)
                        }
                        Some(Err(mpsc::TryRecvError::Disconnected)) => {
                            c.import_rx = None;
                            None
                        }
                        _ => None,
                    }
                };

                if let Some(outcome) = received {
                    let mut c = ctrl.borrow_mut();
                    let is_km = c.is_km;
                    match outcome {
                        Ok((incoming, fname)) => {
                            if c.state.tasks.is_empty() {
                                let cnt = c.state.replace_tasks(incoming);
                                c.persist();
                                c.refresh_ui(&ui);
                                let msg = if is_km {
                                    format!("បាននាំចូលការងារចំនួន {cnt} ពី {fname}")
                                } else {
                                    format!("Imported {cnt} task(s) from {fname}")
                                };
                                c.show_notice(&ui, msg, false);
                            } else {
                                let summary = if is_km {
                                    format!(
                                        "រកឃើញការងារចំនួន {} ក្នុង \"{fname}\"។ ការបញ្ចូលឆ្លាតវៃនឹងរំលងការងារស្ទួន និងធ្វើបច្ចុប្បន្នភាពការងារដែលរួចរាល់ រីឯការជំនួសនឹងលុបការងារចាស់ទាំង {}។",
                                        incoming.len(),
                                        c.state.tasks.len()
                                    )
                                } else {
                                    format!(
                                        "Found {} task(s) in \"{fname}\". Smart Merge skips duplicates and updates completed tasks; Replace overwrites all {} existing task(s).",
                                        incoming.len(),
                                        c.state.tasks.len()
                                    )
                                };
                                c.pending_import = Some((incoming, fname));
                                ui.set_import_summary(SharedString::from(summary));
                                ui.set_import_modal_open(true);
                            }
                        }
                        Err(err) => {
                            let msg = if is_km {
                                format!("នាំចូលបរាជ័យ៖ {err}")
                            } else {
                                format!("Import failed: {err}")
                            };
                            c.show_notice(&ui, msg, true);
                        }
                    }
                }
            },
        );
    }

    // ── Bilingual Toggle (Khmer / English) ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_toggle_language(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                c.is_km = !c.is_km;
                save_language_pref(c.is_km);
                c.refresh_ui(&ui);
                c.sync_calendar_ui(&ui);
            }
        });
    }

    // ── Theme toggle ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_toggle_theme(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                c.state.dark_mode = !c.state.dark_mode;
                c.persist();
                c.refresh_ui(&ui);
                apply_native_titlebar_theme(&ui, c.state.dark_mode);
            }
        });
    }

    // ── Pin on top ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_toggle_pin(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                c.state.pinned = !c.state.pinned;
                c.persist();
                c.refresh_ui(&ui);
                apply_always_on_top(&ui, c.state.pinned);
            }
        });
    }

    // ── Add Task ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_add_task(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let text = ui.get_new_text().to_string();
                let emoji = ui.get_new_emoji().to_string();
                let status = status_from_index(ui.get_new_status_index());
                let date = c.new_date;
                if c.state.add_task(&text, &emoji, status, date) {
                    ui.set_new_text(SharedString::new());
                    ui.set_new_emoji(SharedString::new());
                    ui.set_new_status_index(0);
                    c.persist();
                    c.refresh_ui(&ui);
                }
            }
        });
    }

    // ── Toggle Done / Delete / Drag-and-Drop Reorder ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_toggle_task(move |id| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                if c.state.toggle(id as u64) {
                    c.persist();
                    c.refresh_ui(&ui);
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_delete_task(move |id| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                c.state.delete(id as u64);
                c.persist();
                c.refresh_ui(&ui);
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_update_drag_slot(move |from_idx, dy_px| {
            if let Some(ui) = ui_weak.upgrade() {
                let c = ctrl.borrow();
                let n = c.state.tasks.len();
                let from = from_idx.max(0) as usize;
                if from >= n || n <= 1 {
                    return;
                }
                let scale = ui.get_current_scale();
                let is_wide = ui.get_current_wide();
                let gap = 7.0 * scale;

                let mut centers = Vec::with_capacity(n);
                let mut cursor_y = 0.0_f32;
                for task in &c.state.tasks {
                    let h = row_height_px(task, scale, is_wide);
                    centers.push(cursor_y + h * 0.5);
                    cursor_y += h + gap;
                }

                let pointer_y = centers[from] + dy_px;
                let mut slot = n;
                for (i, &center) in centers.iter().enumerate() {
                    if pointer_y < center {
                        slot = i;
                        break;
                    }
                }
                ui.set_drop_slot(slot as i32);
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_commit_drag(move |from_idx, to_slot| {
            if let Some(ui) = ui_weak.upgrade() {
                if from_idx < 0 || to_slot < 0 {
                    return;
                }
                let mut c = ctrl.borrow_mut();
                if c.state.move_task(from_idx as usize, to_slot as usize) {
                    c.persist();
                    c.refresh_ui(&ui);
                }
            }
        });
    }

    // ── Edit Modal ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_open_edit(move |id| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let today = Local::now().date_naive();
                let is_km = c.is_km;
                if let Some(t) = c.state.tasks.iter().find(|t| t.id == id as u64).cloned() {
                    c.edit_id = Some(t.id);
                    c.edit_date = t.date;
                    ui.set_edit_emoji(SharedString::from(&t.emoji));
                    ui.set_edit_text(SharedString::from(&t.text));
                    ui.set_edit_status_index(status_to_index(t.status));
                    ui.set_edit_date_label(SharedString::from(
                        t.date
                            .map(|d| date_label(d, today, is_km))
                            .unwrap_or_else(|| {
                                if is_km {
                                    "គ្មានកាលបរិច្ឆេទ".to_string()
                                } else {
                                    "No date".to_string()
                                }
                            }),
                    ));
                    ui.set_edit_open(true);
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_save_edit(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                if let Some(id) = c.edit_id {
                    let emoji = ui.get_edit_emoji().to_string();
                    let text = ui.get_edit_text().to_string();
                    let status = status_from_index(ui.get_edit_status_index());
                    let date = c.edit_date;
                    if c.state.update(id, &emoji, &text, status, date) {
                        c.edit_id = None;
                        ui.set_edit_open(false);
                        c.persist();
                        c.refresh_ui(&ui);
                    }
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_cancel_edit(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ctrl.borrow_mut().edit_id = None;
                ui.set_edit_open(false);
            }
        });
    }

    // ── Date Tabs, Filter & Clear Completed ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_select_date_tab(move |key| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let today = Local::now().date_naive();
                if key.is_empty() {
                    c.selected_date = None;
                    c.new_date = Some(today);
                } else if let Ok(d) = NaiveDate::parse_from_str(key.as_str(), "%Y-%m-%d") {
                    c.selected_date = Some(d);
                    c.new_date = Some(d);
                }
                c.refresh_ui(&ui);
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_select_filter(move |fidx| {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_filter_index(fidx);
                ctrl.borrow_mut().refresh_ui(&ui);
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_clear_completed(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                c.state.clear_completed();
                c.persist();
                c.refresh_ui(&ui);
            }
        });
    }

    // ── Emoji & Interactive Calendar Date Picker ──
    {
        let ui_weak = ui.as_weak();
        ui.on_select_emoji(move |em| {
            if let Some(ui) = ui_weak.upgrade() {
                if ui.get_emoji_picker_for_edit() {
                    ui.set_edit_emoji(em);
                } else {
                    ui.set_new_emoji(em);
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_open_date_picker(move |for_edit| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let today = Local::now().date_naive();
                ui.set_date_picker_for_edit(for_edit);
                let target = if for_edit { c.edit_date } else { c.new_date };
                let anchor = target.unwrap_or(today);
                c.cal_year = anchor.year();
                c.cal_month = anchor.month();
                ui.set_picker_date_buf(SharedString::from(
                    target
                        .map(|d| d.format("%Y-%m-%d").to_string())
                        .unwrap_or_default(),
                ));
                c.sync_calendar_ui(&ui);
                ui.set_date_picker_open(true);
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_step_calendar_month(move |delta| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let (ny, nm) = shift_year_month(c.cal_year, c.cal_month, delta);
                c.cal_year = ny;
                c.cal_month = nm;
                c.sync_calendar_ui(&ui);
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_select_calendar_day(move |date_str| {
            if let Some(ui) = ui_weak.upgrade() {
                if let Ok(d) = NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d") {
                    ctrl.borrow_mut().apply_picker_target(&ui, Some(d), true);
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_step_picker_date(move |delta| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let today = Local::now().date_naive();
                let base = if ui.get_date_picker_for_edit() {
                    c.edit_date.unwrap_or(today)
                } else {
                    c.new_date.unwrap_or(today)
                };
                let next = Some(base + Duration::days(delta as i64));
                c.apply_picker_target(&ui, next, true);
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_apply_picker_date_buf(move |buf| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let trimmed = buf.trim();
                if trimmed.is_empty() {
                    c.apply_picker_target(&ui, None, false);
                } else if let Ok(d) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
                    c.apply_picker_target(&ui, Some(d), false);
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_set_picker_date_preset(move |preset| {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let today = Local::now().date_naive();
                let next = match preset {
                    0 => Some(today),
                    1 => Some(today + Duration::days(1)),
                    2 => Some(today + Duration::days(7)),
                    _ => None,
                };
                c.apply_picker_target(&ui, next, true);
            }
        });
    }

    // ── Non-Blocking JSON Export / Import (Thread-Safe) ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_export_json(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let (state_snapshot, was_pinned, is_km) = {
                let c = ctrl.borrow();
                (c.state.clone(), c.state.pinned, c.is_km)
            };
            if was_pinned {
                apply_always_on_top(&ui, false);
            }
            let ui_thread_weak = ui_weak.clone();
            std::thread::spawn(move || {
                let picked = rfd::FileDialog::new()
                    .set_title("Export TickyNote Tasks")
                    .set_file_name("tasks.json")
                    .add_filter("JSON file", &["json"])
                    .save_file();

                let result = picked.map(|path| {
                    let count = state_snapshot.tasks.len();
                    state_snapshot.export_to(&path).map(|()| {
                        if is_km {
                            format!("បាននាំចេញការងារចំនួន {count} ទៅកាន់ tasks.json")
                        } else {
                            format!("Exported {count} task(s) to tasks.json")
                        }
                    })
                });

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_thread_weak.upgrade() {
                        if was_pinned {
                            apply_always_on_top(&ui, true);
                        }
                        if let Some(res) = result {
                            match res {
                                Ok(msg) => ui.invoke_show_status_notice(msg.into(), false),
                                Err(err) => ui.invoke_show_status_notice(err.into(), true),
                            }
                        }
                    }
                });
            });
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_import_json(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let was_pinned = ctrl.borrow().state.pinned;
            if was_pinned {
                apply_always_on_top(&ui, false);
            }
            let (tx, rx) = mpsc::channel::<ImportOutcome>();
            ctrl.borrow_mut().import_rx = Some(rx);

            let ui_thread_weak = ui_weak.clone();
            std::thread::spawn(move || {
                let picked = rfd::FileDialog::new()
                    .set_title("Import TickyNote Tasks")
                    .add_filter("JSON file", &["json"])
                    .pick_file();

                if let Some(path) = picked {
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("tasks.json")
                        .to_string();
                    let outcome = AppState::load_import_file(&path).map(|tasks| (tasks, fname));
                    let _ = tx.send(outcome);
                }

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_thread_weak.upgrade() {
                        if was_pinned {
                            apply_always_on_top(&ui, true);
                        }
                    }
                });
            });
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_confirm_import_merge(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let is_km = c.is_km;
                if let Some((tasks, _)) = c.pending_import.take() {
                    let rep = c.state.merge_tasks(tasks);
                    c.persist();
                    c.refresh_ui(&ui);
                    ui.set_import_modal_open(false);
                    let msg = if is_km {
                        format!(
                            "បានបញ្ចូល៖ បន្ថែម {} ធ្វើបច្ចុប្បន្នភាព {} រំលង {}",
                            rep.added, rep.updated, rep.skipped
                        )
                    } else {
                        format!(
                            "Merged: {} added, {} updated, {} skipped",
                            rep.added, rep.updated, rep.skipped
                        )
                    };
                    c.show_notice(&ui, msg, false);
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_confirm_import_replace(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                let is_km = c.is_km;
                if let Some((tasks, fname)) = c.pending_import.take() {
                    let cnt = c.state.replace_tasks(tasks);
                    c.selected_date = None;
                    c.persist();
                    c.refresh_ui(&ui);
                    ui.set_import_modal_open(false);
                    let msg = if is_km {
                        format!("បានជំនួសដោយការងារចំនួន {cnt} ពី {fname}")
                    } else {
                        format!("Replaced with {cnt} task(s) from {fname}")
                    };
                    c.show_notice(&ui, msg, false);
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_cancel_import(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ctrl.borrow_mut().pending_import = None;
                ui.set_import_modal_open(false);
            }
        });
    }

    // ── Non-Blocking True-Vector A4 KPI PDF Report Modal (Thread-Safe) ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_open_pdf_modal(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let c = ctrl.borrow();
                ui.set_pdf_name(SharedString::from(&c.state.reporter_name));
                ui.set_pdf_role(SharedString::from(&c.state.reporter_role));
                ui.set_pdf_dept(SharedString::from(&c.state.reporter_dept));
                ui.set_pdf_period_index(1);
                ui.set_pdf_scope_index(0);
                ui.set_pdf_modal_open(true);
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_submit_pdf_export(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let name = ui.get_pdf_name().trim().to_string();
            if name.is_empty() {
                return;
            }
            let role = ui.get_pdf_role().trim().to_string();
            let dept = ui.get_pdf_dept().trim().to_string();
            let period = ReportPeriod::ALL
                .get(ui.get_pdf_period_index().max(0) as usize)
                .copied()
                .unwrap_or(ReportPeriod::ThisWeek);
            let scope = ReportScope::ALL
                .get(ui.get_pdf_scope_index().max(0) as usize)
                .copied()
                .unwrap_or(ReportScope::All);

            ui.set_pdf_modal_open(false);

            let (tasks_snapshot, was_pinned, is_km) = {
                let mut c = ctrl.borrow_mut();
                c.state.reporter_name = name.clone();
                c.state.reporter_role = role.clone();
                c.state.reporter_dept = dept.clone();
                c.persist();
                (c.state.tasks.clone(), c.state.pinned, c.is_km)
            };

            if was_pinned {
                apply_always_on_top(&ui, false);
            }

            let default_fname =
                format!("TickyNote_KPI_Report_{}.pdf", Local::now().format("%Y-%m-%d"));
            let cfg = ReportConfig {
                author_name: name,
                author_role: role,
                author_dept: dept,
                period,
                scope,
                is_km,
            };

            let ui_thread_weak = ui_weak.clone();

            std::thread::spawn(move || {
                let picked = rfd::FileDialog::new()
                    .set_title("Save KPI Report (PDF)")
                    .set_file_name(&default_fname)
                    .add_filter("PDF Document", &["pdf"])
                    .save_file();

                let outcome = picked.map(|path| {
                    let out_name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("report.pdf")
                        .to_string();
                    generate_kpi_pdf(&path, &tasks_snapshot, &cfg).map(|pages| {
                        if is_km {
                            format!("បាននាំចេញរបាយការណ៍ KPI ({pages} ទំព័រ) ទៅកាន់ {out_name}")
                        } else {
                            format!("Exported {pages}-page vector KPI PDF to {out_name}")
                        }
                    })
                });

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui_thread_weak.upgrade() {
                        if was_pinned {
                            apply_always_on_top(&ui, true);
                        }
                        if let Some(res) = outcome {
                            match res {
                                Ok(msg) => ui.invoke_show_status_notice(msg.into(), false),
                                Err(err) => ui.invoke_show_status_notice(err.into(), true),
                            }
                        }
                    }
                });
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_cancel_pdf_modal(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_pdf_modal_open(false);
            }
        });
    }

    // ── Notice Auto-Dismiss Timer ──
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_tick_notice(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let mut c = ctrl.borrow_mut();
                if let Some(until) = c.notice_until {
                    if Instant::now() >= until {
                        c.notice_until = None;
                        ui.set_notice_visible(false);
                    }
                }
            }
        });
    }
    {
        let ctrl = Rc::clone(&ctrl);
        let ui_weak = ui.as_weak();
        ui.on_dismiss_notice(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ctrl.borrow_mut().notice_until = None;
                ui.set_notice_visible(false);
            }
        });
    }

    ui.run()?;
    ctrl.borrow().persist();
    Ok(())
}

/// Computes responsive minimal window size & font scale from the primary monitor's work area
/// and anchors the outer window frame cleanly at the bottom-right corner above the taskbar.
fn configure_responsive_window(ui: &AppWindow, ctrl: &Rc<RefCell<UiController>>) {
    let (dark, pinned) = {
        let c = ctrl.borrow();
        (c.state.dark_mode, c.state.pinned)
    };

    let mut applied = None;
    ui.window().with_winit_window(|winit_win| {
        let scale_factor = winit_win.scale_factor() as f32;
        let (work_left, work_top, work_right, work_bottom) =
            desktop_work_area(winit_win, scale_factor);

        let screen_w = (work_right - work_left).max(800.0);
        let screen_h = (work_bottom - work_top).max(600.0);

        let min_w = (screen_w * 0.25).clamp(385.0, 480.0).round();
        let min_h = (screen_h * 0.62).clamp(520.0, 720.0).round();
        let font_scale = (screen_h / 920.0).clamp(0.95, 1.20);

        let inner_px = winit_win.inner_size();
        let outer_px = winit_win.outer_size();
        let chrome_w = ((outer_px.width.saturating_sub(inner_px.width)) as f32 / scale_factor)
            .clamp(0.0, 32.0);
        let chrome_h = ((outer_px.height.saturating_sub(inner_px.height)) as f32 / scale_factor)
            .clamp(24.0, 64.0);

        let outer_w = min_w + chrome_w;
        let outer_h = min_h + chrome_h;

        let pos_x = (work_right - outer_w - 12.0).max(work_left + 8.0);
        let pos_y = (work_bottom - outer_h - 12.0).max(work_top + 8.0);

        let _ = winit_win.request_inner_size(i_slint_backend_winit::winit::dpi::LogicalSize::new(
            min_w, min_h,
        ));
        winit_win.set_outer_position(i_slint_backend_winit::winit::dpi::LogicalPosition::new(
            pos_x, pos_y,
        ));

        if pinned {
            winit_win.set_window_level(i_slint_backend_winit::winit::window::WindowLevel::AlwaysOnTop);
        }

        applied = Some((min_w, min_h, font_scale, pos_x, pos_y));
    });

    if let Some((min_w, min_h, font_scale, pos_x, pos_y)) = applied {
        ui.set_base_ui_scale(font_scale);
        ui.window().set_size(LogicalSize::new(min_w, min_h));
        ui.window().set_position(LogicalPosition::new(pos_x, pos_y));
    }

    apply_native_titlebar_theme(ui, dark);
}

fn apply_always_on_top(ui: &AppWindow, pinned: bool) {
    ui.window().with_winit_window(|winit_win| {
        use i_slint_backend_winit::winit::window::WindowLevel;
        winit_win.set_window_level(if pinned {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        });
    });
}

#[cfg(windows)]
fn desktop_work_area(
    _winit_win: &i_slint_backend_winit::winit::window::Window,
    scale_factor: f32,
) -> (f32, f32, f32, f32) {
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut Rect, f_win_ini: u32) -> i32;
    }
    let mut r = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };
    unsafe {
        SystemParametersInfoW(0x0030 /* SPI_GETWORKAREA */, 0, &mut r, 0);
    }
    (
        r.left as f32 / scale_factor,
        r.top as f32 / scale_factor,
        r.right as f32 / scale_factor,
        r.bottom as f32 / scale_factor,
    )
}

#[cfg(not(windows))]
fn desktop_work_area(
    winit_win: &i_slint_backend_winit::winit::window::Window,
    scale_factor: f32,
) -> (f32, f32, f32, f32) {
    if let Some(m) = winit_win.current_monitor() {
        let pos = m.position();
        let size = m.size();
        let left = pos.x as f32 / scale_factor;
        let top = pos.y as f32 / scale_factor;
        let right = left + size.width as f32 / scale_factor;
        let bottom = top + (size.height as f32 / scale_factor) - 44.0;
        (left, top, right, bottom)
    } else {
        (0.0, 0.0, 1440.0, 860.0)
    }
}

#[cfg(windows)]
fn apply_native_titlebar_theme(ui: &AppWindow, dark: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attr: u32, val: *const i32, size: u32) -> i32;
    }
    ui.window().with_winit_window(|winit_win| {
        if let Ok(RawWindowHandle::Win32(h)) = winit_win.window_handle().map(|wh| wh.as_raw()) {
            let use_dark: i32 = if dark { 1 } else { 0 };
            unsafe {
                let _ = DwmSetWindowAttribute(h.hwnd.get(), 20, &use_dark, 4);
                let _ = DwmSetWindowAttribute(h.hwnd.get(), 19, &use_dark, 4);
            }
        }
    });
}

#[cfg(not(windows))]
fn apply_native_titlebar_theme(_ui: &AppWindow, _dark: bool) {}