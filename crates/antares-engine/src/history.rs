//! Linear Memento [`HistoryManager`] with timeline cursor (`jump_to`) and `Preview -> Commit` coalescing.
//!
//! No per-command `undo()` functions are needed: each committed step stores an immutable snapshot
//! of `T` (which shares unchanged panels in O(1) memory via `Arc` inside `Scene`).

use crate::error::EngineError;

/// A single recorded step on the visual Undo/Redo history timeline.
#[derive(Debug, Clone)]
pub struct HistoryEntry<T> {
    /// Human-readable operation label shown on hover in the timeline bar.
    pub label: String,
    /// Immutable snapshot of the state after this operation.
    pub state: T,
}

/// Generic linear history timeline supporting `undo`, `redo`, arbitrary `jump_to(index)`,
/// and non-polluting `Preview -> Commit` drag coalescing.
#[derive(Debug, Clone)]
pub struct HistoryManager<T> {
    entries: Vec<HistoryEntry<T>>,
    cursor: usize,
    /// Transient preview state shown during mouse drag before commit.
    preview: Option<T>,
}

impl<T: Clone> HistoryManager<T> {
    /// Creates a history timeline initialized with an initial baseline state (index `0`).
    #[must_use]
    pub fn new(initial_label: impl Into<String>, initial_state: T) -> Self {
        Self {
            entries: vec![HistoryEntry {
                label: initial_label.into(),
                state: initial_state,
            }],
            cursor: 0,
            preview: None,
        }
    }

    /// Returns the currently active state (live preview if dragging, otherwise `entries[cursor]`).
    #[must_use]
    pub fn current(&self) -> &T {
        if let Some(ref preview) = self.preview {
            preview
        } else {
            &self.entries[self.cursor].state
        }
    }

    /// Returns all recorded timeline entries for rendering the bottom history bar.
    #[must_use]
    pub fn entries(&self) -> &[HistoryEntry<T>] {
        &self.entries
    }

    /// Returns the 0-based index of the active timeline marker.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Returns `true` if a live `Preview` interaction is currently active.
    #[must_use]
    pub fn is_previewing(&self) -> bool {
        self.preview.is_some()
    }

    /// Returns `true` if at least one step can be undone.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    /// Returns `true` if at least one step can be redone.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    /// Sets or updates the transient preview state without creating a timeline entry.
    pub fn set_preview(&mut self, state: T) {
        self.preview = Some(state);
    }

    /// Cancels an active preview, restoring `entries[cursor]`.
    pub fn cancel_preview(&mut self) {
        self.preview = None;
    }

    /// Commits `new_state` as a new timeline entry after `cursor`.
    ///
    /// Discards any active preview and truncates future redo entries beyond `cursor`.
    pub fn commit(&mut self, label: impl Into<String>, new_state: T) {
        self.preview = None;
        self.entries.truncate(self.cursor + 1);
        self.entries.push(HistoryEntry {
            label: label.into(),
            state: new_state,
        });
        self.cursor = self.entries.len() - 1;
    }

    /// Moves the timeline cursor one step backward (`Ctrl+Z`).
    pub fn undo(&mut self) -> Result<&T, EngineError> {
        self.preview = None;
        if !self.can_undo() {
            return Err(EngineError::HistoryBoundary("undo"));
        }
        self.cursor -= 1;
        Ok(&self.entries[self.cursor].state)
    }

    /// Moves the timeline cursor one step forward (`Ctrl+Y`).
    pub fn redo(&mut self) -> Result<&T, EngineError> {
        self.preview = None;
        if !self.can_redo() {
            return Err(EngineError::HistoryBoundary("redo"));
        }
        self.cursor += 1;
        Ok(&self.entries[self.cursor].state)
    }

    /// Jumps directly to any recorded step `index` on the bottom timeline bar (O(1)).
    pub fn jump_to(&mut self, index: usize) -> Result<&T, EngineError> {
        self.preview = None;
        if index >= self.entries.len() {
            return Err(EngineError::InvalidHistoryIndex {
                index,
                len: self.entries.len(),
            });
        }
        self.cursor = index;
        Ok(&self.entries[self.cursor].state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_timeline_undo_redo_jump_and_preview() {
        let mut hist = HistoryManager::new("Init", 0_i32);
        hist.commit("Step 1", 10);
        hist.commit("Step 2", 20);
        hist.commit("Step 3", 30);

        assert_eq!(*hist.current(), 30);
        assert_eq!(hist.cursor(), 3);
        assert_eq!(hist.entries().len(), 4);

        // Jump straight to step 1
        assert_eq!(hist.jump_to(1).ok(), Some(&10));
        assert_eq!(hist.cursor(), 1);
        assert!(hist.can_undo());
        assert!(hist.can_redo());

        // Preview during drag does not alter timeline length
        hist.set_preview(15);
        assert_eq!(*hist.current(), 15);
        assert_eq!(hist.entries().len(), 4);

        // Commit truncates future steps (20, 30) and adds 1 clean step
        hist.commit("Step 2b", 18);
        assert_eq!(*hist.current(), 18);
        assert_eq!(hist.entries().len(), 3);
        assert!(!hist.can_redo());

        assert_eq!(hist.undo().ok(), Some(&10));
        assert_eq!(hist.redo().ok(), Some(&18));
    }
}
