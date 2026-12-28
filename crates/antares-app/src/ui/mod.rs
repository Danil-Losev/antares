//! Modular floating CAD UI components faithfully implementing `ui_examples/test.html`
//! with smooth slide animations, crisp vector outline icons, and clean Preview→Commit history.

pub mod icons;
pub mod overlays;
pub mod ribbon;
pub mod side_panels;
pub mod top_bar;

use antares_domain::{ClusterId, DimensionLock, MaterialId, PanelGrain, PanelId, ParametricShape};
use antares_engine::CommandPhase;
use antares_geom::Isometry3;
use antares_render::{ProjectionMode, ViewPreset};

/// Active Ribbon tab matching `ui_examples/test.html`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    /// Проект.
    Project,
    /// Панели.
    Panels,
    /// Сборка.
    Assembly,
    /// Фурнитура и материалы.
    Hardware,
    /// Проверка и производство.
    Production,
    /// Экспорт.
    Export,
}

impl RibbonTab {
    /// Russian display label matching `test.html`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Project => "Проект",
            Self::Panels => "Панели",
            Self::Assembly => "Сборка",
            Self::Hardware => "Фурнитура и материалы",
            Self::Production => "Проверка и производство",
            Self::Export => "Экспорт",
        }
    }

    /// All 6 tabs in display order.
    pub const ALL: [Self; 6] = [
        Self::Project,
        Self::Panels,
        Self::Assembly,
        Self::Hardware,
        Self::Production,
        Self::Export,
    ];
}

/// Bottom sub-tab inside the left "Дерево проекта" floating panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftSubTab {
    /// Дерево.
    Tree,
    /// Фурнитура.
    Hardware,
    /// Материалы.
    Materials,
}

/// Active camera interaction mode in the bottom camera toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraToolMode {
    /// Орбита.
    Orbit,
    /// Сдвиг.
    Pan,
    /// Зум.
    Zoom,
}

/// Independent system notification toast (never hidden when side panels collapse).
#[derive(Debug, Clone)]
pub struct ToastMessage {
    /// Notification heading.
    pub title: String,
    /// Notification details.
    pub body: String,
    /// Whether this is an error/warning toast.
    pub is_error: bool,
}

/// Transient UI state (decoupled from `Engine` and `Scene`).
#[derive(Debug)]
pub struct UiState {
    /// Active top ribbon tab.
    pub active_tab: RibbonTab,
    /// Active sub-tab in left panel (`Дерево | Фурнитура | Материалы`).
    pub left_sub_tab: LeftSubTab,
    /// Active tool label highlighted in the ribbon.
    pub active_tool: &'static str,
    /// Currently selected primary panel in 3D/tree.
    pub selected_panel: Option<PanelId>,
    /// Multi-selection set (`Ctrl+Click` in 3D or Scene Tree) used for grouping into clusters.
    pub selected_panels: Vec<PanelId>,
    /// Active camera toolbar button.
    pub camera_mode: CameraToolMode,
    /// Kinematic preview slider (`0..=100`).
    pub kinematic_preview: f32,
    /// Whether the validator diagnostics drawer is open.
    pub validator_drawer_open: bool,
    /// Whether the Settings & Themes modal window is open.
    pub settings_open: bool,
    /// Independent system notification toast.
    pub toast: Option<ToastMessage>,
    /// Cached UI Euler angles `(rx, ry, rz)` in degrees for the currently inspected panel.
    /// Keeps `RX / RY / RZ` smooth across `±90°` without gimbal-lock flips while storing exact quaternions in the scene.
    pub inspector_euler: Option<(PanelId, [f64; 3])>,
    /// Whether non-cluster panels are shown as translucent ghost outlines in isolated Cluster Editor.
    pub ghost_context: bool,
    /// Whether 3D magnetic snapping (faces + grid) is enabled.
    pub snap_enabled: bool,
    /// Whether physical Collision Stop is enabled (prevents dragging panels through each other; hold `Space` to bypass).
    pub collision_stop: bool,
}

impl UiState {
    /// Selects a single panel (clearing multi-selection).
    pub fn select_single(&mut self, panel: Option<PanelId>) {
        self.selected_panel = panel;
        self.selected_panels.clear();
        if let Some(pid) = panel {
            self.selected_panels.push(pid);
        }
    }

    /// Toggles `panel` inside multi-selection (`Ctrl+Click`).
    pub fn toggle_select(&mut self, panel: PanelId) {
        if let Some(pos) = self.selected_panels.iter().position(|id| *id == panel) {
            self.selected_panels.remove(pos);
            if self.selected_panel == Some(panel) {
                self.selected_panel = self.selected_panels.last().copied();
            }
        } else {
            self.selected_panels.push(panel);
            self.selected_panel = Some(panel);
        }
    }

    /// Returns `true` if `panel` is selected (primary or part of multi-selection).
    #[must_use]
    pub fn is_selected(&self, panel: PanelId) -> bool {
        self.selected_panel == Some(panel) || self.selected_panels.contains(&panel)
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_tab: RibbonTab::Panels,
            left_sub_tab: LeftSubTab::Tree,
            active_tool: "Выбор / Сдвиг",
            selected_panel: None,
            selected_panels: Vec::new(),
            camera_mode: CameraToolMode::Orbit,
            kinematic_preview: 0.0,
            validator_drawer_open: false,
            settings_open: false,
            toast: Some(ToastMessage {
                title: "Уведомление системы".to_owned(),
                body: "ЛКМ — кластер целиком, Shift — растяжение, Alt — отрыв, Ctrl+клик — мультивыбор, Space — проход сквозь упор."
                    .to_owned(),
                is_error: false,
            }),
            inspector_euler: None,
            ghost_context: true,
            snap_enabled: true,
            collision_stop: true,
        }
    }
}

/// Actions emitted by UI widgets and executed centrally by `AntaresApp`.
#[derive(Debug, Clone)]
pub enum UiAction {
    /// Undo one step (`Ctrl+Z`).
    Undo,
    /// Redo one step (`Ctrl+Y`).
    Redo,
    /// Jump to an arbitrary step on the bottom history timeline.
    JumpToHistory(usize),
    /// Add a new parametric panel to the scene.
    AddParametricPanel {
        /// Display label.
        label: String,
        /// Initial parametric shape.
        shape: ParametricShape,
    },
    /// Resize an existing parametric panel (`Preview` while dragging, `Commit` on release!).
    ResizePanel {
        /// Target panel.
        panel_id: PanelId,
        /// Updated parametric shape.
        new_shape: ParametricShape,
        /// Preview vs Commit phase.
        phase: CommandPhase,
    },
    /// Move or rotate an existing panel (`Preview` while dragging, `Commit` on release!).
    MovePanel {
        /// Target panel.
        panel_id: PanelId,
        /// New world transform.
        new_transform: Isometry3,
        /// Preview vs Commit phase.
        phase: CommandPhase,
    },
    /// Change the sheet material of a panel (automatically updates board thickness).
    SetPanelMaterial {
        /// Target panel.
        panel_id: PanelId,
        /// New sheet material handle.
        material_id: MaterialId,
    },
    /// Change the grain/texture orientation of a panel (swaps max length/width sheet limits).
    SetPanelGrain {
        /// Target panel.
        panel_id: PanelId,
        /// New grain orientation.
        grain: PanelGrain,
    },
    /// Delete a panel from the scene.
    DeletePanel(PanelId),
    /// Spawn a free copy of a panel neatly beside it (`Ctrl+D` / Ribbon / context menu).
    DuplicatePanel(PanelId),
    /// Switch camera to a standard CAD view preset.
    SetCameraPreset(ViewPreset),
    /// Toggle camera Perspective vs. Orthographic projection.
    ToggleProjection(ProjectionMode),
    /// Frame all panels in the viewport (`F`).
    FitAll,
    /// Switch active color theme by index.
    SelectTheme(usize),
    /// Reload custom `.json` themes from `themes/`.
    ReloadThemes,
    /// Export active theme template to `themes/custom_theme.json`.
    ExportThemeTemplate,
    /// Cycle snapping grid step (`32 -> 10 -> 5 -> 1 mm`).
    CycleGridStep,
    /// Toggle between Cached Local Mesh + Matrix and Immediate Rebuild render strategies.
    ToggleRenderStrategy,
    /// Save application config to disk.
    SaveConfig,
    /// Group all currently selected panels (`selected_panels`) into a new cluster.
    GroupSelectedPanels,
    /// Group all currently unclustered panels into a new cluster.
    GroupFreePanels,
    /// Toggle physical collision stop on/off.
    ToggleCollisionStop,
    /// Dissolve a cluster without deleting its panels.
    UngroupCluster(ClusterId),
    /// Attach a free panel to an existing cluster.
    AddPanelToCluster {
        /// Target cluster handle.
        cluster_id: ClusterId,
        /// Panel to attach.
        panel_id: PanelId,
    },
    /// Detach a panel from its parent cluster.
    DetachPanelFromCluster(PanelId),
    /// Enter the isolated Cluster Editor (`SessionKind::ClusterEdit`).
    EnterClusterEditor(ClusterId),
    /// Commit edits made in the isolated Cluster Editor back to parent session.
    CommitClusterEditor,
    /// Cancel edits made in the isolated Cluster Editor.
    CancelClusterEditor,
    /// Set or clear a [`DimensionLock`] on a panel inside a cluster.
    SetDimensionLock {
        /// Parent cluster handle.
        cluster_id: ClusterId,
        /// Member panel handle.
        panel_id: PanelId,
        /// New lock constraint.
        lock: Option<DimensionLock>,
    },
    /// Toggle 3D magnetic snapping on/off.
    ToggleSnap,
    /// Show an informational toast.
    Notify(String, String),
}
