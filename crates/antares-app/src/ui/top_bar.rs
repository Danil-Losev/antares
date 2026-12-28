//! Top menu bar matching `ui_examples/test.html` with crisp vector outline icons.

use antares_engine::Engine;
use egui::{CornerRadius, RichText, Stroke};

use crate::theme::Theme;
use crate::ui::icons::{Icon, paint_icon};
use crate::ui::{UiAction, UiState};

/// Draws the top menu bar (`32px`) matching `test.html`.
pub fn draw_top_bar(
    ctx: &egui::Context,
    theme: &Theme,
    engine: &Engine,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    let frame = egui::Frame::NONE
        .fill(theme.bg_topbar.to_color32())
        .stroke(Stroke::new(1.0_f32, theme.border.to_color32()))
        .inner_margin(egui::Margin::symmetric(12, 4));

    egui::TopBottomPanel::top("antares_top_bar")
        .exact_height(32.0)
        .frame(frame)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                // Brand mark
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(dot_rect, CornerRadius::same(2), theme.accent.to_color32());
                ui.label(
                    RichText::new("Antares")
                        .strong()
                        .size(12.5)
                        .color(theme.text_main.to_color32()),
                );
                ui.separator();

                // Quick vector icon actions: Save / Undo / Redo
                if top_icon_btn(
                    ui,
                    theme,
                    Icon::Save,
                    theme.accent.to_color32(),
                    true,
                    "Сохранить проект / настройки (Ctrl+S)",
                ) {
                    actions.push(UiAction::SaveConfig);
                }

                let can_undo = engine.history_cursor() > 0;
                if top_icon_btn(
                    ui,
                    theme,
                    Icon::Undo,
                    theme.text_dim.to_color32(),
                    can_undo,
                    "Отменить (Ctrl+Z)",
                ) {
                    actions.push(UiAction::Undo);
                }

                let can_redo = engine.history_cursor() + 1 < engine.history_entries().len();
                if top_icon_btn(
                    ui,
                    theme,
                    Icon::Redo,
                    theme.text_dim.to_color32(),
                    can_redo,
                    "Повторить (Ctrl+Y)",
                ) {
                    actions.push(UiAction::Redo);
                }

                ui.separator();

                // Top menu links matching test.html: Вид, Привязки, Параметры, Справка
                ui.menu_button(RichText::new("Вид").size(12.0), |ui| {
                    if ui.button("Показать всё (F)").clicked() {
                        actions.push(UiAction::FitAll);
                        ui.close_menu();
                    }
                    if ui.button("Изометрия (3D)").clicked() {
                        actions.push(UiAction::SetCameraPreset(
                            antares_render::ViewPreset::Isometric,
                        ));
                        ui.close_menu();
                    }
                });

                ui.menu_button(RichText::new("Привязки").size(12.0), |ui| {
                    if ui.button("Переключить шаг сетки (32 / 10 / 5 / 1 мм)").clicked() {
                        actions.push(UiAction::CycleGridStep);
                        ui.close_menu();
                    }
                });

                if ui
                    .button(RichText::new("Параметры").size(12.0))
                    .on_hover_text("Настройки приложения и цветовые темы")
                    .clicked()
                {
                    ui_state.settings_open = !ui_state.settings_open;
                }

                if ui.button(RichText::new("Справка").size(12.0)).clicked() {
                    actions.push(UiAction::Notify(
                        "Управление вьюпортом".to_owned(),
                        "ПКМ — орбита, СКМ — сдвиг, колёсико — зум, ЛКМ — выбор, F — показать всё."
                            .to_owned(),
                    ));
                }

                // Right-aligned Validator badge & .antr doc badge
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::NONE
                        .fill(theme.bg_surface.to_color32())
                        .stroke(Stroke::new(1.0_f32, theme.border.to_color32()))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(10, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{}.antr", engine.scene().name))
                                    .size(11.5)
                                    .color(theme.text_dim.to_color32()),
                            );
                        });

                    let clash_count = engine.derived().clashes.len();
                    let disconnected_count = engine.derived().disconnected_cluster_panels.len();
                    let contact_count = engine.derived().contacts.len();
                    let (v_text, v_color) = if clash_count > 0 {
                        (
                            format!("● {clash_count} коллиз."),
                            theme.danger.to_color32(),
                        )
                    } else if disconnected_count > 0 {
                        (
                            format!("● {disconnected_count} без стыка"),
                            theme.warn.to_color32(),
                        )
                    } else {
                        (
                            format!("● 0 ошибок ({contact_count} стык.)"),
                            theme.ok.to_color32(),
                        )
                    };
                    let v_btn = egui::Button::new(RichText::new(v_text).size(11.5).color(v_color))
                        .fill(theme.bg_surface.to_color32())
                        .stroke(Stroke::new(1.0_f32, theme.border.to_color32()));
                    if ui
                        .add(v_btn)
                        .on_hover_text("Открыть список проверок модели (коллизии, стыки)")
                        .clicked()
                    {
                        ui_state.validator_drawer_open = !ui_state.validator_drawer_open;
                    }
                });
            });
        });
}

fn top_icon_btn(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: Icon,
    color: egui::Color32,
    enabled: bool,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(26.0, 22.0),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if enabled && resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), theme.bg_hover.to_color32());
    }
    let ico_color = if enabled {
        if resp.hovered() {
            theme.text_main.to_color32()
        } else {
            color
        }
    } else {
        theme.text_muted.to_color32()
    };
    paint_icon(ui.painter(), rect.shrink(3.5), icon, ico_color);
    let clicked = enabled && resp.clicked();
    resp.on_hover_text(tooltip);
    clicked
}
