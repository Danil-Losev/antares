//! Top-level [`Engine`] facade coordinating [`SessionStack`], [`CadCommand`] execution, and history navigation.

use antares_domain::{DerivedSceneState, Scene, SceneReader};

use crate::command::{CadCommand, CommandPhase};
use crate::error::EngineError;
use crate::history::HistoryEntry;
use crate::session::{SessionKind, SessionStack};

/// Top-level CAD engine facade managing scenes, nested edit sessions, commands, derived contacts/clashes, and Undo/Redo.
#[derive(Debug)]
pub struct Engine {
    sessions: SessionStack,
    derived: DerivedSceneState,
}

impl Engine {
    /// Creates a new engine initialized with `scene` as the root `MainAssembly` session.
    #[must_use]
    pub fn new(scene: Scene) -> Self {
        let derived = DerivedSceneState::compute(&scene);
        Self {
            sessions: SessionStack::new(scene),
            derived,
        }
    }

    /// Recomputes cached contacts, static clashes, and interval edge coverage for the active scene.
    fn refresh_derived(&mut self) {
        self.derived = DerivedSceneState::compute(self.sessions.active().history.current());
    }

    /// Returns the derived contacts, static clashes, and edge-banding coverage for the active scene.
    #[must_use]
    pub fn derived(&self) -> &DerivedSceneState {
        &self.derived
    }

    /// Returns the active session's current [`Scene`].
    #[must_use]
    pub fn scene(&self) -> &Scene {
        self.sessions.active().history.current()
    }

    /// Returns the active session's current scene as a read-only [`SceneReader`].
    #[must_use]
    pub fn scene_reader(&self) -> &dyn SceneReader {
        self.scene()
    }

    /// Returns the parent session's scene (if inside a nested editor) for Ghost Context rendering.
    #[must_use]
    pub fn parent_scene(&self) -> Option<&Scene> {
        self.sessions.parent_scene()
    }

    /// Returns the active [`SessionKind`].
    #[must_use]
    pub fn active_session_kind(&self) -> &SessionKind {
        &self.sessions.active().kind
    }

    /// Returns breadcrumb titles from root down to the active session.
    #[must_use]
    pub fn breadcrumbs(&self) -> Vec<&str> {
        self.sessions.breadcrumbs()
    }

    /// Returns all timeline entries of the active session (for rendering the bottom history bar).
    #[must_use]
    pub fn history_entries(&self) -> &[HistoryEntry<Scene>] {
        self.sessions.active().history.entries()
    }

    /// Returns the active timeline cursor index.
    #[must_use]
    pub fn history_cursor(&self) -> usize {
        self.sessions.active().history.cursor()
    }

    /// Executes a [`CadCommand`] against a cloned copy of the active session's committed baseline.
    ///
    /// - [`CommandPhase::Preview`]: updates live preview without adding a history step.
    /// - [`CommandPhase::Commit`]: commits a single history step to the active session.
    pub fn dispatch(
        &mut self,
        command: &dyn CadCommand,
        phase: CommandPhase,
    ) -> Result<(), EngineError> {
        let hist = &mut self.sessions.active_mut().history;
        // Always execute against the committed cursor baseline during preview so dragging
        // doesn't compound deltas, and against current baseline on commit.
        let mut next_scene = hist.entries()[hist.cursor()].state.clone();
        command.execute(&mut next_scene)?;

        match phase {
            CommandPhase::Preview => hist.set_preview(next_scene),
            CommandPhase::Commit => hist.commit(command.label(), next_scene),
        }
        self.refresh_derived();
        Ok(())
    }

    /// Cancels an active drag preview in the active session.
    pub fn cancel_preview(&mut self) {
        self.sessions.active_mut().history.cancel_preview();
        self.refresh_derived();
    }

    /// Undoes one step in the active session (`Ctrl+Z`).
    pub fn undo(&mut self) -> Result<(), EngineError> {
        self.sessions.active_mut().history.undo()?;
        self.refresh_derived();
        Ok(())
    }

    /// Redoes one step in the active session (`Ctrl+Y`).
    pub fn redo(&mut self) -> Result<(), EngineError> {
        self.sessions.active_mut().history.redo()?;
        self.refresh_derived();
        Ok(())
    }

    /// Jumps directly to step `index` on the active session's bottom timeline bar.
    pub fn jump_to_history(&mut self, index: usize) -> Result<(), EngineError> {
        self.sessions.active_mut().history.jump_to(index)?;
        self.refresh_derived();
        Ok(())
    }

    /// Opens a nested editing session (Cluster Editor, Drawer Wizard, 2D Sketch, Door Wizard).
    pub fn push_session(&mut self, kind: SessionKind, title: impl Into<String>) {
        self.sessions.push(kind, title);
        self.refresh_derived();
    }

    /// Commits the active nested session as a single atomic step in the parent session.
    pub fn commit_session(&mut self, commit_label: impl Into<String>) -> Result<(), EngineError> {
        self.sessions.commit_top(commit_label)?;
        self.refresh_derived();
        Ok(())
    }

    /// Cancels the active nested session without modifying the parent session.
    pub fn cancel_session(&mut self) -> Result<(), EngineError> {
        self.sessions.cancel_top()?;
        self.refresh_derived();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{
        AddPanelCommand, DeletePanelCommand, MovePanelCommand, ResizePanelCommand,
    };
    use antares_domain::{
        ClusterId, EntityMeta, GrainDirection, Panel, ParametricShape, SheetMaterial,
    };
    use antares_geom::Isometry3;

    fn sample_scene() -> (Scene, antares_domain::MaterialId) {
        let mut scene = Scene::new("Сборка");
        let mat = scene.catalog.sheets.insert(SheetMaterial {
            meta: EntityMeta::new_local(),
            name: "ЛДСП Дуб 18мм".to_owned(),
            sku: "LDSP-18".to_owned(),
            thickness_mm: 18.0,
            sheet_length_mm: 2800.0,
            sheet_width_mm: 2070.0,
            density_kg_m3: 680.0,
            grain: GrainDirection::AlongLength,
            albedo_texture_blob: None,
            price_per_sheet: 45.0,
        });
        (scene, mat)
    }

    #[test]
    fn commands_undo_redo_jump_and_nested_session_commit_and_cancel() {
        let (scene, mat) = sample_scene();
        let mut engine = Engine::new(scene);

        // 1. Add panel in Main3D
        let p1 = Panel::new_rectangle("Боковина", 720.0, 560.0, mat, Isometry3::identity());
        assert!(p1.is_ok());
        if let Ok(p1) = p1 {
            assert!(
                engine
                    .dispatch(&AddPanelCommand { panel: p1 }, CommandPhase::Commit)
                    .is_ok()
            );
        }
        assert_eq!(engine.scene().panels.len(), 1);
        assert_eq!(engine.history_entries().len(), 2);

        let panel_id = engine.scene().panels.keys().next();
        assert!(panel_id.is_some());
        if let Some(panel_id) = panel_id {
            // 2. Enter nested ClusterEdit session -> do 2 steps -> commit -> squashes into 1 step in Main3D!
            engine.push_session(
                SessionKind::ClusterEdit {
                    cluster_id: ClusterId::default(),
                },
                "Тумба_600",
            );
            assert_eq!(engine.breadcrumbs(), vec!["Сборка", "Тумба_600"]);

            assert!(
                engine
                    .dispatch(
                        &MovePanelCommand {
                            panel_id,
                            new_transform: Isometry3::translation(100.0, 0.0, 360.0),
                        },
                        CommandPhase::Commit,
                    )
                    .is_ok()
            );
            assert!(
                engine
                    .dispatch(
                        &ResizePanelCommand {
                            panel_id,
                            new_shape: ParametricShape::Rectangle {
                                length_mm: 800.0,
                                width_mm: 560.0,
                                corner_radii_mm: [0.0; 4],
                            },
                        },
                        CommandPhase::Commit,
                    )
                    .is_ok()
            );
            assert_eq!(engine.history_entries().len(), 3); // Init + Move + Resize inside ClusterEdit

            assert!(engine.commit_session("Редактирование Тумба_600").is_ok());
            assert_eq!(engine.breadcrumbs(), vec!["Сборка"]);
            assert_eq!(engine.history_entries().len(), 3); // Init + Add + 1 squashed ClusterEdit!

            // 3. Enter nested Sketch2D session -> delete panel -> cancel -> Main3D untouched!
            engine.push_session(SessionKind::Sketch2D { panel_id }, "Контур 2D");
            assert!(
                engine
                    .dispatch(&DeletePanelCommand { panel_id }, CommandPhase::Commit)
                    .is_ok()
            );
            assert_eq!(engine.scene().panels.len(), 0);
            assert!(engine.cancel_session().is_ok());
            assert_eq!(engine.scene().panels.len(), 1);

            // 4. Jump back to step 0 (empty scene) and back to step 2
            assert!(engine.jump_to_history(0).is_ok());
            assert_eq!(engine.scene().panels.len(), 0);
            assert!(engine.jump_to_history(2).is_ok());
            assert_eq!(engine.scene().panels.len(), 1);
        }
    }
}
