//! Dynamic date tabs, task list, drag-and-drop reordering, task rows, inline edit panel, and input bar.

use super::{
    theme::{date_label, date_tab_label, mix, status_color, Palette},
    widgets::{
        check_box, chip, date_editor, emoji_button, emoji_grid, fmt_date, icon_button,
        progress_bar, status_pill, Icon,
    },
    Action, Filter, StickyApp, ROW_RADIUS,
};
use crate::models::{Status, Task};
use chrono::{Local, NaiveDate};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Context, CornerRadius, CursorIcon, Frame, Key, Layout,
    Margin, PointerButton, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder,
};
use std::{cmp::Reverse, collections::BTreeMap};

impl StickyApp {
    pub(super) fn heading(&self, ui: &mut Ui, pal: Palette) {
        let total = self.state.tasks.len();
        let done = self.state.done_count();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(Local::now().format("%A, %d %b").to_string())
                    .size(17.0)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{done}/{total} done")).small().color(pal.dim));
            });
        });
        progress_bar(ui, if total == 0 { 0.0 } else { done as f32 / total as f32 }, &pal);
    }

    /// Dynamic horizontal scrollable date tabs showing ONLY dates that have tasks:
    /// `All (N)` -> `Today` -> upcoming dates (asc) -> past dates (desc, newest first).
    pub(super) fn date_tabs_bar(&mut self, ui: &mut Ui, pal: Palette) {
        if self.state.tasks.is_empty() {
            self.selected_date = None;
            return;
        }

        let today = Local::now().date_naive();
        let mut counts: BTreeMap<NaiveDate, usize> = BTreeMap::new();
        for t in &self.state.tasks {
            *counts.entry(t.effective_date()).or_insert(0) += 1;
        }

        if self.selected_date.is_some_and(|d| !counts.contains_key(&d)) {
            self.selected_date = None;
        }

        let mut tabs: Vec<(NaiveDate, usize)> = counts.into_iter().collect();
        tabs.sort_by_key(|(d, _)| {
            if *d == today {
                (0u8, *d, Reverse(*d))
            } else if *d > today {
                (1u8, *d, Reverse(today))
            } else {
                (2u8, today, Reverse(*d))
            }
        });

        let total = self.state.tasks.len();
        egui::ScrollArea::horizontal()
            .id_salt("date_tabs")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    let all_sel = self.selected_date.is_none();
                    let all_btn = egui::Button::new(
                        RichText::new(format!("All ({total})"))
                            .size(11.5)
                            .strong()
                            .color(if all_sel { pal.accent_text } else { pal.text }),
                    )
                    .fill(if all_sel { pal.accent } else { pal.card })
                    .stroke(if all_sel {
                        Stroke::NONE
                    } else {
                        Stroke::new(1.0, pal.border)
                    })
                    .corner_radius(CornerRadius::same(10))
                    .min_size(vec2(0.0, 22.0));

                    if ui
                        .add(all_btn)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.selected_date = None;
                        self.dragging_id = None;
                        self.drop_slot = None;
                        self.new_date = Some(today);
                        self.new_date_buf = fmt_date(Some(today));
                    }

                    for (date, count) in tabs {
                        let sel = self.selected_date == Some(date);
                        let is_future = date > today;
                        let label = format!("{} ({count})", date_tab_label(date, today));
                        let txt_col = if sel {
                            pal.accent_text
                        } else if is_future {
                            pal.dim
                        } else {
                            pal.text
                        };
                        let mut rt = RichText::new(label).size(11.5).color(txt_col);
                        if sel {
                            rt = rt.strong();
                        }
                        let btn = egui::Button::new(rt)
                            .fill(if sel { pal.accent } else { pal.card })
                            .stroke(if sel {
                                Stroke::NONE
                            } else {
                                Stroke::new(1.0, pal.border)
                            })
                            .corner_radius(CornerRadius::same(10))
                            .min_size(vec2(0.0, 22.0));

                        let resp = ui.add(btn).on_hover_cursor(CursorIcon::PointingHand);
                        let resp = if is_future {
                            resp.on_hover_text("Scheduled future tasks")
                        } else {
                            resp
                        };
                        if resp.clicked() {
                            self.selected_date = Some(date);
                            self.dragging_id = None;
                            self.drop_slot = None;
                            self.new_date = Some(date);
                            self.new_date_buf = fmt_date(Some(date));
                        }
                    }
                });
            });
    }

    pub(super) fn filter_chips(&mut self, ui: &mut Ui) {
        for f in Filter::ALL {
            if ui.selectable_label(self.filter == f, f.label()).clicked() {
                self.filter = f;
                self.dragging_id = None;
                self.drop_slot = None;
            }
        }
    }

    pub(super) fn input_row(&mut self, ui: &mut Ui, pal: Palette) {
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 26.0 - ui.spacing().item_spacing.x).max(40.0);
            let edit = egui::TextEdit::singleline(&mut self.input)
                .hint_text("Add a task…")
                .desired_width(w)
                .margin(vec2(8.0, 6.0));
            let r = ui.add(edit);
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let add = icon_button(ui, Icon::Add, &pal, true, 1.0, "Add task (Enter)", false);
            if enter || add.clicked() {
                self.submit_input();
                r.request_focus();
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let eb = emoji_button(ui, &pal, &self.new_emoji, "Add an emoji tag");
            egui::Popup::from_toggle_button_response(&eb)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                .align(egui::RectAlign::TOP_START)
                .show(|ui| {
                    ui.set_min_width(190.0);
                    emoji_grid(ui, &pal, &mut self.new_emoji);
                });

            let col = status_color(self.new_status, pal.dark);
            egui::ComboBox::from_id_salt("new_status")
                .width(88.0)
                .selected_text(RichText::new(self.new_status.label()).color(col))
                .show_ui(ui, |ui| {
                    for s in Status::ALL {
                        ui.selectable_value(
                            &mut self.new_status,
                            s,
                            RichText::new(s.label()).color(status_color(s, pal.dark)),
                        );
                    }
                });

            let today = Local::now().date_naive();
            let label = self
                .new_date
                .map(|d| date_label(d, today))
                .unwrap_or_else(|| "No date".to_string());
            let db = ui.add(
                egui::Button::new(RichText::new(format!("📅 {label}")).size(12.5))
                    .min_size(vec2(0.0, 24.0)),
            );
            egui::Popup::from_toggle_button_response(&db)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .align(egui::RectAlign::TOP_START)
                .show(|ui| {
                    ui.set_min_width(200.0);
                    ui.label(RichText::new("Task date").small().color(pal.dim));
                    date_editor(ui, &pal, &mut self.new_date, &mut self.new_date_buf);
                });
        });
    }

    pub(super) fn clear_row(&mut self, ui: &mut Ui, pal: Palette) {
        let done = self.state.done_count();
        ui.horizontal(|ui| {
            let btn = egui::Button::new(
                RichText::new(format!("Clear completed ({done})")).small().color(pal.dim),
            )
            .frame(false);
            if ui
                .add_enabled(done > 0, btn)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                self.state.clear_completed();
                self.persist();
            }
            if !self.expanded {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for f in Filter::ALL.into_iter().rev() {
                        if ui.selectable_label(self.filter == f, f.label()).clicked() {
                            self.filter = f;
                            self.dragging_id = None;
                            self.drop_slot = None;
                        }
                    }
                });
            }
        });
    }

    pub(super) fn task_list(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let can_reorder = self.filter == Filter::All
            && self.selected_date.is_none()
            && self.edit.is_none()
            && !self.has_modal()
            && self.state.tasks.len() > 1;
        if !can_reorder {
            self.dragging_id = None;
            self.drop_slot = None;
        }

        let ids: Vec<u64> = self
            .state
            .tasks
            .iter()
            .filter(|t| {
                self.filter.matches(t)
                    && self.selected_date.is_none_or(|d| t.effective_date() == d)
            })
            .map(|t| t.id)
            .collect();

        let list_w = ui.available_width().max(120.0);
        let mut pending: Option<Action> = None;
        let mut row_rects: Vec<(u64, Rect)> = Vec::with_capacity(ids.len());

        let scroll_out = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_min_width(list_w);
                    ui.set_max_width(list_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if ids.is_empty() {
                        ui.add_space(36.0);
                        ui.vertical_centered(|ui| {
                            let msg = if self.state.tasks.is_empty() {
                                "No tasks yet.\nType below and press Enter."
                            } else {
                                "Nothing in this view."
                            };
                            ui.label(RichText::new(msg).color(pal.dim));
                        });
                    }
                    for id in ids {
                        let Some(task) = self.state.tasks.iter().find(|t| t.id == id).cloned()
                        else {
                            continue;
                        };
                        let (a, rect) = self.task_row(ui, ctx, &task, pal, can_reorder, list_w);
                        if a.is_some() {
                            pending = a;
                        }
                        row_rects.push((id, rect));
                        ui.add_space(6.0);
                    }

                    if let Some(drag_id) = self.dragging_id {
                        ctx.set_cursor_icon(CursorIcon::Grabbing);
                        let pointer_y = ctx
                            .input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()))
                            .map(|p| p.y);
                        if let (Some(py), false) = (pointer_y, row_rects.is_empty()) {
                            let mut slot = row_rects.len();
                            for (i, (_id, rect)) in row_rects.iter().enumerate() {
                                if py < rect.center().y {
                                    slot = i;
                                    break;
                                }
                            }
                            self.drop_slot = Some(slot);

                            let from_idx = row_rects.iter().position(|(id, _)| *id == drag_id);
                            let would_move = from_idx
                                .is_some_and(|f| slot != f && slot != f + 1);
                            if would_move {
                                let y = if slot == 0 {
                                    row_rects[0].1.top() - 3.0
                                } else if slot < row_rects.len() {
                                    (row_rects[slot - 1].1.bottom() + row_rects[slot].1.top())
                                        * 0.5
                                } else {
                                    row_rects.last().unwrap().1.bottom() + 3.0
                                };
                                let x_range = row_rects[0].1.x_range();
                                let p = ui.painter();
                                p.line_segment(
                                    [pos2(x_range.min + 4.0, y), pos2(x_range.max - 4.0, y)],
                                    Stroke::new(2.0, pal.accent),
                                );
                                p.circle_filled(pos2(x_range.min + 4.0, y), 3.0, pal.accent);
                                p.circle_filled(pos2(x_range.max - 4.0, y), 3.0, pal.accent);
                            }
                        }
                    }
                });
            });

        if self.dragging_id.is_some() {
            let vp = scroll_out.inner_rect;
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos())) {
                let edge = 26.0;
                if pos.y < vp.top() + edge {
                    ui.scroll_with_delta(vec2(0.0, 6.0));
                    ctx.request_repaint();
                } else if pos.y > vp.bottom() - edge {
                    ui.scroll_with_delta(vec2(0.0, -6.0));
                    ctx.request_repaint();
                }
            }
        }

        if let Some(drag_id) = self.dragging_id {
            let still_down = ctx.input(|i| i.pointer.primary_down());
            if !still_down {
                if let (Some(from_idx), Some(to_slot)) = (
                    self.state.tasks.iter().position(|t| t.id == drag_id),
                    self.drop_slot,
                ) {
                    if self.state.move_task(from_idx, to_slot) {
                        self.persist();
                    }
                }
                self.dragging_id = None;
                self.drop_slot = None;
                ctx.request_repaint();
            }
        }

        if let Some(action) = pending {
            self.apply_action(action);
        }
    }

    fn edit_panel(&mut self, ui: &mut Ui, pal: Palette, card_w: f32) -> (Option<Action>, Rect) {
        let Some(mut d) = self.edit.take() else {
            return (None, Rect::NOTHING);
        };
        let focus = std::mem::take(&mut self.focus_edit);
        let mut action: Option<Action> = None;

        let inner = Frame::new()
            .fill(pal.card_hover)
            .corner_radius(CornerRadius::same(ROW_RADIUS))
            .inner_margin(Margin::same(9))
            .show(ui, |ui| {
                let inner_w = (card_w - 18.0).max(80.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);

                ui.horizontal(|ui| {
                    let eb = emoji_button(ui, &pal, &d.emoji, "Change emoji");
                    egui::Popup::from_toggle_button_response(&eb)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                        .show(|ui| {
                            ui.set_min_width(190.0);
                            emoji_grid(ui, &pal, &mut d.emoji);
                        });
                    let w = ui.available_width();
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut d.text)
                            .desired_width(w)
                            .margin(vec2(6.0, 4.0)),
                    );
                    if focus {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        action = Some(Action::SaveEdit);
                    }
                });

                ui.add_space(2.0);
                ui.label(RichText::new("Status").small().color(pal.dim));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    for s in Status::ALL {
                        if status_pill(ui, &pal, s, d.status == s).clicked() {
                            d.status = s;
                        }
                    }
                });

                ui.add_space(2.0);
                ui.label(RichText::new("Date").small().color(pal.dim));
                date_editor(ui, &pal, &mut d.date, &mut d.date_buf);

                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let save = egui::Button::new(
                        RichText::new("Save").strong().color(pal.accent_text),
                    )
                    .fill(pal.accent)
                    .min_size(vec2(64.0, 24.0));
                    if ui.add(save).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        action = Some(Action::SaveEdit);
                    }
                    if ui
                        .add(egui::Button::new("Cancel").min_size(vec2(64.0, 24.0)))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        action = Some(Action::CancelEdit);
                    }
                    if d.text.trim().is_empty() {
                        ui.label(RichText::new("Text can't be empty").small().color(pal.danger));
                    }
                });

                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    action = Some(Action::CancelEdit);
                }
            });

        let rect = inner.response.rect;
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(ROW_RADIUS),
            Stroke::new(1.0, pal.accent),
            StrokeKind::Inside,
        );
        if focus {
            ui.scroll_to_rect(rect, Some(Align::Center));
        }
        self.edit = Some(d);
        (action, rect)
    }

    fn task_row(
        &mut self,
        ui: &mut Ui,
        ctx: &Context,
        task: &Task,
        pal: Palette,
        can_reorder: bool,
        card_w: f32,
    ) -> (Option<Action>, Rect) {
        if self.edit.as_ref().is_some_and(|d| d.id == task.id) {
            return self.edit_panel(ui, pal, card_w);
        }

        let mut action: Option<Action> = None;
        let hover_id = ui.make_persistent_id(("row_hover", task.id));
        let was_hover =
            ctx.data(|d| d.get_temp::<bool>(hover_id)).unwrap_or(false) && !self.has_modal();
        let is_dragging = self.dragging_id == Some(task.id);
        let today = Local::now().date_naive();
        let is_future = !task.done && task.is_future(today);

        let sc = status_color(task.status, pal.dark);
        let tinted = task.status != Status::Normal;
        let base = if tinted {
            mix(pal.card, sc, if pal.dark { 0.12 } else { 0.10 })
        } else {
            pal.card
        };
        let fill = if is_dragging {
            mix(base, pal.accent, 0.10)
        } else {
            match (was_hover && self.dragging_id.is_none(), tinted) {
                (false, _) => base,
                (true, true) => mix(base, sc, 0.07),
                (true, false) => pal.card_hover,
            }
        };
        let fill = if is_future && !was_hover {
            mix(pal.bg, fill, 0.72)
        } else {
            fill
        };
        let border = if is_dragging {
            pal.accent
        } else if tinted {
            mix(pal.border, sc, 0.45)
        } else {
            pal.border
        };
        let border = if is_future && !was_hover {
            border.gamma_multiply(0.65)
        } else {
            border
        };

        let left_margin: i8 = if can_reorder { 7 } else { 12 };
        let right_margin: i8 = 8;
        let mut handle_hovered = false;

        let has_chips = tinted || task.date.is_some();
        let v_offset = match (has_chips, self.expanded) {
            (false, false) => 0.0,
            (true, false) => 10.0,
            (false, true) => 8.0,
            (true, true) => 18.0,
        };

        let inner = Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(ROW_RADIUS))
            .inner_margin(Margin { left: left_margin, right: right_margin, top: 8, bottom: 8 })
            .show(ui, |ui| {
                let inner_w = (card_w - left_margin as f32 - right_margin as f32).max(80.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.spacing_mut().item_spacing.x = 6.0;

                let gap = 6.0_f32;
                let handle_w = if can_reorder { 12.0 } else { 0.0 };
                let check_w = 20.0_f32;
                let has_emoji = !task.emoji.is_empty();
                let emoji_w = if has_emoji { 18.0 } else { 0.0 };
                let actions_w = if was_hover && self.dragging_id.is_none() {
                    54.0
                } else {
                    0.0
                };

                let mut used_w = check_w;
                if can_reorder {
                    used_w += handle_w + gap;
                }
                if has_emoji {
                    used_w += emoji_w + gap;
                }
                if actions_w > 0.0 {
                    used_w += actions_w + gap;
                }
                let text_w = (inner_w - used_w).max(60.0);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;

                    if can_reorder {
                        let (_hrect, hresp) = ui.allocate_exact_size(
                            vec2(handle_w, v_offset + 20.0),
                            Sense::click_and_drag(),
                        );
                        handle_hovered = hresp.hovered();
                        let hresp = if is_dragging {
                            hresp.on_hover_cursor(CursorIcon::Grabbing)
                        } else {
                            hresp
                                .on_hover_text("Drag to reorder")
                                .on_hover_cursor(CursorIcon::Grab)
                        };
                        if hresp.drag_started_by(PointerButton::Primary) {
                            self.dragging_id = Some(task.id);
                        }
                    }

                    ui.allocate_ui_with_layout(
                        vec2(check_w, v_offset + 20.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add_space(v_offset);
                            if check_box(ui, task.done, is_future, &pal).clicked() && !is_future {
                                action = Some(Action::Toggle(task.id));
                            }
                        },
                    );

                    if has_emoji {
                        ui.allocate_ui_with_layout(
                            vec2(emoji_w, v_offset + 20.0),
                            Layout::top_down(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_space(v_offset);
                                let (erect, eresp) =
                                    ui.allocate_exact_size(vec2(emoji_w, 20.0), Sense::click());
                                let alpha = if task.done || is_future { 0.55 } else { 1.0 };
                                ui.painter().text(
                                    pos2(erect.center().x, erect.center().y + 0.5),
                                    Align2::CENTER_CENTER,
                                    &task.emoji,
                                    egui::FontId::proportional(14.0),
                                    pal.text.gamma_multiply(alpha),
                                );
                                if eresp.double_clicked() {
                                    action = Some(Action::StartEdit(task.id));
                                }
                            },
                        );
                    }

                    let display_text = task.text.replace(['\r', '\n'], " ");

                    let text_origin = ui.cursor().min;
                    let text_out = ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(Rect::from_min_size(text_origin, vec2(text_w, 10_000.0)))
                            .layout(Layout::top_down(Align::Min)),
                        |ui| {
                            ui.set_min_width(text_w);
                            ui.set_max_width(text_w);
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.add_space(1.0);
                            let mut text = RichText::new(&display_text).size(14.0);
                            text = if task.done {
                                text.strikethrough().color(pal.dim)
                            } else if is_future {
                                text.color(pal.dim)
                            } else {
                                text.color(pal.text)
                            };
                            let label =
                                ui.add(egui::Label::new(text).truncate().sense(Sense::click()));
                            if label.double_clicked() {
                                action = Some(Action::StartEdit(task.id));
                            }

                            if has_chips {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(5.0, 3.0);
                                    let fade = if task.done || is_future { 0.55 } else { 1.0 };
                                    if tinted {
                                        chip(
                                            ui,
                                            task.status.label().to_string(),
                                            sc.gamma_multiply(fade),
                                        );
                                    }
                                    if let Some(d) = task.date {
                                        let overdue = d < today && !task.done;
                                        let col = if overdue {
                                            pal.danger
                                        } else if d == today {
                                            pal.accent
                                        } else {
                                            pal.dim
                                        };
                                        chip(
                                            ui,
                                            format!("📅 {}", date_label(d, today)),
                                            col.gamma_multiply(fade),
                                        );
                                    }
                                });
                            }
                            if self.expanded {
                                let mut meta =
                                    format!("Added {}", task.created_at.format("%d %b, %H:%M"));
                                if let Some(c) = task.completed_at {
                                    meta.push_str(&format!("  ·  Done {}", c.format("%d %b, %H:%M")));
                                }
                                ui.label(RichText::new(meta).size(11.0).color(pal.dim));
                            }
                        },
                    );
                    let _ = text_out;

                    if actions_w > 0.0 {
                        let btn_offset = (v_offset - 3.0).max(0.0);
                        ui.allocate_ui_with_layout(
                            vec2(actions_w, btn_offset + 26.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add_space(btn_offset);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if icon_button(
                                        ui,
                                        Icon::Edit,
                                        &pal,
                                        false,
                                        1.0,
                                        "Edit (or double-click)",
                                        false,
                                    )
                                    .clicked()
                                    {
                                        action = Some(Action::StartEdit(task.id));
                                    }
                                    if icon_button(ui, Icon::Close, &pal, false, 1.0, "Delete", true)
                                        .clicked()
                                    {
                                        action = Some(Action::Delete(task.id));
                                    }
                                });
                            },
                        );
                    }
                });
            });

        let rect = inner.response.rect;
        let p = ui.painter();
        if tinted {
            let bar_clip = Rect::from_min_max(rect.min, pos2(rect.min.x + 5.0, rect.max.y));
            let clipped = p.with_clip_rect(bar_clip);
            clipped.rect_filled(
                rect,
                CornerRadius::same(ROW_RADIUS),
                sc.gamma_multiply(if task.done || is_future { 0.45 } else { 1.0 }),
            );
        }
        if can_reorder {
            let grip_alpha = if is_dragging || handle_hovered {
                1.0
            } else if was_hover {
                0.85
            } else {
                0.32
            };
            let grip_col = if is_dragging || handle_hovered {
                pal.accent
            } else {
                pal.dim
            }
            .gamma_multiply(grip_alpha);
            let gc = pos2(rect.left() + left_margin as f32 + 6.0, rect.center().y);
            for dy in [-4.5_f32, 0.0, 4.5] {
                for dx in [-2.0_f32, 2.0] {
                    p.circle_filled(gc + vec2(dx, dy), 1.2, grip_col);
                }
            }
        }
        let stroke_w = if is_dragging { 1.5 } else { 1.0 };
        p.rect_stroke(
            rect,
            CornerRadius::same(ROW_RADIUS),
            Stroke::new(stroke_w, border),
            StrokeKind::Inside,
        );

        let hovered = ui.rect_contains_pointer(rect) && !self.has_modal();
        if hovered != was_hover {
            ctx.data_mut(|d| d.insert_temp(hover_id, hovered));
            ctx.request_repaint();
        }
        (action, rect)
    }
}