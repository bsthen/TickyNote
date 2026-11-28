//! Title bar with `⋯` menu, notification banner, Smart Merge confirmation modal, and PDF KPI Report setup modal.

use super::{
    theme::{mix, Palette},
    widgets::{icon_button_sized, Icon},
    Filter, StickyApp, WINDOW_RADIUS,
};
use crate::{
    models::VERSION,
    report::{ReportPeriod, ReportScope},
};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Context, CornerRadius, CursorIcon, Frame, Key,
    Layout, Margin, PointerButton, Rect, RichText, Sense, Shadow, Stroke, Ui, UiBuilder,
    ViewportCommand,
};
use std::time::Instant;

impl StickyApp {
    pub(super) fn title_bar(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let width = ui.available_width();
        let (rect, drag) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click_and_drag());
        if drag.drag_started_by(PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            self.toggle_expanded(ctx);
        }

        let text_x;
        if let Some(tex) = &self.logo {
            let img = Rect::from_min_size(pos2(rect.left(), rect.center().y - 10.0), vec2(20.0, 20.0));
            ui.painter().image(
                tex.id(),
                img,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            text_x = img.right() + 6.0;
        } else {
            ui.painter()
                .circle_filled(pos2(rect.left() + 9.0, rect.center().y), 5.0, pal.accent);
            text_x = rect.left() + 22.0;
        }
        let title = ui.painter().text(
            pos2(text_x, rect.center().y),
            Align2::LEFT_CENTER,
            "TickyNote",
            egui::FontId::proportional(14.5),
            pal.text,
        );
        if width >= 305.0 {
            ui.painter().text(
                pos2(title.right() + 5.0, rect.center().y + 1.0),
                Align2::LEFT_CENTER,
                format!("v{VERSION}"),
                egui::FontId::proportional(10.5),
                pal.dim,
            );
        }

        let mut want_pdf = false;
        let mut want_export = false;
        let mut want_import = false;

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let btn_sz = 24.0;
                if icon_button_sized(ui, btn_sz, Icon::Close, &pal, false, 1.0, "Close", true)
                    .clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                if icon_button_sized(
                    ui,
                    btn_sz,
                    Icon::Minimize,
                    &pal,
                    false,
                    1.0,
                    "Minimize",
                    false,
                )
                .clicked()
                {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                let (icon, tip) = if self.expanded {
                    (Icon::Restore, "Back to sticky size")
                } else {
                    (Icon::Expand, "Expand to full workspace")
                };
                if icon_button_sized(ui, btn_sz, icon, &pal, false, 1.0, tip, false).clicked() {
                    self.toggle_expanded(ctx);
                }

                let more_btn = icon_button_sized(
                    ui,
                    btn_sz,
                    Icon::More,
                    &pal,
                    false,
                    1.0,
                    "Reports & Backup (PDF / JSON)",
                    false,
                );
                egui::Popup::from_toggle_button_response(&more_btn)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                    .align(egui::RectAlign::BOTTOM_END)
                    .show(|ui| {
                        ui.set_min_width(210.0);
                        ui.style_mut().spacing.item_spacing.y = 4.0;

                        let pdf_btn = egui::Button::new(
                            RichText::new("📊  Export KPI Report (PDF)…")
                                .size(12.5)
                                .color(pal.accent),
                        )
                        .frame(false)
                        .min_size(vec2(200.0, 26.0));
                        if ui
                            .add_enabled(!self.state.tasks.is_empty(), pdf_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            want_pdf = true;
                        }

                        ui.separator();

                        let export_btn = egui::Button::new(
                            RichText::new("📤  Export tasks.json…").size(12.5),
                        )
                        .frame(false)
                        .min_size(vec2(200.0, 26.0));
                        if ui
                            .add_enabled(!self.state.tasks.is_empty(), export_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            want_export = true;
                        }

                        let import_btn = egui::Button::new(
                            RichText::new("📥  Import tasks.json…").size(12.5),
                        )
                        .frame(false)
                        .min_size(vec2(200.0, 26.0));
                        if ui
                            .add(import_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            want_import = true;
                        }
                    });

                let tip = if self.state.pinned {
                    "Unpin (stop floating on top)"
                } else {
                    "Pin on top"
                };
                if icon_button_sized(
                    ui,
                    btn_sz,
                    Icon::Pin,
                    &pal,
                    self.state.pinned,
                    1.0,
                    tip,
                    false,
                )
                .clicked()
                {
                    self.toggle_pin(ctx);
                }
                let (icon, tip) = if self.state.dark_mode {
                    (Icon::Sun, "Switch to light mode")
                } else {
                    (Icon::Moon, "Switch to dark mode")
                };
                if icon_button_sized(ui, btn_sz, icon, &pal, false, 1.0, tip, false).clicked() {
                    self.toggle_theme(ctx);
                }
            },
        );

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

    pub(super) fn notice_banner(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette) {
        let Some(n) = &self.notice else {
            return;
        };
        if Instant::now() >= n.until {
            self.notice = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));

        let accent = if n.is_error { pal.danger } else { pal.success };
        let fill = mix(pal.card, accent, 0.16);
        let text = n.text.clone();
        let mut dismiss = false;

        Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(8))
            .stroke(Stroke::new(1.0, accent.gamma_multiply(0.6)))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let msg_w = (ui.available_width() - 22.0).max(60.0);
                    ui.allocate_ui_with_layout(
                        vec2(msg_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&text).size(11.5).color(pal.text),
                                )
                                .wrap(),
                            );
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let close = egui::Button::new(RichText::new("×").size(13.0).color(pal.dim))
                            .frame(false)
                            .min_size(vec2(16.0, 16.0));
                        if ui.add(close).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            dismiss = true;
                        }
                    });
                });
            });

        if dismiss {
            self.notice = None;
        }
    }

    pub(super) fn pdf_export_modal(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette, area: Rect) {
        let Some(mut draft) = self.pdf_modal.take() else {
            return;
        };

        ui.painter().rect_filled(
            area,
            CornerRadius::same(if self.expanded { 0 } else { WINDOW_RADIUS }),
            Color32::from_black_alpha(155),
        );
        let _ = ui.interact(area, ui.make_persistent_id("pdf_backdrop"), Sense::click());

        let modal_w = (area.width() - 24.0).clamp(264.0, 360.0);
        let modal_h = 356.0_f32;
        let modal_rect = Rect::from_center_size(area.center(), vec2(modal_w, modal_h));

        let focus = std::mem::take(&mut draft.focus_name);
        let mut submit = false;
        let mut cancel = false;

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(modal_rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                Frame::new()
                    .fill(pal.card)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.2, pal.accent))
                    .shadow(Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(135),
                    })
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        let inner_w = (modal_w - 28.0).max(200.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 6.0;

                        ui.label(
                            RichText::new("📊 Export KPI Report (A4 PDF)")
                                .size(14.5)
                                .strong()
                                .color(pal.text),
                        );

                        ui.label(RichText::new("Prepared by (Full Name) *").small().color(pal.dim));
                        let name_edit = ui.add(
                            egui::TextEdit::singleline(&mut draft.name)
                                .hint_text("e.g. Jonh Doe")
                                .desired_width(inner_w)
                                .margin(vec2(8.0, 5.0)),
                        );
                        if focus {
                            name_edit.request_focus();
                        }

                        ui.horizontal(|ui| {
                            let half_w = ((inner_w - 6.0) * 0.5).max(80.0);
                            ui.allocate_ui_with_layout(
                                vec2(half_w, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.label(RichText::new("Role / Position").small().color(pal.dim));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut draft.role)
                                            .hint_text("e.g. DevOps")
                                            .desired_width(half_w)
                                            .margin(vec2(6.0, 4.0)),
                                    );
                                },
                            );
                            ui.allocate_ui_with_layout(
                                vec2(half_w, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.label(RichText::new("Department").small().color(pal.dim));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut draft.dept)
                                            .hint_text("e.g. Engineering")
                                            .desired_width(half_w)
                                            .margin(vec2(6.0, 4.0)),
                                    );
                                },
                            );
                        });

                        ui.add_space(2.0);
                        ui.label(RichText::new("Report Period").small().color(pal.dim));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                            for p in ReportPeriod::ALL {
                                let sel = draft.period == p;
                                let btn = egui::Button::new(
                                    RichText::new(p.label()).size(11.0).color(if sel {
                                        pal.accent_text
                                    } else {
                                        pal.text
                                    }),
                                )
                                .fill(if sel { pal.accent } else { pal.bg })
                                .corner_radius(CornerRadius::same(8))
                                .min_size(vec2(0.0, 22.0));
                                if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    draft.period = p;
                                }
                            }
                        });

                        ui.label(RichText::new("Tasks Included").small().color(pal.dim));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                            for sc in ReportScope::ALL {
                                let sel = draft.scope == sc;
                                let short = match sc {
                                    ReportScope::All => "All Tasks",
                                    ReportScope::CompletedOnly => "Completed Only",
                                    ReportScope::PendingOnly => "Pending Only",
                                };
                                let btn = egui::Button::new(
                                    RichText::new(short).size(11.0).color(if sel {
                                        pal.accent_text
                                    } else {
                                        pal.text
                                    }),
                                )
                                .fill(if sel { pal.accent } else { pal.bg })
                                .corner_radius(CornerRadius::same(8))
                                .min_size(vec2(0.0, 22.0));
                                if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    draft.scope = sc;
                                }
                            }
                        });

                        ui.add_space(4.0);
                        let valid_name = !draft.name.trim().is_empty();
                        if !valid_name {
                            ui.label(
                                RichText::new("Enter your full name to include on the PDF report.")
                                    .size(11.0)
                                    .color(pal.danger),
                            );
                        }

                        ui.horizontal(|ui| {
                            let cancel_w = 72.0;
                            let export_w = (inner_w - cancel_w - 6.0).max(120.0);
                            let exp_btn = egui::Button::new(
                                RichText::new("Generate & Save PDF…")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.accent_text),
                            )
                            .fill(pal.accent)
                            .min_size(vec2(export_w, 28.0));

                            if ui
                                .add_enabled(valid_name, exp_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                submit = true;
                            }

                            let c_btn = egui::Button::new(
                                RichText::new("Cancel").size(12.0).color(pal.dim),
                            )
                            .min_size(vec2(cancel_w, 28.0));
                            if ui
                                .add(c_btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                                || ui.input(|i| i.key_pressed(Key::Escape))
                            {
                                cancel = true;
                            }
                        });
                    });
            },
        );

        if submit {
            self.execute_pdf_export(ctx, draft);
        } else if !cancel {
            self.pdf_modal = Some(draft);
        }
    }

    pub(super) fn import_confirm_modal(&mut self, ui: &mut Ui, ctx: &Context, pal: Palette, area: Rect) {
        let Some(pending) = &self.pending_import else {
            return;
        };
        let import_count = pending.tasks.len();
        let existing_count = self.state.tasks.len();
        let file_name = pending.file_name.clone();

        ui.painter().rect_filled(
            area,
            CornerRadius::same(if self.expanded { 0 } else { WINDOW_RADIUS }),
            Color32::from_black_alpha(150),
        );
        let _ = ui.interact(area, ui.make_persistent_id("import_backdrop"), Sense::click());

        let modal_w = (area.width() - 28.0).clamp(240.0, 320.0);
        let modal_h = 212.0_f32;
        let modal_rect = Rect::from_center_size(area.center(), vec2(modal_w, modal_h));

        let mut choice: Option<Option<bool>> = None;

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(modal_rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                Frame::new()
                    .fill(pal.card)
                    .corner_radius(CornerRadius::same(12))
                    .stroke(Stroke::new(1.2, pal.accent))
                    .shadow(Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(130),
                    })
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        let inner_w = (modal_w - 28.0).max(180.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 8.0;

                        ui.label(
                            RichText::new("Import Tasks")
                                .size(15.0)
                                .strong()
                                .color(pal.text),
                        );

                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Found {import_count} task(s) in \"{file_name}\". Smart Merge skips duplicates and updates completed tasks; Replace overwrites all {existing_count} existing task(s)."
                                ))
                                .size(12.0)
                                .color(pal.dim),
                            )
                            .wrap(),
                        );

                        ui.add_space(2.0);

                        let merge_btn = egui::Button::new(
                            RichText::new("Smart Merge (No duplicates)")
                                .size(12.5)
                                .strong()
                                .color(pal.accent_text),
                        )
                        .fill(pal.accent)
                        .min_size(vec2(inner_w, 28.0));
                        if ui
                            .add(merge_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            choice = Some(Some(true));
                        }

                        let replace_btn = egui::Button::new(
                            RichText::new("Replace all existing tasks")
                                .size(12.0)
                                .color(pal.danger),
                        )
                        .fill(pal.danger.gamma_multiply(0.14))
                        .stroke(Stroke::new(1.0, pal.danger.gamma_multiply(0.6)))
                        .min_size(vec2(inner_w, 26.0));
                        if ui
                            .add(replace_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            choice = Some(Some(false));
                        }

                        let cancel_btn =
                            egui::Button::new(RichText::new("Cancel").size(12.0).color(pal.dim))
                                .frame(false)
                                .min_size(vec2(inner_w, 22.0));
                        if ui
                            .add(cancel_btn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                            || ui.input(|i| i.key_pressed(Key::Escape))
                        {
                            choice = Some(None);
                        }
                    });
            },
        );

        if let Some(decision) = choice {
            if let Some(pending) = self.pending_import.take() {
                match decision {
                    Some(true) => {
                        let report = self.state.merge_tasks(pending.tasks);
                        self.persist();
                        self.set_notice(
                            ctx,
                            format!(
                                "Merged: {} added, {} updated, {} skipped",
                                report.added, report.updated, report.skipped
                            ),
                            false,
                        );
                    }
                    Some(false) => {
                        let count = self.state.replace_tasks(pending.tasks);
                        self.edit = None;
                        self.filter = Filter::All;
                        self.selected_date = None;
                        self.persist();
                        self.set_notice(
                            ctx,
                            format!("Replaced with {count} task(s) from {}", pending.file_name),
                            false,
                        );
                    }
                    None => {}
                }
            }
        }
    }
}