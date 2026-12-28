//! High-fidelity floating overlays matching `ui_examples/test.html`:
//! - Planes widget with painted RGB `Z-up` axis triad sliding smoothly with right panel
//! - Bottom-center Camera toolbar with vector outline icons
//! - Bottom visual `Undo / Redo` History Timeline dock with orange vertical marker
//! - Independent Toast overlay (stays visible when side panels collapse!)
//! - Status footer + Settings & Themes modal

use antares_engine::{Engine, SessionKind};
use antares_render::{Camera3D, ProjectionMode, ViewPreset};
use antares_tools::DragMode;
use egui::{Align2, CornerRadius, RichText, Stroke};

use crate::config::AppConfig;
use crate::theme::{Theme, ThemeRegistry};
use crate::ui::icons::{Icon, paint_axis_triad, paint_icon};
use crate::ui::side_panels::right_panel_occupied_width;
use crate::ui::{CameraToolMode, UiAction, UiState};

/// Draws the floating "Плоскости" widget with painted `Z-up` axis triad, right-aligned 12px left of right panel.
pub fn draw_planes_widget(
    ctx: &egui::Context,
    theme: &Theme,
    right_ease: f32,
    camera: &Camera3D,
    actions: &mut Vec<UiAction>,
) {
    let right_offset = -(right_panel_occupied_width(right_ease) + 12.0);

    egui::Area::new(egui::Id::new("planes_widget"))
        .anchor(Align2::RIGHT_TOP, egui::vec2(right_offset, 148.0))
        .show(ctx, |ui| {
            theme.floating_frame().show(ui, |ui| {
                ui.set_width(126.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Плоскости")
                            .size(10.5)
                            .color(theme.text_dim.to_color32()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mode_lbl = match camera.projection {
                            ProjectionMode::Perspective => "ИЗО",
                            ProjectionMode::Orthographic => "ОРТО",
                        };
                        ui.label(
                            RichText::new(mode_lbl)
                                .size(10.0)
                                .strong()
                                .color(theme.accent.to_color32()),
                        );
                    });
                });

                // Painted RGB Z-up axis triad matching test.html
                let (triad_rect, triad_resp) =
                    ui.allocate_exact_size(egui::vec2(120.0, 56.0), egui::Sense::click());
                paint_axis_triad(ui.painter(), triad_rect.center() + egui::vec2(0.0, 4.0));
                if triad_resp
                    .on_hover_text("Клик — сбросить вид в Изометрию (3D)")
                    .clicked()
                {
                    actions.push(UiAction::SetCameraPreset(ViewPreset::Isometric));
                }

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for (lbl, preset) in [
                        ("XY", ViewPreset::TopXY),
                        ("XZ", ViewPreset::FrontXZ),
                        ("YZ", ViewPreset::RightYZ),
                        ("3D", ViewPreset::Isometric),
                    ] {
                        if ui
                            .add_sized(
                                [28.0, 20.0],
                                egui::Button::new(RichText::new(lbl).size(10.0)),
                            )
                            .clicked()
                        {
                            actions.push(UiAction::SetCameraPreset(preset));
                        }
                    }
                });
            });
        });
}

/// Draws the independent system toast notification (always visible even when side panels collapse).
pub fn draw_toast_overlay(
    ctx: &egui::Context,
    theme: &Theme,
    right_ease: f32,
    ui_state: &mut UiState,
) {
    let Some(toast) = ui_state.toast.clone() else {
        return;
    };
    let right_offset = -(right_panel_occupied_width(right_ease) + 12.0);
    let accent = if toast.is_error {
        theme.danger.to_color32()
    } else {
        theme.accent.to_color32()
    };

    egui::Area::new(egui::Id::new("independent_toast_overlay"))
        .anchor(Align2::RIGHT_BOTTOM, egui::vec2(right_offset, -86.0))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme.bg_panel.to_color32())
                .stroke(Stroke::new(1.5_f32, accent))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(268.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&toast.title).strong().size(11.5).color(accent));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("✕").clicked() {
                                ui_state.toast = None;
                            }
                        });
                    });
                    ui.label(
                        RichText::new(&toast.body)
                            .size(11.0)
                            .color(theme.text_dim.to_color32()),
                    );
                });
        });
}

/// Draws the bottom-center camera toolbar (`Орбита / Сдвиг / Зум | Показать всё / Перспектива`).
pub fn draw_camera_toolbar(
    ctx: &egui::Context,
    theme: &Theme,
    camera: &Camera3D,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    egui::Area::new(egui::Id::new("camera_toolbar"))
        .anchor(Align2::CENTER_BOTTOM, egui::vec2(0.0, -86.0))
        .show(ctx, |ui| {
            theme.floating_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (ico, lbl, mode) in [
                        (Icon::Orbit, "Орбита", CameraToolMode::Orbit),
                        (Icon::Pan, "Сдвиг", CameraToolMode::Pan),
                        (Icon::Zoom, "Зум", CameraToolMode::Zoom),
                    ] {
                        let active = ui_state.camera_mode == mode;
                        if cam_icon_btn(ui, theme, ico, lbl, active) {
                            ui_state.camera_mode = mode;
                        }
                    }

                    ui.separator();
                    if cam_icon_btn(ui, theme, Icon::FitAll, "Показать всё", false) {
                        actions.push(UiAction::FitAll);
                    }

                    let (proj_lbl, next_proj) = match camera.projection {
                        ProjectionMode::Perspective => ("Перспектива", ProjectionMode::Orthographic),
                        ProjectionMode::Orthographic => ("Ортография", ProjectionMode::Perspective),
                    };
                    if cam_icon_btn(ui, theme, Icon::Cube, proj_lbl, false) {
                        actions.push(UiAction::ToggleProjection(next_proj));
                    }
                });
            });
        });
}

fn cam_icon_btn(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: Icon,
    label: &str,
    active: bool,
) -> bool {
    let w = (label.chars().count() as f32 * 6.5 + 30.0).max(66.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 26.0), egui::Sense::click());
    let bg = if active {
        theme.accent_soft.to_color32()
    } else if resp.hovered() {
        theme.bg_hover.to_color32()
    } else {
        egui::Color32::TRANSPARENT
    };
    let stroke = if active {
        Stroke::new(1.0_f32, theme.accent.to_color32())
    } else {
        Stroke::NONE
    };
    ui.painter()
        .rect(rect, CornerRadius::same(5), bg, stroke, egui::StrokeKind::Inside);
    let fg = if active {
        theme.accent.to_color32()
    } else if resp.hovered() {
        theme.text_main.to_color32()
    } else {
        theme.text_dim.to_color32()
    };
    let ico_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        egui::vec2(14.0, 14.0),
    );
    paint_icon(ui.painter(), ico_rect, icon, fg);
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.0),
        fg,
    );
    resp.clicked()
}

/// Draws the bottom visual `Undo / Redo` History Timeline dock matching `test.html` with orange marker.
pub fn draw_history_timeline(
    ctx: &egui::Context,
    theme: &Theme,
    engine: &Engine,
    actions: &mut Vec<UiAction>,
) {
    let full_w = (ctx.screen_rect().width() - 28.0).max(320.0);

    egui::Area::new(egui::Id::new("history_timeline_dock"))
        .anchor(Align2::CENTER_BOTTOM, egui::vec2(0.0, -32.0))
        .show(ctx, |ui| {
            theme.floating_frame().show(ui, |ui| {
                ui.set_width(full_w);
                ui.set_height(36.0);
                ui.horizontal_centered(|ui| {
                    let cursor = engine.history_cursor();
                    let entries = engine.history_entries();

                    if tl_nav_btn(ui, theme, Icon::ChevronLeft, cursor > 0, "Шаг назад") {
                        actions.push(UiAction::Undo);
                    }
                    if tl_nav_btn(ui, theme, Icon::Play, false, "Воспроизвести историю") {
                        actions.push(UiAction::JumpToHistory(entries.len().saturating_sub(1)));
                    }
                    if tl_nav_btn(
                        ui,
                        theme,
                        Icon::ChevronRight,
                        cursor + 1 < entries.len(),
                        "Шаг вперёд",
                    ) {
                        actions.push(UiAction::Redo);
                    }
                    ui.separator();

                    egui::ScrollArea::horizontal()
                        .id_salt("timeline_items_scroll")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for (idx, entry) in entries.iter().enumerate() {
                                    let is_cur = idx == cursor;
                                    let is_future = idx > cursor;

                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(30.0, 30.0),
                                        egui::Sense::click(),
                                    );
                                    let fill = if is_cur {
                                        theme.accent_soft.to_color32()
                                    } else {
                                        theme.bg_surface.to_color32()
                                    };
                                    let border_col = if is_cur || resp.hovered() {
                                        theme.accent.to_color32()
                                    } else {
                                        theme.border.to_color32()
                                    };
                                    ui.painter().rect(
                                        rect,
                                        CornerRadius::same(5),
                                        fill,
                                        Stroke::new(1.0_f32, border_col),
                                        egui::StrokeKind::Inside,
                                    );
                                    let ico_col = if is_future {
                                        theme.text_muted.to_color32()
                                    } else if is_cur {
                                        theme.accent.to_color32()
                                    } else {
                                        theme.text_dim.to_color32()
                                    };
                                    paint_icon(
                                        ui.painter(),
                                        rect.shrink(7.0),
                                        Icon::Rectangle,
                                        ico_col,
                                    );
                                    if resp
                                        .on_hover_text(format!("{idx}. {}", entry.label))
                                        .clicked()
                                    {
                                        actions.push(UiAction::JumpToHistory(idx));
                                    }

                                    // Orange vertical timeline marker right after active cursor step
                                    if is_cur {
                                        let (m_rect, _) = ui.allocate_exact_size(
                                            egui::vec2(6.0, 34.0),
                                            egui::Sense::hover(),
                                        );
                                        let cx = m_rect.center().x;
                                        ui.painter().line_segment(
                                            [
                                                egui::pos2(cx, m_rect.top()),
                                                egui::pos2(cx, m_rect.bottom()),
                                            ],
                                            Stroke::new(2.0_f32, theme.accent.to_color32()),
                                        );
                                        ui.painter().rect_filled(
                                            egui::Rect::from_center_size(
                                                egui::pos2(cx, m_rect.top() + 2.0),
                                                egui::vec2(8.0, 5.0),
                                            ),
                                            CornerRadius::same(1),
                                            theme.accent.to_color32(),
                                        );
                                    }
                                }
                            });
                        });
                });
            });
        });
}

fn tl_nav_btn(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: Icon,
    enabled: bool,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(26.0, 26.0),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    ui.painter().rect(
        rect,
        CornerRadius::same(4),
        theme.bg_input.to_color32(),
        Stroke::new(1.0_f32, theme.border.to_color32()),
        egui::StrokeKind::Inside,
    );
    let col = if enabled {
        theme.text_main.to_color32()
    } else {
        theme.text_muted.to_color32()
    };
    paint_icon(ui.painter(), rect.shrink(6.0), icon, col);
    let clicked = enabled && resp.clicked();
    resp.on_hover_text(tooltip);
    clicked
}

/// Draws the isolated Cluster Editor top banner (`ui_examples/test3.html`) with breadcrumbs,
/// Ghost Context toggle, and atomic "Сохранить кластер / Отмена" actions.
pub fn draw_cluster_editor_banner(
    ctx: &egui::Context,
    theme: &Theme,
    engine: &Engine,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    if !matches!(engine.active_session_kind(), SessionKind::ClusterEdit { .. }) {
        return;
    }

    egui::Area::new(egui::Id::new("cluster_editor_banner"))
        .anchor(Align2::CENTER_TOP, egui::vec2(0.0, 126.0))
        .show(ctx, |ui| {
            theme.floating_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let crumbs = engine.breadcrumbs().join("  ›  ");
                    ui.label(
                        RichText::new(format!("Редактор кластера:  {crumbs}"))
                            .strong()
                            .size(11.5)
                            .color(theme.accent.to_color32()),
                    );
                    ui.separator();
                    ui.checkbox(&mut ui_state.ghost_context, "Призрак окружения (Ghost)");
                    ui.separator();
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("✓ Сохранить в сборку")
                                    .size(11.0)
                                    .color(theme.ok.to_color32()),
                            )
                            .fill(theme.bg_input.to_color32())
                            .stroke(Stroke::new(1.0_f32, theme.ok.to_color32())),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::CommitClusterEditor);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("✕ Отмена")
                                    .size(11.0)
                                    .color(theme.danger.to_color32()),
                            )
                            .fill(theme.bg_input.to_color32())
                            .stroke(Stroke::new(1.0_f32, theme.border.to_color32())),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::CancelClusterEditor);
                    }
                });
            });
        });
}

/// Draws the bottom status footer matching `test.html`.
pub fn draw_status_footer(
    ctx: &egui::Context,
    theme: &Theme,
    config: &AppConfig,
    engine: &Engine,
    ui_state: &UiState,
    active_drag_mode: DragMode,
    actions: &mut Vec<UiAction>,
) {
    let frame = egui::Frame::NONE
        .fill(theme.bg_topbar.to_color32())
        .stroke(Stroke::new(1.0_f32, theme.border.to_color32()))
        .inner_margin(egui::Margin::symmetric(12, 2));

    egui::TopBottomPanel::bottom("antares_status_footer")
        .exact_height(24.0)
        .frame(frame)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new("Antares Ready")
                        .size(11.0)
                        .color(theme.text_muted.to_color32()),
                );
                ui.label(
                    RichText::new(format!("Режим: {}", active_drag_mode.label()))
                        .size(10.5)
                        .color(theme.accent.to_color32()),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "Панелей: {} | Кластеров: {} | Стыков: {}",
                            engine.scene().panels.len(),
                            engine.scene().clusters.len(),
                            engine.derived().contacts.len(),
                        ))
                        .monospace()
                        .size(10.5)
                        .color(theme.text_dim.to_color32()),
                    );
                    let step_lbl = if (config.grid_step_mm - 0.5).abs() < 1e-3 {
                        "Шаг: 0.5мм".to_owned()
                    } else {
                        format!("Шаг: {}мм", config.grid_step_mm as i32)
                    };
                    if ui
                        .small_button(step_lbl)
                        .on_hover_text("Клик — переключить шаг перемещения (0.5 / 1 / 5 / 10 / 32 мм)")
                        .clicked()
                    {
                        actions.push(UiAction::CycleGridStep);
                    }
                    let snap_lbl = if ui_state.snap_enabled {
                        "Магнит: ВКЛ"
                    } else {
                        "Магнит: ВЫКЛ"
                    };
                    if ui
                        .small_button(snap_lbl)
                        .on_hover_text("Включить / выключить магнитное прилипание граней")
                        .clicked()
                    {
                        actions.push(UiAction::ToggleSnap);
                    }
                    let stop_lbl = if ui_state.collision_stop {
                        "Упор: ВКЛ"
                    } else {
                        "Упор: ВЫКЛ"
                    };
                    if ui
                        .small_button(stop_lbl)
                        .on_hover_text(
                            "Физический упор: запрещает протаскивать панели насквозь (зажмите Space для временного прохода)",
                        )
                        .clicked()
                    {
                        actions.push(UiAction::ToggleCollisionStop);
                    }
                });
            });
        });
}

/// Draws the Validator diagnostics drawer and Settings/Themes modal window.
pub fn draw_modals(
    ctx: &egui::Context,
    theme: &Theme,
    themes: &ThemeRegistry,
    config: &AppConfig,
    engine: &Engine,
    right_ease: f32,
    render_strategy_name: &str,
    ui_state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    if ui_state.validator_drawer_open {
        let right_offset = -(right_panel_occupied_width(right_ease) + 12.0);
        egui::Area::new(egui::Id::new("validator_drawer"))
            .anchor(Align2::RIGHT_TOP, egui::vec2(right_offset, 276.0))
            .show(ctx, |ui| {
                theme.floating_frame().show(ui, |ui| {
                    ui.set_width(296.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Диагностика модели (Валидатор)").strong().size(12.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("✕").clicked() {
                                ui_state.validator_drawer_open = false;
                            }
                        });
                    });
                    ui.separator();

                    let derived = engine.derived();
                    let scene = engine.scene();

                    if derived.clashes.is_empty() {
                        ui.label(
                            RichText::new("✓ Статических коллизий (Hard Clash) не обнаружено.")
                                .size(11.5)
                                .color(theme.ok.to_color32()),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "⚠ Обнаружено пересечений: {}",
                                derived.clashes.len()
                            ))
                            .strong()
                            .size(11.5)
                            .color(theme.danger.to_color32()),
                        );
                        ui.add_space(4.0);
                        for clash in &derived.clashes {
                            let name_a = scene
                                .panels
                                .get(clash.panel_a)
                                .map_or("?", |p| p.label.as_str());
                            let name_b = scene
                                .panels
                                .get(clash.panel_b)
                                .map_or("?", |p| p.label.as_str());
                            let msg = format!(
                                "• {name_a} ↔ {name_b} (проникн. {:.1} мм)",
                                clash.penetration_mm
                            );
                            if ui
                                .selectable_label(
                                    false,
                                    RichText::new(msg)
                                        .size(11.0)
                                        .color(theme.danger.to_color32()),
                                )
                                .on_hover_text("Клик — выделить панель")
                                .clicked()
                            {
                                ui_state.select_single(Some(clash.panel_a));
                            }
                        }
                    }

                    if !derived.disconnected_cluster_panels.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "⚠ Несвязанных деталей в кластерах: {}",
                                derived.disconnected_cluster_panels.len()
                            ))
                            .strong()
                            .size(11.0)
                            .color(theme.warn.to_color32()),
                        );
                        for disc in &derived.disconnected_cluster_panels {
                            let p_name = scene
                                .panels
                                .get(disc.panel_id)
                                .map_or("?", |p| p.label.as_str());
                            let c_name = scene
                                .clusters
                                .get(disc.cluster_id)
                                .map_or("?", |c| c.label.as_str());
                            ui.horizontal(|ui| {
                                if ui
                                    .selectable_label(
                                        false,
                                        RichText::new(format!(
                                            "• {p_name} (в «{c_name}»)"
                                        ))
                                        .size(10.5)
                                        .color(theme.warn.to_color32()),
                                    )
                                    .on_hover_text("Клик — выделить панель")
                                    .clicked()
                                {
                                    ui_state.select_single(Some(disc.panel_id));
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Отцепить").clicked() {
                                            actions.push(UiAction::DetachPanelFromCluster(
                                                disc.panel_id,
                                            ));
                                        }
                                    },
                                );
                            });
                        }
                    }

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Авто-контактов граней: {}",
                            derived.contacts.len()
                        ))
                        .size(11.0)
                        .color(theme.text_dim.to_color32()),
                    );
                });
            });
    }

    if ui_state.settings_open {
        let mut open = ui_state.settings_open;
        egui::Window::new("Параметры и цветовые темы Antares")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                ui.label(RichText::new("Цветовая тема интерфейса").strong());
                ui.add_space(4.0);
                for (idx, item) in themes.all().iter().enumerate() {
                    let selected = item.name == themes.active().name;
                    if ui.selectable_label(selected, &item.name).clicked() {
                        actions.push(UiAction::SelectTheme(idx));
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Обновить из themes/").clicked() {
                        actions.push(UiAction::ReloadThemes);
                    }
                    if ui.button("Экспорт шаблона JSON").clicked() {
                        actions.push(UiAction::ExportThemeTemplate);
                    }
                });
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Папка пользовательских тем: {}",
                        config.themes_dir.display()
                    ))
                    .size(10.5)
                    .color(theme.text_muted.to_color32()),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Стратегия рендера: {render_strategy_name}"))
                            .size(11.0),
                    );
                    if ui.small_button("Переключить").clicked() {
                        actions.push(UiAction::ToggleRenderStrategy);
                    }
                });
                ui.add_space(6.0);
                if ui.button("Сохранить настройки").clicked() {
                    actions.push(UiAction::SaveConfig);
                }
            });
        ui_state.settings_open = open;
    }
}
