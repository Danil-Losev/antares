//! Nested transactional editing sessions (`SessionStack`: Main 3D → Cluster / Wizard → 2D Sketch).
//!
//! Each session on the stack owns its own local [`HistoryManager<Scene>`] for the bottom timeline bar.
//! Committing a child session squashes all its local steps into **one** atomic history entry in the parent session;
//! cancelling discards the child session without touching the parent.

use antares_domain::{ClusterId, PanelId, Scene};

use crate::error::EngineError;
use crate::history::HistoryManager;

/// Kind of active editing session determining viewport mode and available tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionKind {
    /// Root 3D assembly workspace (`ui_examples/test.html`).
    MainAssembly,
    /// Isolated 3D cluster editor (`ui_examples/test3.html`).
    ClusterEdit {
        /// Target cluster handle.
        cluster_id: ClusterId,
    },
    /// Pull-out shelf / drawer wizard built on top of the isolated cluster editor (`ui_examples/drawer_wizard.html`).
    DrawerWizard {
        /// Target drawer/shelf cluster handle.
        cluster_id: ClusterId,
    },
    /// 2D contour sketch editor (`ui_examples/test2.html`).
    Sketch2D {
        /// Target panel handle.
        panel_id: PanelId,
    },
    /// 2D door wizard with ghost carcass & holder load calculation (`ui_examples/test4.html`).
    DoorWizard {
        /// Target door panel handle.
        panel_id: PanelId,
    },
}

/// A single level in the [`SessionStack`] with its own isolated [`HistoryManager<Scene>`].
#[derive(Debug, Clone)]
pub struct EditSession {
    /// Session mode.
    pub kind: SessionKind,
    /// Display title shown in the top breadcrumb bar.
    pub title: String,
    /// Local Undo/Redo timeline for this session.
    pub history: HistoryManager<Scene>,
}

/// Stack of nested editing sessions (always has at least 1 root [`SessionKind::MainAssembly`] session).
#[derive(Debug, Clone)]
pub struct SessionStack {
    sessions: Vec<EditSession>,
}

impl SessionStack {
    /// Initializes a stack with the root `MainAssembly` session.
    #[must_use]
    pub fn new(initial_scene: Scene) -> Self {
        let title = initial_scene.name.clone();
        Self {
            sessions: vec![EditSession {
                kind: SessionKind::MainAssembly,
                title,
                history: HistoryManager::new("Initial Scene", initial_scene),
            }],
        }
    }

    /// Returns the active (topmost) session.
    #[must_use]
    pub fn active(&self) -> &EditSession {
        let idx = self.sessions.len().saturating_sub(1);
        &self.sessions[idx]
    }

    /// Returns a mutable reference to the active (topmost) session.
    pub fn active_mut(&mut self) -> &mut EditSession {
        let idx = self.sessions.len().saturating_sub(1);
        &mut self.sessions[idx]
    }

    /// Returns the parent session's scene (read-only) for rendering "Ghost Context" in nested editors.
    #[must_use]
    pub fn parent_scene(&self) -> Option<&Scene> {
        if self.sessions.len() >= 2 {
            Some(self.sessions[self.sessions.len() - 2].history.current())
        } else {
            None
        }
    }

    /// Number of active nested sessions (`1` = at root assembly).
    #[must_use]
    pub fn depth(&self) -> usize {
        self.sessions.len()
    }

    /// Breadcrumb titles from root down to the active session (e.g., `["Сборка", "Тумба_600", "2D Контур"]`).
    #[must_use]
    pub fn breadcrumbs(&self) -> Vec<&str> {
        self.sessions.iter().map(|s| s.title.as_str()).collect()
    }

    /// Opens a nested editing session forked from the active session's current [`Scene`].
    pub fn push(&mut self, kind: SessionKind, title: impl Into<String>) {
        let baseline = self.active().history.current().clone();
        let title_str = title.into();
        self.sessions.push(EditSession {
            kind,
            title: title_str.clone(),
            history: HistoryManager::new(format!("Open {title_str}"), baseline),
        });
    }

    /// Commits the active nested session, squashing all its local steps into **one** atomic
    /// history entry in the parent session.
    pub fn commit_top(&mut self, commit_label: impl Into<String>) -> Result<(), EngineError> {
        if self.sessions.len() <= 1 {
            return Err(EngineError::CannotPopRootSession);
        }
        let Some(finished) = self.sessions.pop() else {
            return Err(EngineError::CannotPopRootSession);
        };
        let final_scene = finished.history.current().clone();
        self.active_mut().history.commit(commit_label, final_scene);
        Ok(())
    }

    /// Cancels the active nested session, discarding all its local edits without touching the parent.
    pub fn cancel_top(&mut self) -> Result<(), EngineError> {
        if self.sessions.len() <= 1 {
            return Err(EngineError::CannotPopRootSession);
        }
        self.sessions.pop();
        Ok(())
    }
}
