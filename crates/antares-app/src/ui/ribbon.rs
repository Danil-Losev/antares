//! High-fidelity CAD Ribbon (`104px`) matching `ui_examples/test.html`:
//! tabs row + icon-above-label tool buttons organized into labeled groups with dividers.

use antares_domain::ParametricShape;
use egui::{CornerRadius, RichText, Stroke};

use crate::theme::Theme;
use crate::ui::icons::{Icon, paint_icon};
use crate::ui::{RibbonTab, UiAction, UiState};

/// Draws the 2-row CAD Ribbon matching `ui_examples/test.html`.
pub fn draw_ribbon(
    ctx: &egui::Context,
    theme: &Theme,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    let frame = egui::Frame::NONE
        .fill(theme.bg_ribbon.to_color32())
        .stroke(Stroke::new(1.0_f32, theme.border.to_color32()))
        .inner_margin(egui::Margin::symmetric(12, 4));

    egui::TopBottomPanel::top("antares_ribbon")
        .exact_height(104.0)
        .frame(frame)
        .show(ctx, |ui| {
            // Row 1: Ribbon tabs (bottom accent underline on active tab, matching test.html)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for tab in RibbonTab::ALL {
                    let is_active = ui_state.active_tab == tab;
                    let text = RichText::new(tab.label()).size(12.0).color(if is_active {
                        theme.text_main.to_color32()
                    } else {
                        theme.text_dim.to_color32()
                    });
                    let resp = ui.add(
                        egui::Button::new(text)
                            .fill(if is_active {
                                theme.bg_surface.to_color32()
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(3)),
                    );
                    if is_active {
                        let r = resp.rect;
                        ui.painter().line_segment(
                            [egui::pos2(r.left(), r.bottom()), egui::pos2(r.right(), r.bottom())],
                            Stroke::new(2.0_f32, theme.accent.to_color32()),
                        );
                    }
                    if resp.clicked() {
                        ui_state.active_tab = tab;
                    }
                }
            });

            ui.separator();

            // Row 2: Tool groups with bottom captions
            egui::ScrollArea::horizontal()
                .id_salt("ribbon_scroll")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        match ui_state.active_tab {
                            RibbonTab::Project => {
                                tool_group(ui, theme, "Файл и параметры", |ui| {
                                    if tool_btn(ui, theme, Icon::Save, "Сохранить проект", false) {
                                        actions.push(UiAction::SaveConfig);
                                    }
                                    if tool_btn(ui, theme, Icon::Settings, "Настройки проекта", false) {
                                        ui_state.settings_open = true;
                                    }
                                });
                                tool_group(ui, theme, "Версии модели", |ui| {
                                    if tool_btn(ui, theme, Icon::Snapshot, "Создать снапшот", false) {
                                        actions.push(UiAction::Notify(
                                            "Снапшоты (.antr)".to_owned(),
                                            "SQLite-снапшоты будут подключены в Срезе 2.".to_owned(),
                                        ));
                                    }
                                });
                                tool_group(ui, theme, "Облако и синхр.", |ui| {
                                    if tool_btn(ui, theme, Icon::Cloud, "Antares Hub", false) {
                                        actions.push(UiAction::Notify(
                                            "Antares Hub".to_owned(),
                                            "Облачный каталог проектов будет подключён в Срезе 6.".to_owned(),
                                        ));
                                    }
                                });
                            }
                            RibbonTab::Panels => {
                                tool_group(ui, theme, "Навигация", |ui| {
                                    if tool_btn(
                                        ui,
                                        theme,
                                        Icon::Cursor,
                                        "Выбор / Сдвиг",
                                        ui_state.active_tool == "Выбор / Сдвиг",
                                    ) {
                                        ui_state.active_tool = "Выбор / Сдвиг";
                                    }
                                });
                                tool_group(ui, theme, "Создание панелей", |ui| {
                                    if tool_btn(ui, theme, Icon::Rectangle, "Прямоугольник", false) {
                                        actions.push(UiAction::AddParametricPanel {
                                            label: "Панель".to_owned(),
                                            shape: ParametricShape::Rectangle {
                                                length_mm: 600.0,
                                                width_mm: 400.0,
                                                corner_radii_mm: [0.0; 4],
                                            },
                                        });
                                    }
                                    if tool_btn(ui, theme, Icon::Circle, "Круг", false) {
                                        actions.push(UiAction::AddParametricPanel {
                                            label: "Круглая".to_owned(),
                                            shape: ParametricShape::Circle { diameter_mm: 500.0 },
                                        });
                                    }
                                    if tool_btn(ui, theme, Icon::Circle, "Овал", false) {
                                        actions.push(UiAction::AddParametricPanel {
                                            label: "Овальная".to_owned(),
                                            shape: ParametricShape::Oval {
                                                length_mm: 700.0,
                                                width_mm: 420.0,
                                            },
                                        });
                                    }
                                    if tool_btn(ui, theme, Icon::CustomContour, "Контурная фигура", false) {
                                        actions.push(UiAction::Notify(
                                            "2D Редактор контура".to_owned(),
                                            "2D-редактор контуров запланирован на Срез 3.".to_owned(),
                                        ));
                                    }
                                });
                                tool_group(ui, theme, "Модификация", |ui| {
                                    if tool_btn(ui, theme, Icon::Fillet, "Скругление", false) {
                                        actions.push(UiAction::Notify("Скругление".to_owned(), "Срез 3.".to_owned()));
                                    }
                                    if tool_btn(ui, theme, Icon::Chamfer, "Фаска", false) {
                                        actions.push(UiAction::Notify("Фаска".to_owned(), "Срез 3.".to_owned()));
                                    }
                                    if tool_btn(ui, theme, Icon::Cutout, "Внутренний вырез", false) {
                                        actions.push(UiAction::Notify("Внутренний вырез".to_owned(), "Срез 3.".to_owned()));
                                    }
                                });
                                tool_group(ui, theme, "Обработка", |ui| {
                                    if tool_btn(ui, theme, Icon::EdgeBand, "Кромка", false) {
                                        actions.push(UiAction::Notify("Кромка".to_owned(), "Срез 2.".to_owned()));
                                    }
                                    if tool_btn(ui, theme, Icon::Drill, "Добавить отверстия", false) {
                                        actions.push(UiAction::Notify("Присадка".to_owned(), "Срез 4.".to_owned()));
                                    }
                                    if let Some(pid) = ui_state.selected_panel
                                        && tool_btn(ui, theme, Icon::Trash, "Удалить", false)
                                    {
                                        actions.push(UiAction::DeletePanel(pid));
                                    }
                                });
                            }
                            RibbonTab::Assembly => {
                                tool_group(ui, theme, "Кластеры и структура", |ui| {
                                    if tool_btn(
                                        ui,
                                        theme,
                                        Icon::ClusterGroup,
                                        "Сгруппировать кластер",
                                        false,
                                    ) {
                                        if ui_state.selected_panels.len() >= 2 {
                                            actions.push(UiAction::GroupSelectedPanels);
                                        } else {
                                            actions.push(UiAction::Notify(
                                                "Группировка в кластер".to_owned(),
                                                "Выделите 2 или более панелей с помощью Ctrl+Клик (в 3D или в дереве проекта), затем нажмите «Сгруппировать кластер»."
                                                    .to_owned(),
                                            ));
                                        }
                                    }
                                    if tool_btn(ui, theme, Icon::Copies, "Создать копии", false) {
                                        if let Some(pid) = ui_state.selected_panel {
                                            actions.push(UiAction::DuplicatePanel(pid));
                                        } else {
                                            actions.push(UiAction::Notify(
                                                "Копирование".to_owned(),
                                                "Выберите панель, чтобы создать её копию рядом (Ctrl+D)."
                                                    .to_owned(),
                                            ));
                                        }
                                    }
                                    for (ico, lbl) in [
                                        (Icon::ClusterUngroup, "Разгруппировать"),
                                        (Icon::ClusterEdit, "Редактировать кластер"),
                                        (Icon::BoolUnion, "Объединить в контур"),
                                        (Icon::SplitPanel, "Разделить панель"),
                                    ] {
                                        if tool_btn(ui, theme, ico, lbl, false) {
                                            actions.push(UiAction::Notify(lbl.to_owned(), "Срез 2–3.".to_owned()));
                                        }
                                    }
                                });
                                tool_group(ui, theme, "Позиционирование", |ui| {
                                    for (ico, lbl) in [
                                        (Icon::AlignFaces, "Совместить грани"),
                                        (Icon::Distance, "Задать расстояние"),
                                        (Icon::Mirror, "Зеркалирование"),
                                        (Icon::Ruler, "Рулетка"),
                                    ] {
                                        if tool_btn(ui, theme, ico, lbl, false) {
                                            actions.push(UiAction::Notify(lbl.to_owned(), "Срез 2.".to_owned()));
                                        }
                                    }
                                });
                                tool_group(ui, theme, "Мастера узлов", |ui| {
                                    for (ico, lbl) in [
                                        (Icon::DoorWizard, "Мастер двери"),
                                        (Icon::DrawerWizard, "Выдвижная полка / Ящик"),
                                    ] {
                                        if tool_btn(ui, theme, ico, lbl, false) {
                                            actions.push(UiAction::Notify(lbl.to_owned(), "Срез 4.".to_owned()));
                                        }
                                    }
                                });
                            }
                            RibbonTab::Hardware => {
                                tool_group(ui, theme, "Комплектующие и кинематика", |ui| {
                                    for (ico, lbl) in [
                                        (Icon::Hinge, "Установить петли"),
                                        (Icon::Slide, "Направляющие"),
                                        (Icon::Handle, "Ручки"),
                                        (Icon::Fastener, "Крепёж и автоприсадка"),
                                        (Icon::Profile, "Профили и штанги"),
                                        (Icon::Hook, "Крючки и опоры"),
                                    ] {
                                        if tool_btn(ui, theme, ico, lbl, false) {
                                            actions.push(UiAction::Notify(lbl.to_owned(), "Срез 4.".to_owned()));
                                        }
                                    }
                                });
                            }
                            RibbonTab::Production => {
                                tool_group(ui, theme, "Контроль качества", |ui| {
                                    if tool_btn(ui, theme, Icon::Check, "Комплексная проверка", false) {
                                        ui_state.validator_drawer_open = true;
                                    }
                                    if tool_btn(ui, theme, Icon::Warning, "Коллизии и зазоры", false) {
                                        ui_state.validator_drawer_open = true;
                                    }
                                });
                                tool_group(ui, theme, "Раскрой и станки", |ui| {
                                    for (ico, lbl) in [
                                        (Icon::Nesting, "Расчёт раскроя"),
                                        (Icon::GCode, "ЧПУ (DXF / G-код)"),
                                    ] {
                                        if tool_btn(ui, theme, ico, lbl, false) {
                                            actions.push(UiAction::Notify(lbl.to_owned(), "Срез 5.".to_owned()));
                                        }
                                    }
                                });
                            }
                            RibbonTab::Export => {
                                tool_group(ui, theme, "Выгрузка данных", |ui| {
                                    for (ico, lbl) in [
                                        (Icon::Export3D, "glTF / GLB (PBR)"),
                                        (Icon::Cube, "STEP / OBJ / STL"),
                                        (Icon::Snapshot, "Снимок 3D-сцены"),
                                    ] {
                                        if tool_btn(ui, theme, ico, lbl, false) {
                                            actions.push(UiAction::Notify(lbl.to_owned(), "Срез 5.".to_owned()));
                                        }
                                    }
                                });
                            }
                        }
                    });
                });
        });
}

fn tool_group(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    add_buttons: impl FnOnce(&mut egui::Ui),
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let row_resp = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            add_buttons(ui);
        });
        let group_w = row_resp.response.rect.width();
        let (lbl_rect, _) = ui.allocate_exact_size(egui::vec2(group_w, 13.0), egui::Sense::hover());
        ui.painter().text(
            lbl_rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(9.5),
            theme.text_muted.to_color32(),
        );
    });
    ui.separator();
}

fn tool_btn(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: Icon,
    label: &str,
    active: bool,
) -> bool {
    let text_w = label.chars().count() as f32 * 6.2 + 16.0;
    let w = text_w.max(66.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 46.0), egui::Sense::click());

    let bg = if active {
        theme.accent_soft.to_color32()
    } else if resp.hovered() {
        theme.bg_hover.to_color32()
    } else {
        egui::Color32::TRANSPARENT
    };
    let stroke = if active {
        Stroke::new(1.0_f32, theme.accent.to_color32())
    } else if resp.hovered() {
        Stroke::new(1.0_f32, theme.border.to_color32())
    } else {
        Stroke::NONE
    };
    ui.painter()
        .rect(rect, CornerRadius::same(5), bg, stroke, egui::StrokeKind::Inside);

    let fg = if active {
        theme.accent.to_color32()
    } else {
        theme.text_main.to_color32()
    };

    let ico_rect = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + 15.0),
        egui::vec2(20.0, 20.0),
    );
    paint_icon(ui.painter(), ico_rect, icon, fg);

    ui.painter().text(
        egui::pos2(rect.center().x, rect.bottom() - 9.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(10.5),
        fg,
    );

    resp.clicked()
}
