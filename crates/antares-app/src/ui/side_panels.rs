//! Smoothly animated floating Left ("Дерево проекта") and Right ("Свойства") panels.
//!
//! - Uses `ctx.animate_bool_with_time` for smooth sliding transitions matching `test.html`.
//! - When collapsed (`anim < 0.05`), renders ONLY a crisp vertical tab strip (zero peeking/clipped text!).
//! - Every `DragValue` dispatches `CommandPhase::Preview` while dragging and `CommandPhase::Commit`
//!   ONLY on release/focus-loss — creating exactly 1 Undo step per edit!

use antares_domain::{DimensionLock, PanelGrain, ParametricShape};
use antares_engine::{CommandPhase, Engine, SessionKind};
use antares_geom::{Isometry3, Quat, Vec3};
use egui::{Align2, CornerRadius, RichText, Stroke};

use crate::config::AppConfig;
use crate::theme::Theme;
use crate::ui::icons::{Icon, paint_icon};
use crate::ui::{LeftSubTab, UiAction, UiState};

const TOP_OFFSET: f32 = 148.0;
/// Outer width of the left panel (including frame margin).
pub const LEFT_W: f32 = 245.0;
/// Outer width of the right panel (including frame margin).
pub const RIGHT_W: f32 = 272.0;

/// Cubic-out easing curve (`0.0..=1.0`) for smooth Fusion-style panel slide transitions.
#[inline]
#[must_use]
pub fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

/// Distance in pixels from the right screen edge to the left edge of the right panel (or collapsed strip).
///
/// Used with `Align2::RIGHT_TOP` so adjacent widgets ("Плоскости", Toast, Validator) stay locked
/// at an exact 12px gap without ever overlapping the right panel.
#[inline]
#[must_use]
pub fn right_panel_occupied_width(right_ease: f32) -> f32 {
    if right_ease <= 0.02 {
        38.0
    } else {
        ((RIGHT_W + 14.0) * right_ease).max(38.0)
    }
}

/// Draws the smoothly sliding Left "Дерево проекта" floating panel.
pub fn draw_left_panel(
    ctx: &egui::Context,
    theme: &Theme,
    config: &mut AppConfig,
    left_ease: f32,
    engine: &Engine,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    let available_h = (ctx.screen_rect().height() - TOP_OFFSET - 114.0).max(160.0);

    // Fully collapsed: show ONLY clean vertical tab strip (zero peeking text!)
    if left_ease <= 0.02 {
        egui::Area::new(egui::Id::new("left_dock_collapsed"))
            .anchor(Align2::LEFT_TOP, egui::vec2(10.0, TOP_OFFSET))
            .show(ctx, |ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(28.0, 148.0), egui::Sense::click());
                let fill = if resp.hovered() {
                    theme.bg_hover.to_color32()
                } else {
                    theme.bg_panel.to_color32()
                };
                ui.painter().rect(
                    rect,
                    CornerRadius::same(6),
                    fill,
                    Stroke::new(1.0_f32, theme.border.to_color32()),
                    egui::StrokeKind::Inside,
                );
                paint_icon(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(rect.center().x, rect.top() + 18.0),
                        egui::vec2(14.0, 14.0),
                    ),
                    Icon::ChevronRight,
                    theme.accent.to_color32(),
                );
                for (i, ch) in "ДЕРЕВО".chars().enumerate() {
                    ui.painter().text(
                        egui::pos2(rect.center().x, rect.top() + 42.0 + i as f32 * 15.0),
                        Align2::CENTER_CENTER,
                        ch.to_string(),
                        egui::FontId::proportional(10.5),
                        theme.text_main.to_color32(),
                    );
                }
                if resp.on_hover_text("Развернуть дерево проекта").clicked() {
                    config.left_panel_open = true;
                }
            });
        return;
    }

    let slide_x = -LEFT_W * (1.0 - left_ease) + 14.0 * left_ease;

    egui::Area::new(egui::Id::new("left_dock_open"))
        .fixed_pos(egui::pos2(slide_x, TOP_OFFSET))
        .show(ctx, |ui| {
            theme.floating_frame().show(ui, |ui| {
                ui.set_width(LEFT_W - 16.0);
                ui.set_height(available_h);

                // Titlebar
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Дерево проекта").strong().size(11.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (r, resp) =
                            ui.allocate_exact_size(egui::vec2(22.0, 20.0), egui::Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(4),
                                theme.bg_hover.to_color32(),
                            );
                        }
                        paint_icon(
                            ui.painter(),
                            r.shrink(3.0),
                            Icon::ChevronLeft,
                            theme.text_dim.to_color32(),
                        );
                        if resp.on_hover_text("Свернуть влево").clicked() {
                            config.left_panel_open = false;
                        }
                    });
                });
                ui.separator();

                // Content area based on bottom sub-tab
                let scroll_h = (available_h - 62.0).max(100.0);
                egui::ScrollArea::vertical()
                    .max_height(scroll_h)
                    .show(ui, |ui| match ui_state.left_sub_tab {
                        LeftSubTab::Tree => {
                            let scene = engine.scene();
                            let derived = engine.derived();
                            let isolated_cid = match engine.active_session_kind() {
                                SessionKind::ClusterEdit { cluster_id } => Some(*cluster_id),
                                _ => None,
                            };

                            // 1. Clusters hierarchy
                            let top_clusters: Vec<_> = scene
                                .clusters
                                .iter()
                                .filter(|(cid, c)| {
                                    if let Some(iso) = isolated_cid {
                                        *cid == iso
                                    } else {
                                        c.parent.is_none()
                                    }
                                })
                                .collect();

                            for (cid, cluster) in top_clusters {
                                let header_id = ui.make_persistent_id(("cluster_tree", cid));
                                egui::collapsing_header::CollapsingState::load_with_default_open(
                                    ui.ctx(),
                                    header_id,
                                    true,
                                )
                                .show_header(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let lbl = format!(
                                            "📦 {} ({})",
                                            cluster.label,
                                            cluster.panels.len()
                                        );
                                        let resp = ui.label(
                                            RichText::new(lbl)
                                                .strong()
                                                .size(11.5)
                                                .color(theme.accent.to_color32()),
                                        );
                                        resp.context_menu(|ui| {
                                            if isolated_cid.is_none()
                                                && ui.button("Редактировать кластер…").clicked()
                                            {
                                                actions.push(UiAction::EnterClusterEditor(cid));
                                                ui.close_menu();
                                            }
                                            if ui.button("Разгруппировать").clicked() {
                                                actions.push(UiAction::UngroupCluster(cid));
                                                ui.close_menu();
                                            }
                                        });
                                        if isolated_cid.is_none() {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .small_button("Ред.")
                                                        .on_hover_text(
                                                            "Открыть изолированный Редактор кластера",
                                                        )
                                                        .clicked()
                                                    {
                                                        actions
                                                            .push(UiAction::EnterClusterEditor(cid));
                                                    }
                                                },
                                            );
                                        }
                                    });
                                })
                                .body(|ui| {
                                    for &panel_id in &cluster.panels {
                                        if let Some(panel) = scene.panels.get(panel_id) {
                                            let selected = ui_state.is_selected(panel_id);
                                            let is_clash = derived.is_clashing(panel_id);
                                            let has_lock = cluster.lock_for(panel_id).is_some();
                                            let mut text = panel.label.clone();
                                            if has_lock {
                                                text.push_str(" 🔒");
                                            }
                                            let rt = if is_clash {
                                                RichText::new(text)
                                                    .size(11.5)
                                                    .color(theme.danger.to_color32())
                                            } else {
                                                RichText::new(text).size(11.5)
                                            };
                                            let resp = ui.selectable_label(selected, rt);
                                            if resp.clicked() {
                                                if ui.input(|i| i.modifiers.ctrl) {
                                                    ui_state.toggle_select(panel_id);
                                                } else {
                                                    ui_state.select_single(Some(panel_id));
                                                }
                                            }
                                            resp.context_menu(|ui| {
                                                if ui.button("Дублировать рядом (Ctrl+D)").clicked() {
                                                    actions.push(UiAction::DuplicatePanel(panel_id));
                                                    ui.close_menu();
                                                }
                                                if ui.button("Отсоединить от кластера").clicked() {
                                                    actions.push(
                                                        UiAction::DetachPanelFromCluster(panel_id),
                                                    );
                                                    ui.close_menu();
                                                }
                                                if ui.button("Удалить панель").clicked() {
                                                    actions.push(UiAction::DeletePanel(panel_id));
                                                    ui.close_menu();
                                                }
                                            });
                                        }
                                    }
                                });
                            }

                            // 2. Unclustered (free) panels
                            if isolated_cid.is_none() {
                                let free_panels: Vec<_> = scene
                                    .panels
                                    .iter()
                                    .filter(|(pid, _)| scene.cluster_of_panel(*pid).is_none())
                                    .collect();
                                if !free_panels.is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Свободные панели")
                                            .size(10.0)
                                            .color(theme.text_muted.to_color32()),
                                    );
                                    for (panel_id, panel) in &free_panels {
                                        let selected = ui_state.is_selected(*panel_id);
                                        let is_clash = derived.is_clashing(*panel_id);
                                        let rt = if is_clash {
                                            RichText::new(&panel.label)
                                                .size(11.5)
                                                .color(theme.danger.to_color32())
                                        } else {
                                            RichText::new(&panel.label).size(11.5)
                                        };
                                        let resp = ui.selectable_label(selected, rt);
                                        if resp.clicked() {
                                            if ui.input(|i| i.modifiers.ctrl) {
                                                ui_state.toggle_select(*panel_id);
                                            } else {
                                                ui_state.select_single(Some(*panel_id));
                                            }
                                        }
                                        resp.context_menu(|ui| {
                                            if ui.button("Дублировать рядом (Ctrl+D)").clicked() {
                                                actions.push(UiAction::DuplicatePanel(*panel_id));
                                                ui.close_menu();
                                            }
                                            if !scene.clusters.is_empty() {
                                                ui.menu_button("Добавить в кластер", |ui| {
                                                    for (cid, cluster) in &scene.clusters {
                                                        if ui.button(&cluster.label).clicked() {
                                                            actions.push(
                                                                UiAction::AddPanelToCluster {
                                                                    cluster_id: cid,
                                                                    panel_id: *panel_id,
                                                                },
                                                            );
                                                            ui.close_menu();
                                                        }
                                                    }
                                                });
                                            }
                                            if ui.button("Удалить панель").clicked() {
                                                actions.push(UiAction::DeletePanel(*panel_id));
                                                ui.close_menu();
                                            }
                                        });
                                    }
                                    ui.add_space(4.0);
                                    if ui
                                        .add_sized(
                                            [216.0, 22.0],
                                            egui::Button::new(
                                                RichText::new("+ Сгруппировать свободные").size(10.5),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        actions.push(UiAction::GroupFreePanels);
                                    }
                                }

                                // Multi-selection cluster grouping button (Ctrl+Click 2+ panels)
                                if ui_state.selected_panels.len() >= 2 {
                                    ui.add_space(4.0);
                                    let lbl = format!(
                                        "📦 Сгруппировать выбранные ({})",
                                        ui_state.selected_panels.len()
                                    );
                                    if ui
                                        .add_sized(
                                            [216.0, 24.0],
                                            egui::Button::new(
                                                RichText::new(lbl)
                                                    .size(10.5)
                                                    .color(theme.accent.to_color32()),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        actions.push(UiAction::GroupSelectedPanels);
                                    }
                                }
                            }
                        }
                        LeftSubTab::Hardware => {
                            ui.label(
                                RichText::new("Фурнитура появится в Срезе 4.")
                                    .size(11.5)
                                    .color(theme.text_muted.to_color32()),
                            );
                        }
                        LeftSubTab::Materials => {
                            for (_, sheet) in &engine.scene().catalog.sheets {
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({:.0} мм)",
                                        sheet.name, sheet.thickness_mm
                                    ))
                                    .size(11.5),
                                );
                            }
                        }
                    });

                // Bottom sub-tabs matching test.html: Дерево | Фурнитура | Материалы
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (lbl, tab) in [
                            ("Дерево", LeftSubTab::Tree),
                            ("Фурнитура", LeftSubTab::Hardware),
                            ("Материалы", LeftSubTab::Materials),
                        ] {
                            let active = ui_state.left_sub_tab == tab;
                            if ui
                                .selectable_label(active, RichText::new(lbl).size(11.0))
                                .clicked()
                            {
                                ui_state.left_sub_tab = tab;
                            }
                        }
                    });
                    ui.separator();
                });
            });
        });
}

/// Draws the smoothly sliding Right "Свойства" floating panel with Preview→Commit DragValues.
pub fn draw_right_panel(
    ctx: &egui::Context,
    theme: &Theme,
    config: &mut AppConfig,
    right_ease: f32,
    engine: &Engine,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    let screen_w = ctx.screen_rect().width();
    let available_h = (ctx.screen_rect().height() - TOP_OFFSET - 114.0).max(160.0);

    // Fully collapsed: show ONLY crisp vertical tab strip (zero peeking text!)
    if right_ease <= 0.02 {
        egui::Area::new(egui::Id::new("right_dock_collapsed"))
            .anchor(Align2::RIGHT_TOP, egui::vec2(-10.0, TOP_OFFSET))
            .show(ctx, |ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(28.0, 172.0), egui::Sense::click());
                let fill = if resp.hovered() {
                    theme.bg_hover.to_color32()
                } else {
                    theme.bg_panel.to_color32()
                };
                ui.painter().rect(
                    rect,
                    CornerRadius::same(6),
                    fill,
                    Stroke::new(1.0_f32, theme.border.to_color32()),
                    egui::StrokeKind::Inside,
                );
                paint_icon(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(rect.center().x, rect.top() + 18.0),
                        egui::vec2(14.0, 14.0),
                    ),
                    Icon::ChevronLeft,
                    theme.accent.to_color32(),
                );
                for (i, ch) in "СВОЙСТВА".chars().enumerate() {
                    ui.painter().text(
                        egui::pos2(rect.center().x, rect.top() + 40.0 + i as f32 * 14.5),
                        Align2::CENTER_CENTER,
                        ch.to_string(),
                        egui::FontId::proportional(10.5),
                        theme.text_main.to_color32(),
                    );
                }
                if resp.on_hover_text("Развернуть свойства").clicked() {
                    config.right_panel_open = true;
                }
            });
        return;
    }

    let slide_x = screen_w - (RIGHT_W + 14.0) * right_ease;

    egui::Area::new(egui::Id::new("right_dock_open"))
        .fixed_pos(egui::pos2(slide_x, TOP_OFFSET))
        .show(ctx, |ui| {
            theme.floating_frame().show(ui, |ui| {
                ui.set_width(RIGHT_W - 16.0);
                ui.set_height(available_h);

                // Titlebar
                ui.horizontal(|ui| {
                    let (r, resp) =
                        ui.allocate_exact_size(egui::vec2(22.0, 20.0), egui::Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(
                            r,
                            CornerRadius::same(4),
                            theme.bg_hover.to_color32(),
                        );
                    }
                    paint_icon(
                        ui.painter(),
                        r.shrink(3.0),
                        Icon::ChevronRight,
                        theme.text_dim.to_color32(),
                    );
                    if resp.on_hover_text("Свернуть вправо").clicked() {
                        config.right_panel_open = false;
                    }
                    ui.label(RichText::new("Свойства").strong().size(11.5));
                    if let Some(pid) = ui_state.selected_panel
                        && let Some(panel) = engine.scene().panels.get(pid)
                    {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(&panel.label)
                                    .size(11.0)
                                    .color(theme.accent.to_color32()),
                            );
                        });
                    }
                });
                ui.separator();

                let Some(panel_id) = ui_state.selected_panel else {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Выберите панель кликом в 3D-сцене или в дереве проекта.")
                            .size(11.5)
                            .color(theme.text_muted.to_color32()),
                    );
                    return;
                };

                let Some(panel) = engine.scene().panels.get(panel_id) else {
                    ui_state.selected_panel = None;
                    return;
                };

                let catalog = &engine.scene().catalog;
                let thickness = panel.thickness_mm(catalog).unwrap_or(18.0);

                egui::ScrollArea::vertical()
                    .max_height((available_h - 42.0).max(120.0))
                    .show(ui, |ui| {
                        // 1. Геометрия и размеры (максимумы динамически зависят от формата листа и направления текстуры!)
                        section_header(ui, theme, "ГЕОМЕТРИЯ И РАЗМЕРЫ");
                        let (max_len_x, max_wid_y) = panel.max_dimensions_mm(catalog);
                        if let Some(ref shape) = panel.geometry.parametric {
                            match shape.clone() {
                                ParametricShape::Rectangle {
                                    mut length_mm,
                                    mut width_mm,
                                    corner_radii_mm,
                                } => {
                                    let p1 = drag_row_phase(
                                        ui,
                                        "Длина (X), мм",
                                        &mut length_mm,
                                        30.0..=max_len_x,
                                    );
                                    let p2 = drag_row_phase(
                                        ui,
                                        "Ширина (Y), мм",
                                        &mut width_mm,
                                        30.0..=max_wid_y,
                                    );
                                    if let Some(phase) = merge_phases(p1, p2) {
                                        actions.push(UiAction::ResizePanel {
                                            panel_id,
                                            new_shape: ParametricShape::Rectangle {
                                                length_mm,
                                                width_mm,
                                                corner_radii_mm,
                                            },
                                            phase,
                                        });
                                    }
                                }
                                ParametricShape::Circle { mut diameter_mm } => {
                                    let max_d = max_len_x.min(max_wid_y);
                                    if let Some(phase) = drag_row_phase(
                                        ui,
                                        "Диаметр, мм",
                                        &mut diameter_mm,
                                        30.0..=max_d,
                                    ) {
                                        actions.push(UiAction::ResizePanel {
                                            panel_id,
                                            new_shape: ParametricShape::Circle { diameter_mm },
                                            phase,
                                        });
                                    }
                                }
                                ParametricShape::Oval {
                                    mut length_mm,
                                    mut width_mm,
                                } => {
                                    let p1 = drag_row_phase(
                                        ui,
                                        "Ось X, мм",
                                        &mut length_mm,
                                        30.0..=max_len_x,
                                    );
                                    let p2 = drag_row_phase(
                                        ui,
                                        "Ось Y, мм",
                                        &mut width_mm,
                                        30.0..=max_wid_y,
                                    );
                                    if let Some(phase) = merge_phases(p1, p2) {
                                        actions.push(UiAction::ResizePanel {
                                            panel_id,
                                            new_shape: ParametricShape::Oval {
                                                length_mm,
                                                width_mm,
                                            },
                                            phase,
                                        });
                                    }
                                }
                                ParametricShape::RegularPolygon {
                                    sides,
                                    mut radius_mm,
                                } => {
                                    let max_r = max_len_x.min(max_wid_y) * 0.5;
                                    if let Some(phase) = drag_row_phase(
                                        ui,
                                        "Радиус, мм",
                                        &mut radius_mm,
                                        30.0..=max_r,
                                    ) {
                                        actions.push(UiAction::ResizePanel {
                                            panel_id,
                                            new_shape: ParametricShape::RegularPolygon {
                                                sides,
                                                radius_mm,
                                            },
                                            phase,
                                        });
                                    }
                                }
                                _ => {}
                            }
                        } else {
                            ui.label(
                                RichText::new("Кастомный 2D-контур (габариты Read-Only)")
                                    .size(11.0)
                                    .color(theme.warn.to_color32()),
                            );
                        }

                        // Направление текстуры (волокон) — динамически меняет макс. X / Y по формату листа!
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Текстура:").size(11.0));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let next_grain = match panel.grain_orientation {
                                    PanelGrain::AlongX => PanelGrain::AlongY,
                                    PanelGrain::AlongY => PanelGrain::AlongX,
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(panel.grain_orientation.label())
                                                .size(10.5),
                                        )
                                        .min_size(egui::vec2(142.0, 20.0)),
                                    )
                                    .on_hover_text(format!(
                                        "Макс. габарит по листу: {:.0} × {:.0} мм. Клик — повернуть текстуру на 90°",
                                        max_len_x, max_wid_y
                                    ))
                                    .clicked()
                                {
                                    actions.push(UiAction::SetPanelGrain {
                                        panel_id,
                                        grain: next_grain,
                                    });
                                }
                            });
                        });
                        ui.label(
                            RichText::new(format!(
                                "Лимит листа: макс. X = {:.0} мм, Y = {:.0} мм",
                                max_len_x, max_wid_y
                            ))
                            .size(10.0)
                            .color(theme.text_muted.to_color32()),
                        );

                        // Толщина строго Read-Only из материала
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Толщина (Z), мм")
                                    .size(11.5)
                                    .color(theme.text_dim.to_color32()),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{thickness:.1}"))
                                        .monospace()
                                        .size(11.5)
                                        .color(theme.text_muted.to_color32()),
                                )
                                .on_hover_text("Толщина определяется выбранным материалом плиты");
                            });
                        });

                        if ui
                            .add_sized([250.0, 26.0], egui::Button::new("Редактировать 2D-контур…"))
                            .clicked()
                        {
                            actions.push(UiAction::Notify(
                                "2D Редактор контура".to_owned(),
                                "2D-редактор контуров будет подключён в Срезе 3.".to_owned(),
                            ));
                        }

                        ui.add_space(4.0);
                        ui.separator();

                        // 2. Позиция и поворот в сцене (Z-up) с Preview → Commit склейкой!
                        section_header(ui, theme, "ПОЗИЦИЯ В СЦЕНЕ (Z-UP)");
                        let t_vec = panel.transform.translation.vector;
                        let (mut px, mut py, mut pz) = (t_vec.x, t_vec.y, t_vec.z);

                        // Sync cached UI Euler angles ONLY when selection changed or quaternion was modified externally
                        // (e.g. Undo/Redo). Avoids gimbal-lock / ±90° RY flip while storing exact quaternions in the scene.
                        let [mut rx, mut ry, mut rz] = match ui_state.inspector_euler {
                            Some((cached_id, angles)) if cached_id == panel_id => {
                                let q_cached = Quat::from_euler_angles(
                                    angles[0].to_radians(),
                                    angles[1].to_radians(),
                                    angles[2].to_radians(),
                                );
                                let dot = q_cached
                                    .coords
                                    .dot(&panel.transform.rotation.coords)
                                    .abs();
                                if dot > 1.0 - 1e-5 {
                                    angles
                                } else {
                                    let (rx_r, ry_r, rz_r) =
                                        panel.transform.rotation.euler_angles();
                                    let fresh = [
                                        clean_zero(rx_r.to_degrees()),
                                        clean_zero(ry_r.to_degrees()),
                                        clean_zero(rz_r.to_degrees()),
                                    ];
                                    ui_state.inspector_euler = Some((panel_id, fresh));
                                    fresh
                                }
                            }
                            _ => {
                                let (rx_r, ry_r, rz_r) = panel.transform.rotation.euler_angles();
                                let fresh = [
                                    clean_zero(rx_r.to_degrees()),
                                    clean_zero(ry_r.to_degrees()),
                                    clean_zero(rz_r.to_degrees()),
                                ];
                                ui_state.inspector_euler = Some((panel_id, fresh));
                                fresh
                            }
                        };

                        let mut move_phase: Option<CommandPhase> = None;
                        for p in [
                            drag_row_phase(ui, "X, мм", &mut px, -10_000.0..=10_000.0),
                            drag_row_phase(ui, "Y, мм", &mut py, -10_000.0..=10_000.0),
                            drag_row_phase(ui, "Z (высота), мм", &mut pz, -10_000.0..=10_000.0),
                            drag_row_phase(ui, "Поворот RX, °", &mut rx, -360.0..=360.0),
                            drag_row_phase(ui, "Поворот RY, °", &mut ry, -360.0..=360.0),
                            drag_row_phase(ui, "Поворот RZ, °", &mut rz, -360.0..=360.0),
                        ] {
                            move_phase = merge_phases(move_phase, p);
                        }

                        if let Some(phase) = move_phase {
                            ui_state.inspector_euler = Some((panel_id, [rx, ry, rz]));
                            let rot = Quat::from_euler_angles(
                                rx.to_radians(),
                                ry.to_radians(),
                                rz.to_radians(),
                            );
                            let iso = Isometry3::from_parts(Vec3::new(px, py, pz).into(), rot);
                            actions.push(UiAction::MovePanel {
                                panel_id,
                                new_transform: iso,
                                phase,
                            });
                        }

                        // Быстрые кнопки поворота +90° и сброс
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for (lbl, axis_idx) in [("X+90°", 0usize), ("Y+90°", 1), ("Z+90°", 2)] {
                                if ui
                                    .add_sized(
                                        [56.0, 22.0],
                                        egui::Button::new(RichText::new(lbl).size(10.5)),
                                    )
                                    .clicked()
                                {
                                    let mut next = [rx, ry, rz];
                                    next[axis_idx] = ((next[axis_idx] + 90.0 + 360.0) % 720.0) - 360.0;
                                    ui_state.inspector_euler = Some((panel_id, next));
                                    let rot = Quat::from_euler_angles(
                                        next[0].to_radians(),
                                        next[1].to_radians(),
                                        next[2].to_radians(),
                                    );
                                    actions.push(UiAction::MovePanel {
                                        panel_id,
                                        new_transform: Isometry3::from_parts(
                                            panel.transform.translation,
                                            rot,
                                        ),
                                        phase: CommandPhase::Commit,
                                    });
                                }
                            }
                            if ui
                                .add_sized(
                                    [60.0, 22.0],
                                    egui::Button::new(RichText::new("Сброс").size(10.5)),
                                )
                                .on_hover_text("Сбросить поворот в (0°, 0°, 0°)")
                                .clicked()
                            {
                                ui_state.inspector_euler = Some((panel_id, [0.0, 0.0, 0.0]));
                                actions.push(UiAction::MovePanel {
                                    panel_id,
                                    new_transform: Isometry3::from_parts(
                                        panel.transform.translation,
                                        Quat::identity(),
                                    ),
                                    phase: CommandPhase::Commit,
                                });
                            }
                        });

                        ui.add_space(4.0);
                        ui.separator();

                        // 3. Материал и облицовка
                        section_header(ui, theme, "МАТЕРИАЛ И ОБЛИЦОВКА");
                        let current_mat_name = catalog
                            .sheets
                            .get(panel.material)
                            .map_or("Не выбран", |m| m.name.as_str());

                        egui::ComboBox::from_id_salt("panel_material_combo")
                            .width(248.0)
                            .selected_text(current_mat_name)
                            .show_ui(ui, |ui| {
                                for (mat_id, sheet) in &catalog.sheets {
                                    let selected = mat_id == panel.material;
                                    if ui.selectable_label(selected, &sheet.name).clicked()
                                        && !selected
                                    {
                                        actions.push(UiAction::SetPanelMaterial {
                                            panel_id,
                                            material_id: mat_id,
                                        });
                                    }
                                }
                            });

                        // 2×2 edge-banding chips matching test.html
                        egui::Grid::new("edge_chips_grid")
                            .num_columns(2)
                            .spacing([6.0, 5.0])
                            .show(ui, |ui| {
                                for (side, val) in [("Верх:", "2.0 мм"), ("Низ:", "0.4 мм")] {
                                    edge_chip(ui, theme, side, val);
                                }
                                ui.end_row();
                                for (side, val) in [("Лево:", "2.0 мм"), ("Право:", "Нет")] {
                                    edge_chip(ui, theme, side, val);
                                }
                                ui.end_row();
                            });

                        // 4. Кластер и замок размера (DimensionLock)
                        if let Some(cid) = engine.scene().cluster_of_panel(panel_id)
                            && let Some(cluster) = engine.scene().clusters.get(cid)
                        {
                            ui.add_space(4.0);
                            ui.separator();
                            section_header(ui, theme, "КЛАСТЕР И АВТО-СВЯЗИ");
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&cluster.label)
                                        .size(11.5)
                                        .strong()
                                        .color(theme.accent.to_color32()),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if matches!(
                                            engine.active_session_kind(),
                                            SessionKind::MainAssembly
                                        ) && ui.small_button("Редактор…").clicked()
                                        {
                                            actions.push(UiAction::EnterClusterEditor(cid));
                                        }
                                    },
                                );
                            });

                            let current_lock = cluster.lock_for(panel_id);
                            let lock_label = match current_lock {
                                None => "Свободно (тянется)",
                                Some(DimensionLock::LockLength) => "Замок длины (X)",
                                Some(DimensionLock::LockWidth) => "Замок ширины (Y)",
                                Some(DimensionLock::LockBoth) => "Замок размеров (X+Y)",
                                Some(DimensionLock::LockFixed) => "Зафиксирована",
                            };
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Замок:").size(11.0));
                                egui::ComboBox::from_id_salt("panel_dim_lock_combo")
                                    .width(176.0)
                                    .selected_text(lock_label)
                                    .show_ui(ui, |ui| {
                                        for (lbl, val) in [
                                            ("Свободно (тянется)", None),
                                            ("Замок длины (X)", Some(DimensionLock::LockLength)),
                                            ("Замок ширины (Y)", Some(DimensionLock::LockWidth)),
                                            ("Замок размеров (X+Y)", Some(DimensionLock::LockBoth)),
                                            ("Зафиксирована", Some(DimensionLock::LockFixed)),
                                        ] {
                                            if ui
                                                .selectable_label(current_lock == val, lbl)
                                                .clicked()
                                                && current_lock != val
                                            {
                                                actions.push(UiAction::SetDimensionLock {
                                                    cluster_id: cid,
                                                    panel_id,
                                                    lock: val,
                                                });
                                            }
                                        }
                                    });
                            });
                        } else if !engine.scene().clusters.is_empty() {
                            ui.add_space(4.0);
                            ui.separator();
                            section_header(ui, theme, "ПРИКРЕПИТЬ К КЛАСТЕРУ");
                            let scene = engine.scene();
                            let derived = engine.derived();
                            for (cid, cluster) in &scene.clusters {
                                let members = scene.collect_cluster_panels(cid);
                                let touches = derived.contacts.iter().any(|c| {
                                    (c.panel_a == panel_id && members.contains(&c.panel_b))
                                        || (c.panel_b == panel_id && members.contains(&c.panel_a))
                                });
                                let lbl = if touches {
                                    format!("+ В «{}» (касается!)", cluster.label)
                                } else {
                                    format!("+ В «{}»", cluster.label)
                                };
                                let rt = if touches {
                                    RichText::new(lbl)
                                        .size(11.0)
                                        .color(theme.ok.to_color32())
                                } else {
                                    RichText::new(lbl).size(11.0)
                                };
                                if ui
                                    .add_sized([248.0, 22.0], egui::Button::new(rt))
                                    .clicked()
                                {
                                    actions.push(UiAction::AddPanelToCluster {
                                        cluster_id: cid,
                                        panel_id,
                                    });
                                }
                            }
                        }

                        ui.add_space(4.0);
                        ui.separator();

                        // 5. Кинематика (Joint) matching test.html
                        section_header(ui, theme, "КИНЕМАТИКА (JOINT)");
                        ui.add(
                            egui::Slider::new(&mut ui_state.kinematic_preview, 0.0..=100.0)
                                .suffix("%"),
                        );
                    });
            });
        });
}

fn section_header(ui: &mut egui::Ui, theme: &Theme, title: &str) {
    ui.label(
        RichText::new(title)
            .size(10.0)
            .strong()
            .color(theme.text_muted.to_color32()),
    );
}

fn edge_chip(ui: &mut egui::Ui, theme: &Theme, side: &str, val: &str) {
    egui::Frame::NONE
        .fill(theme.bg_input.to_color32())
        .stroke(Stroke::new(1.0_f32, theme.border.to_color32()))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.set_width(106.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(side)
                        .size(10.5)
                        .color(theme.text_dim.to_color32()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(val)
                            .size(10.5)
                            .strong()
                            .color(theme.accent.to_color32()),
                    );
                });
            });
        });
}

/// Renders a labeled numeric `DragValue` that emits:
/// - `Some(CommandPhase::Preview)` on intermediate drag frames (0 history entries!)
/// - `Some(CommandPhase::Commit)` ONLY when dragging finishes (`drag_stopped`) or keyboard edit commits (`lost_focus`).
fn drag_row_phase(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> Option<CommandPhase> {
    let mut phase = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let resp = ui.add(
                egui::DragValue::new(value)
                    .range(range)
                    .speed(0.5)
                    .fixed_decimals(1),
            );
            if resp.dragged() {
                ui.ctx().request_repaint();
            }
            if resp.drag_stopped() || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                phase = Some(CommandPhase::Commit);
            } else if resp.changed() {
                // While actively dragging or typing -> Preview only (no Undo spam!)
                if resp.dragged() || resp.has_focus() {
                    phase = Some(CommandPhase::Preview);
                } else {
                    phase = Some(CommandPhase::Commit);
                }
            }
        });
    });
    phase
}

fn merge_phases(a: Option<CommandPhase>, b: Option<CommandPhase>) -> Option<CommandPhase> {
    match (a, b) {
        (Some(CommandPhase::Commit), _) | (_, Some(CommandPhase::Commit)) => {
            Some(CommandPhase::Commit)
        }
        (Some(CommandPhase::Preview), _) | (_, Some(CommandPhase::Preview)) => {
            Some(CommandPhase::Preview)
        }
        (None, None) => None,
    }
}

fn clean_zero(v: f64) -> f64 {
    if v.abs() < 1e-9 { 0.0 } else { v }
}
