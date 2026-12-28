//! Top-level [`AntaresApp`] coordinating `Engine`, `RenderSceneBuilder`, `Camera3D`,
//! `ThemeRegistry`, `AppConfig`, and the modular floating CAD UI.

use std::sync::Arc;

use antares_domain::{
    Cluster, EntityMeta, GrainDirection, MaterialId, Panel, PanelId, Scene, SheetMaterial,
};
use antares_engine::{
    AddPanelCommand, AddToClusterCommand, ClonePanelCommand, CommandPhase, CreateClusterCommand,
    DeletePanelCommand, DetachFromClusterCommand, Engine, MovePanelCommand, ResizePanelCommand,
    SessionKind, SetDimensionLockCommand, SetPanelGrainCommand, SetPanelMaterialCommand,
    UngroupClusterCommand,
};
use antares_geom::{Isometry3, Point3, Quat, Vec3};
use antares_render::{AntaresRenderer, Camera3D};
use antares_tools::{
    DragMode, GizmoManipulator, SnapConfig, SnapGuide, TransformManipulator,
};
use eframe::egui_wgpu;

use crate::config::AppConfig;
use crate::render_bridge::{
    CachedLocalMeshBuilder, ImmediateRebuildBuilder, RenderBuildContext, RenderSceneBuilder,
    pick_panel,
};
use crate::theme::ThemeRegistry;
use crate::ui::{
    CameraToolMode, ToastMessage, UiAction, UiState, overlays, ribbon, side_panels, top_bar,
};
use crate::viewport_widget::ViewportPaintCallback;

/// Main desktop application state.
pub struct AntaresApp {
    engine: Engine,
    camera: Camera3D,
    scene_builder: Box<dyn RenderSceneBuilder>,
    use_cached_builder: bool,
    manipulator: Box<dyn TransformManipulator>,
    snap_guides: Vec<SnapGuide>,
    config: AppConfig,
    themes: ThemeRegistry,
    ui_state: UiState,
    default_material: MaterialId,
    panel_counter: u32,
    cluster_counter: u32,
    left_anim: f32,
    right_anim: f32,
}

impl AntaresApp {
    /// Initializes the `wgpu` renderer resource, loads config & themes, and seeds a starter 3D cabinet.
    #[must_use]
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load(&AppConfig::default_path());
        let themes = ThemeRegistry::load(&config.themes_dir, &config.active_theme);
        themes.active().apply_to_egui(&cc.egui_ctx);

        if let Some(render_state) = &cc.wgpu_render_state {
            let renderer = AntaresRenderer::new(
                &render_state.device,
                render_state.target_format,
                Some(wgpu::TextureFormat::Depth32Float),
            );
            render_state
                .renderer
                .write()
                .callback_resources
                .insert(renderer);
        }

        let (scene, default_material) = build_starter_scene();
        let mut ui_state = UiState::default();
        ui_state.select_single(scene.panels.keys().next());
        let engine = Engine::new(scene);

        let left_anim = if config.left_panel_open { 1.0 } else { 0.0 };
        let right_anim = if config.right_panel_open { 1.0 } else { 0.0 };

        Self {
            engine,
            camera: Camera3D::default(),
            scene_builder: Box::new(CachedLocalMeshBuilder::default()),
            use_cached_builder: true,
            manipulator: Box::new(GizmoManipulator::new()),
            snap_guides: Vec::new(),
            config,
            themes,
            ui_state,
            default_material,
            panel_counter: 5,
            cluster_counter: 2,
            left_anim,
            right_anim,
        }
    }

    fn current_drag_mode(&self, ctx: &egui::Context) -> DragMode {
        if let Some(active) = self.manipulator.active_mode() {
            return active;
        }
        ctx.input(|i| {
            if i.modifiers.shift {
                DragMode::Stretch
            } else if i.modifiers.alt {
                DragMode::Detach
            } else if i.modifiers.ctrl {
                DragMode::CloneAndSnap
            } else {
                DragMode::RigidCluster
            }
        })
    }

    fn isolated_cluster_panels(&self) -> Option<Vec<PanelId>> {
        match self.engine.active_session_kind() {
            SessionKind::ClusterEdit { cluster_id } => {
                Some(self.engine.scene().collect_cluster_panels(*cluster_id))
            }
            _ => None,
        }
    }

    fn handle_shortcuts(&self, ctx: &egui::Context, actions: &mut Vec<UiAction>) {
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
            if i.modifiers.ctrl && i.key_pressed(egui::Key::Z) {
                actions.push(UiAction::Undo);
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::Y) {
                actions.push(UiAction::Redo);
            }
            if i.key_pressed(egui::Key::F) {
                actions.push(UiAction::FitAll);
            }
            if i.key_pressed(egui::Key::Delete)
                && let Some(pid) = self.ui_state.selected_panel
            {
                actions.push(UiAction::DeletePanel(pid));
            }
            if i.modifiers.ctrl
                && i.key_pressed(egui::Key::D)
                && let Some(pid) = self.ui_state.selected_panel
            {
                actions.push(UiAction::DuplicatePanel(pid));
            }
        });
    }

    fn execute_actions(&mut self, ctx: &egui::Context, actions: Vec<UiAction>) {
        for action in actions {
            match action {
                UiAction::Undo => {
                    let _ = self.engine.undo();
                }
                UiAction::Redo => {
                    let _ = self.engine.redo();
                }
                UiAction::JumpToHistory(idx) => {
                    let _ = self.engine.jump_to_history(idx);
                }
                UiAction::AddParametricPanel { label, shape } => {
                    let idx = self.panel_counter;
                    self.panel_counter += 1;
                    let z = 100.0 + f64::from(idx % 6) * 40.0;
                    let name = format!("{label}_{idx:02}");
                    if let Ok(panel) = Panel::new_parametric(
                        name,
                        shape,
                        self.default_material,
                        Isometry3::translation(0.0, 0.0, z),
                    ) {
                        let _ = self
                            .engine
                            .dispatch(&AddPanelCommand { panel }, CommandPhase::Commit);
                        self.ui_state
                            .select_single(self.engine.scene().panels.keys().last());
                    }
                }
                UiAction::ResizePanel {
                    panel_id,
                    new_shape,
                    phase,
                } => {
                    let _ = self.engine.dispatch(
                        &ResizePanelCommand {
                            panel_id,
                            new_shape,
                        },
                        phase,
                    );
                }
                UiAction::MovePanel {
                    panel_id,
                    new_transform,
                    phase,
                } => {
                    let _ = self.engine.dispatch(
                        &MovePanelCommand {
                            panel_id,
                            new_transform,
                        },
                        phase,
                    );
                }
                UiAction::SetPanelMaterial {
                    panel_id,
                    material_id,
                } => {
                    let _ = self.engine.dispatch(
                        &SetPanelMaterialCommand {
                            panel_id,
                            material_id,
                        },
                        CommandPhase::Commit,
                    );
                }
                UiAction::SetPanelGrain { panel_id, grain } => {
                    let _ = self.engine.dispatch(
                        &SetPanelGrainCommand { panel_id, grain },
                        CommandPhase::Commit,
                    );
                }
                UiAction::DeletePanel(panel_id) => {
                    if self
                        .engine
                        .dispatch(&DeletePanelCommand { panel_id }, CommandPhase::Commit)
                        .is_ok()
                        && self.ui_state.selected_panel == Some(panel_id)
                    {
                        self.ui_state
                            .select_single(self.engine.scene().panels.keys().next());
                    }
                }
                UiAction::DuplicatePanel(panel_id) => {
                    let offset = self
                        .engine
                        .scene()
                        .panels
                        .get(panel_id)
                        .and_then(|p| p.obb(&self.engine.scene().catalog))
                        .map_or_else(
                            || Vec3::new(120.0, 0.0, 0.0),
                            |obb| Vec3::new(obb.world_aabb().extents().x + 40.0, 0.0, 0.0),
                        );
                    if self
                        .engine
                        .dispatch(
                            &ClonePanelCommand {
                                source_panel_id: panel_id,
                                delta: offset,
                                attach_to_same_cluster: false,
                            },
                            CommandPhase::Commit,
                        )
                        .is_ok()
                    {
                        let newest = self.engine.scene().panels.keys().last();
                        self.ui_state.select_single(newest);
                    }
                }
                UiAction::SetCameraPreset(preset) => {
                    self.camera.set_preset(preset);
                }
                UiAction::ToggleProjection(mode) => {
                    self.camera.projection = mode;
                }
                UiAction::FitAll => {
                    self.fit_scene_bounds();
                }
                UiAction::SelectTheme(idx) => {
                    self.themes.select(idx);
                    self.config.active_theme = self.themes.active().name.clone();
                    self.themes.active().apply_to_egui(ctx);
                }
                UiAction::ReloadThemes => {
                    self.themes =
                        ThemeRegistry::load(&self.config.themes_dir, &self.config.active_theme);
                    self.themes.active().apply_to_egui(ctx);
                    self.ui_state.toast = Some(ToastMessage {
                        title: "Темы обновлены".to_owned(),
                        body: format!("Загружено тем: {}", self.themes.all().len()),
                        is_error: false,
                    });
                }
                UiAction::ExportThemeTemplate => match self
                    .themes
                    .export_template(&self.config.themes_dir)
                {
                    Ok(path) => {
                        self.ui_state.toast = Some(ToastMessage {
                            title: "Шаблон темы сохранён".to_owned(),
                            body: format!("Файл: {}", path.display()),
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        self.ui_state.toast = Some(ToastMessage {
                            title: "Ошибка экспорта темы".to_owned(),
                            body: err.to_string(),
                            is_error: true,
                        });
                    }
                },
                UiAction::CycleGridStep => {
                    let s = self.config.grid_step_mm;
                    self.config.grid_step_mm = if (s - 0.5).abs() < 1e-3 {
                        1.0
                    } else if (s - 1.0).abs() < 1e-3 {
                        5.0
                    } else if (s - 5.0).abs() < 1e-3 {
                        10.0
                    } else if (s - 10.0).abs() < 1e-3 {
                        32.0
                    } else {
                        0.5
                    };
                }
                UiAction::ToggleRenderStrategy => {
                    self.use_cached_builder = !self.use_cached_builder;
                    self.scene_builder = if self.use_cached_builder {
                        Box::new(CachedLocalMeshBuilder::default())
                    } else {
                        Box::new(ImmediateRebuildBuilder)
                    };
                }
                UiAction::SaveConfig => match self.config.save(&AppConfig::default_path()) {
                    Ok(()) => {
                        self.ui_state.toast = Some(ToastMessage {
                            title: "Настройки сохранены".to_owned(),
                            body: "Конфигурация и выбранная тема записаны в antares_config.json."
                                .to_owned(),
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        self.ui_state.toast = Some(ToastMessage {
                            title: "Ошибка сохранения".to_owned(),
                            body: err.to_string(),
                            is_error: true,
                        });
                    }
                },
                UiAction::GroupSelectedPanels => {
                    let panels: Vec<PanelId> = self
                        .ui_state
                        .selected_panels
                        .iter()
                        .copied()
                        .filter(|pid| self.engine.scene().panels.contains_key(*pid))
                        .collect();
                    if panels.len() >= 2 {
                        // Check if selected panels already reference a single existing cluster
                        let mut existing_clusters = Vec::new();
                        for &pid in &panels {
                            if let Some(cid) = self.engine.scene().cluster_of_panel(pid)
                                && !existing_clusters.contains(&cid)
                            {
                                existing_clusters.push(cid);
                            }
                        }

                        if existing_clusters.len() == 1 {
                            let target_cid = existing_clusters[0];
                            let target_name = self
                                .engine
                                .scene()
                                .clusters
                                .get(target_cid)
                                .map_or_else(|| "Кластер".to_owned(), |c| c.label.clone());
                            let mut added = 0usize;
                            let mut last_err: Option<String> = None;
                            for pid in panels {
                                if self.engine.scene().cluster_of_panel(pid) != Some(target_cid) {
                                    match self.engine.dispatch(
                                        &AddToClusterCommand {
                                            cluster_id: target_cid,
                                            panel_id: pid,
                                        },
                                        CommandPhase::Commit,
                                    ) {
                                        Ok(()) => added += 1,
                                        Err(err) => last_err = Some(err.to_string()),
                                    }
                                }
                            }
                            if let Some(err) = last_err {
                                self.ui_state.toast = Some(ToastMessage {
                                    title: "Не удалось добавить в кластер".to_owned(),
                                    body: err,
                                    is_error: true,
                                });
                            } else if added > 0 {
                                self.ui_state.toast = Some(ToastMessage {
                                    title: "Добавлено в кластер".to_owned(),
                                    body: format!(
                                        "Панелей добавлено в существующий кластер «{target_name}»: {added}."
                                    ),
                                    is_error: false,
                                });
                            }
                        } else {
                            let label = format!("Кластер_{:02}", self.cluster_counter);
                            match self.engine.dispatch(
                                &CreateClusterCommand {
                                    label: label.clone(),
                                    panels,
                                    parent: None,
                                },
                                CommandPhase::Commit,
                            ) {
                                Ok(()) => {
                                    self.cluster_counter += 1;
                                    self.ui_state.toast = Some(ToastMessage {
                                        title: "Кластер создан".to_owned(),
                                        body: format!(
                                            "Выбранные панели объединены в кластер «{label}»."
                                        ),
                                        is_error: false,
                                    });
                                }
                                Err(err) => {
                                    self.ui_state.toast = Some(ToastMessage {
                                        title: "Нельзя создать кластер".to_owned(),
                                        body: err.to_string(),
                                        is_error: true,
                                    });
                                }
                            }
                        }
                    }
                }
                UiAction::AddPanelToCluster {
                    cluster_id,
                    panel_id,
                } => {
                    if let Err(err) = self.engine.dispatch(
                        &AddToClusterCommand {
                            cluster_id,
                            panel_id,
                        },
                        CommandPhase::Commit,
                    ) {
                        self.ui_state.toast = Some(ToastMessage {
                            title: "Нельзя добавить в кластер".to_owned(),
                            body: err.to_string(),
                            is_error: true,
                        });
                    }
                }
                UiAction::GroupFreePanels => {
                    let free: Vec<PanelId> = self
                        .engine
                        .scene()
                        .panels
                        .keys()
                        .filter(|pid| self.engine.scene().cluster_of_panel(*pid).is_none())
                        .collect();
                    if !free.is_empty() {
                        let label = format!("Кластер_{:02}", self.cluster_counter);
                        self.cluster_counter += 1;
                        let _ = self.engine.dispatch(
                            &CreateClusterCommand {
                                label,
                                panels: free,
                                parent: None,
                            },
                            CommandPhase::Commit,
                        );
                    }
                }
                UiAction::UngroupCluster(cluster_id) => {
                    let _ = self.engine.dispatch(
                        &UngroupClusterCommand { cluster_id },
                        CommandPhase::Commit,
                    );
                }
                UiAction::DetachPanelFromCluster(panel_id) => {
                    let _ = self.engine.dispatch(
                        &DetachFromClusterCommand {
                            panel_id,
                            delta: Vec3::zeros(),
                        },
                        CommandPhase::Commit,
                    );
                }
                UiAction::EnterClusterEditor(cluster_id) => {
                    if let Some(c) = self.engine.scene().clusters.get(cluster_id) {
                        let title = c.label.clone();
                        let first_panel = c.panels.first().copied();
                        self.engine
                            .push_session(SessionKind::ClusterEdit { cluster_id }, title);
                        self.ui_state.selected_panel = first_panel;
                    }
                }
                UiAction::CommitClusterEditor => {
                    let _ = self.engine.commit_session("Редактирование кластера");
                }
                UiAction::CancelClusterEditor => {
                    let _ = self.engine.cancel_session();
                }
                UiAction::SetDimensionLock {
                    cluster_id,
                    panel_id,
                    lock,
                } => {
                    let _ = self.engine.dispatch(
                        &SetDimensionLockCommand {
                            cluster_id,
                            panel_id,
                            lock,
                        },
                        CommandPhase::Commit,
                    );
                }
                UiAction::ToggleSnap => {
                    self.ui_state.snap_enabled = !self.ui_state.snap_enabled;
                }
                UiAction::ToggleCollisionStop => {
                    self.ui_state.collision_stop = !self.ui_state.collision_stop;
                }
                UiAction::Notify(title, body) => {
                    self.ui_state.toast = Some(ToastMessage {
                        title,
                        body,
                        is_error: false,
                    });
                }
            }
        }
    }

    fn fit_scene_bounds(&mut self) {
        let catalog = &self.engine.scene().catalog;
        let mut min = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut max = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut any = false;

        for (_, panel) in &self.engine.scene().panels {
            if let Some(obb) = panel.obb(catalog) {
                let c = obb.transform.translation.vector;
                let r = obb.half_extents.norm();
                min.x = min.x.min(c.x - r);
                min.y = min.y.min(c.y - r);
                min.z = min.z.min(c.z - r);
                max.x = max.x.max(c.x + r);
                max.y = max.y.max(c.y + r);
                max.z = max.z.max(c.z + r);
                any = true;
            }
        }

        if any {
            self.camera.fit_bounds(min, max);
        } else {
            self.camera = Camera3D::default();
        }
    }

    fn draw_3d_viewport(&mut self, ctx: &egui::Context) {
        let theme = self.themes.active().clone();
        let bg = theme.bg_canvas.to_color32();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(bg))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());

                let isolated = self.isolated_cluster_panels();
                let isolated_slice = isolated.as_deref();
                let drag_mode = self.current_drag_mode(ctx);
                let space_bypass = ui.input(|i| i.key_down(egui::Key::Space));
                let snap_cfg = SnapConfig {
                    face_snap_enabled: self.ui_state.snap_enabled,
                    grid_step_mm: self.config.grid_step_mm,
                    face_snap_tolerance_mm: 6.0,
                    collision_stop: self.ui_state.collision_stop && !space_bypass,
                };
                let cam_eye = self.camera.eye();

                // Cancel active 3D drag on Escape
                if self.manipulator.is_dragging()
                    && ui.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    self.manipulator.cancel();
                    self.engine.cancel_preview();
                    self.snap_guides.clear();
                }

                // Helper to compute exact f64 ray from pointer pos
                let ray_from_pos = |pos: egui::Pos2| {
                    let u = f64::from((pos.x - rect.min.x) / rect.width().max(1.0));
                    let v = f64::from((pos.y - rect.min.y) / rect.height().max(1.0));
                    let aspect = f64::from(rect.width() / rect.height().max(1.0));
                    (u, v, aspect, self.camera.pick_ray(u, v, aspect))
                };

                // Hover update for 3D gizmo arrows
                if response.hovered()
                    && !self.manipulator.is_dragging()
                    && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
                {
                    let (_, _, _, ray) = ray_from_pos(pos);
                    self.manipulator.on_hover(
                        self.engine.scene(),
                        self.ui_state.selected_panel,
                        &ray,
                        cam_eye,
                    );
                }

                // Primary press: Ctrl+Click multi-selects panels; otherwise try 3D gizmo / drag or pick
                if response.is_pointer_button_down_on()
                    && ui.input(|i| i.pointer.primary_pressed())
                    && self.ui_state.camera_mode == CameraToolMode::Orbit
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    let (u, v, aspect, ray) = ray_from_pos(pos);
                    let ctrl_held = ui.input(|i| i.modifiers.ctrl);
                    let picked = pick_panel(
                        &self.camera,
                        u,
                        v,
                        aspect,
                        self.engine.scene_reader(),
                        isolated_slice,
                    );

                    // Ctrl+Click on gizmo spawns a clean free copy neatly beside the panel instead of laggy preview-cloning
                    let started_gizmo = if ctrl_held {
                        false
                    } else {
                        self.manipulator.on_pointer_down(
                            self.engine.scene(),
                            self.ui_state.selected_panel,
                            &ray,
                            cam_eye,
                            drag_mode,
                        )
                    };
                    if !started_gizmo {
                        if ctrl_held {
                            if let Some(pid) = picked {
                                self.ui_state.toggle_select(pid);
                            }
                        } else {
                            self.ui_state.select_single(picked);
                        }
                    }
                }

                // Active 3D drag update (Preview) or release (Commit)
                if self.manipulator.is_dragging() {
                    let primary_down = ui.input(|i| i.pointer.primary_down());
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        let (_, _, _, ray) = ray_from_pos(pos);
                        if primary_down {
                            let out = self.manipulator.on_pointer_drag(
                                self.engine.scene(),
                                &ray,
                                &snap_cfg,
                            );
                            self.snap_guides = out.snap_guides;
                            if let Some((cmd, phase)) = out.command {
                                let _ = self.engine.dispatch(cmd.as_ref(), phase);
                            }
                            ctx.request_repaint();
                        } else {
                            let count_before = self.engine.scene().panels.len();
                            let out = self.manipulator.on_pointer_up(
                                self.engine.scene(),
                                &ray,
                                &snap_cfg,
                            );
                            self.snap_guides.clear();
                            if let Some((cmd, phase)) = out.command {
                                let _ = self.engine.dispatch(cmd.as_ref(), phase);
                                // If Ctrl+LMB created a clone, auto-select the new clone so it can be moved immediately
                                if self.engine.scene().panels.len() > count_before {
                                    let newest = self.engine.scene().panels.keys().last();
                                    self.ui_state.select_single(newest);
                                }
                            }
                        }
                    } else if !primary_down {
                        self.manipulator.cancel();
                        self.engine.cancel_preview();
                        self.snap_guides.clear();
                    }
                } else {
                    // Camera navigation: RMB orbit, MMB pan, scroll zoom
                    if response.dragged_by(egui::PointerButton::Secondary) {
                        let delta = response.drag_delta();
                        self.camera
                            .orbit(-f64::from(delta.x) * 0.008, f64::from(delta.y) * 0.008);
                    } else if response.dragged_by(egui::PointerButton::Middle)
                        || (response.dragged_by(egui::PointerButton::Primary)
                            && self.ui_state.camera_mode == CameraToolMode::Pan)
                    {
                        let delta = response.drag_delta();
                        self.camera.pan(
                            f64::from(delta.x),
                            f64::from(delta.y),
                            f64::from(rect.height()),
                        );
                    } else if response.dragged_by(egui::PointerButton::Primary)
                        && self.ui_state.camera_mode == CameraToolMode::Zoom
                    {
                        let delta = response.drag_delta();
                        self.camera.zoom(1.0 + f64::from(delta.y) * 0.01);
                    }
                }

                if response.hovered() {
                    let scroll = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll.abs() > 0.01 {
                        self.camera.zoom(if scroll > 0.0 { 0.88 } else { 1.14 });
                    }
                }

                // Build RenderScene with 3D gizmo, snapping guides, clash markers, and Ghost isolation
                let derived = self.engine.derived();
                let mut clashing_panels = Vec::new();
                let mut clash_points = Vec::new();
                for c in &derived.clashes {
                    if !clashing_panels.contains(&c.panel_a) {
                        clashing_panels.push(c.panel_a);
                    }
                    if !clashing_panels.contains(&c.panel_b) {
                        clashing_panels.push(c.panel_b);
                    }
                    clash_points.push(c.clash_point);
                }
                let gizmo_segments = self.manipulator.gizmo_segments(
                    self.engine.scene(),
                    self.ui_state.selected_panel,
                    cam_eye,
                );
                let build_ctx = RenderBuildContext {
                    selected_panels: &self.ui_state.selected_panels,
                    clashing_panels: &clashing_panels,
                    clash_points: &clash_points,
                    isolated_panels: isolated_slice,
                    show_ghost: self.ui_state.ghost_context,
                    gizmo_segments: &gizmo_segments,
                    snap_guides: &self.snap_guides,
                };
                let render_scene = Arc::new(
                    self.scene_builder
                        .build(self.engine.scene_reader(), &build_ctx),
                );
                let ppp = ctx.pixels_per_point();
                let viewport_px = [
                    (rect.width() * ppp).max(1.0) as u32,
                    (rect.height() * ppp).max(1.0) as u32,
                ];

                let callback = egui_wgpu::Callback::new_paint_callback(
                    rect,
                    ViewportPaintCallback {
                        scene: render_scene,
                        camera: self.camera,
                        viewport_px,
                    },
                );
                ui.painter().add(callback);
            });
    }
}

impl eframe::App for AntaresApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut actions = Vec::new();
        self.handle_shortcuts(ctx, &mut actions);

        let theme = self.themes.active().clone();

        let active_drag_mode = self.current_drag_mode(ctx);
        // Fixed top/bottom chrome
        top_bar::draw_top_bar(ctx, &theme, &self.engine, &mut self.ui_state, &mut actions);
        ribbon::draw_ribbon(ctx, &theme, &mut self.ui_state, &mut actions);
        overlays::draw_status_footer(
            ctx,
            &theme,
            &self.config,
            &self.engine,
            &self.ui_state,
            active_drag_mode,
            &mut actions,
        );

        // 100% 3D wgpu viewport behind floating panels
        self.draw_3d_viewport(ctx);

        // Deterministic dt-driven slide animation (60/120 FPS smooth, zero jitter)
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let speed = 1.0 / 0.20;
        let step_anim = |val: &mut f32, target_open: bool| -> bool {
            let target = if target_open { 1.0 } else { 0.0 };
            let diff = target - *val;
            if diff.abs() <= 0.001 {
                *val = target;
                false
            } else {
                *val = (*val + diff.signum() * dt * speed).clamp(0.0, 1.0);
                true
            }
        };
        let animating = step_anim(&mut self.left_anim, self.config.left_panel_open)
            | step_anim(&mut self.right_anim, self.config.right_panel_open);
        if animating {
            ctx.request_repaint();
        }
        let left_ease = side_panels::ease_out_cubic(self.left_anim);
        let right_ease = side_panels::ease_out_cubic(self.right_anim);

        // Floating CAD overlays & side panels
        side_panels::draw_left_panel(
            ctx,
            &theme,
            &mut self.config,
            left_ease,
            &self.engine,
            &mut self.ui_state,
            &mut actions,
        );
        side_panels::draw_right_panel(
            ctx,
            &theme,
            &mut self.config,
            right_ease,
            &self.engine,
            &mut self.ui_state,
            &mut actions,
        );
        overlays::draw_cluster_editor_banner(
            ctx,
            &theme,
            &self.engine,
            &mut self.ui_state,
            &mut actions,
        );
        overlays::draw_planes_widget(ctx, &theme, right_ease, &self.camera, &mut actions);
        overlays::draw_camera_toolbar(ctx, &theme, &self.camera, &mut self.ui_state, &mut actions);
        overlays::draw_history_timeline(ctx, &theme, &self.engine, &mut actions);
        overlays::draw_toast_overlay(ctx, &theme, right_ease, &mut self.ui_state);
        overlays::draw_modals(
            ctx,
            &theme,
            &self.themes,
            &self.config,
            &self.engine,
            right_ease,
            self.scene_builder.name(),
            &mut self.ui_state,
            &mut actions,
        );

        self.execute_actions(ctx, actions);
    }
}

/// Seeds a clean 3-panel starter cabinet (`Дно`, `Боковина Л`, `Боковина П`) + 4 sheet materials.
fn build_starter_scene() -> (Scene, MaterialId) {
    let mut scene = Scene::new("Новый_проект_01");

    let oak_18 = scene.catalog.sheets.insert(SheetMaterial {
        meta: EntityMeta::new_local(),
        name: "ЛДСП Дуб Галифакс 18мм".to_owned(),
        sku: "EGGER-H1180-18".to_owned(),
        thickness_mm: 18.0,
        sheet_length_mm: 2800.0,
        sheet_width_mm: 2070.0,
        density_kg_m3: 680.0,
        grain: GrainDirection::AlongLength,
        albedo_texture_blob: None,
        price_per_sheet: 48.0,
    });
    let _oak_16 = scene.catalog.sheets.insert(SheetMaterial {
        meta: EntityMeta::new_local(),
        name: "ЛДСП Дуб Галифакс 16мм".to_owned(),
        sku: "EGGER-H1180-16".to_owned(),
        thickness_mm: 16.0,
        sheet_length_mm: 2800.0,
        sheet_width_mm: 2070.0,
        density_kg_m3: 680.0,
        grain: GrainDirection::AlongLength,
        albedo_texture_blob: None,
        price_per_sheet: 43.0,
    });
    let _white_18 = scene.catalog.sheets.insert(SheetMaterial {
        meta: EntityMeta::new_local(),
        name: "МДФ Белый мат 18мм".to_owned(),
        sku: "MDF-W980-18".to_owned(),
        thickness_mm: 18.0,
        sheet_length_mm: 2800.0,
        sheet_width_mm: 2070.0,
        density_kg_m3: 780.0,
        grain: GrainDirection::None,
        albedo_texture_blob: None,
        price_per_sheet: 62.0,
    });
    let _graphite_18 = scene.catalog.sheets.insert(SheetMaterial {
        meta: EntityMeta::new_local(),
        name: "ЛДСП Графит 18мм".to_owned(),
        sku: "EGGER-U961-18".to_owned(),
        thickness_mm: 18.0,
        sheet_length_mm: 2800.0,
        sheet_width_mm: 2070.0,
        density_kg_m3: 680.0,
        grain: GrainDirection::None,
        albedo_texture_blob: None,
        price_per_sheet: 52.0,
    });

    let mut cabinet_panels = Vec::new();

    // Bottom horizontal panel (600 x 560 x 18, centered at Z = 109 mm)
    if let Ok(bottom) = Panel::new_rectangle(
        "Дно_01",
        600.0,
        560.0,
        oak_18,
        Isometry3::translation(0.0, 0.0, 109.0),
    ) {
        cabinet_panels.push(scene.insert_panel(bottom));
    }

    // Top horizontal panel (600 x 560 x 18, centered at Z = 811 mm)
    if let Ok(top) = Panel::new_rectangle(
        "Крышка_01",
        600.0,
        560.0,
        oak_18,
        Isometry3::translation(0.0, 0.0, 811.0),
    ) {
        cabinet_panels.push(scene.insert_panel(top));
    }

    // Left vertical side panel (720 x 560 x 18, rotated 90° around Y, flush at x = -300)
    let rot_y_90 = Quat::from_axis_angle(&Vec3::y_axis(), std::f64::consts::FRAC_PI_2);
    if let Ok(left) = Panel::new_rectangle(
        "Боковина_Л",
        720.0,
        560.0,
        oak_18,
        Isometry3::from_parts(Vec3::new(-309.0, 0.0, 460.0).into(), rot_y_90),
    ) {
        cabinet_panels.push(scene.insert_panel(left));
    }

    // Right vertical side panel (flush at x = +300)
    if let Ok(right) = Panel::new_rectangle(
        "Боковина_П",
        720.0,
        560.0,
        oak_18,
        Isometry3::from_parts(Vec3::new(309.0, 0.0, 460.0).into(), rot_y_90),
    ) {
        cabinet_panels.push(scene.insert_panel(right));
    }

    // Group the 4 carcass panels into a live starter cluster ("Тумба_600")
    scene.insert_cluster(Cluster::new("Тумба_600", cabinet_panels));

    (scene, oak_18)
}
