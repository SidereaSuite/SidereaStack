//! Swift: `UndoHistory.swift` (SIDEREA-254). Undo and redo for edits that are snapshots of a value (the app uses it for the open
//! `FrameProject`): before an edit the caller records the value as it was and a name for the edit ("Exclude Frames"); `undo` hands
//! that value back and keeps the value it replaced for `redo`. Pure data, no UI: the app decides which menu item and which key
//! reach it.

/// One step: the name of the edit and the value on the far side of it (undo: before the edit, redo: after it).
#[derive(Debug, Clone, PartialEq)]
pub struct UndoEntry<State> {
    pub name: String,
    pub state: State,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoHistory<State> {
    limit: usize,
    undo_entries: Vec<UndoEntry<State>>,
    redo_entries: Vec<UndoEntry<State>>,
}

impl<State> UndoHistory<State> {
    /// Only the newest edits can be undone, so a long session does not keep a copy of the value for every edit it ever made.
    pub const DEFAULT_LIMIT: usize = 100;

    pub fn new() -> UndoHistory<State> {
        UndoHistory::with_limit(Self::DEFAULT_LIMIT)
    }

    pub fn with_limit(limit: usize) -> UndoHistory<State> {
        UndoHistory {
            limit: limit.max(1),
            undo_entries: Vec::new(),
            redo_entries: Vec::new(),
        }
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_entries.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_entries.is_empty()
    }

    /// The name of the edit `undo` takes back.
    pub fn undo_name(&self) -> Option<&str> {
        self.undo_entries.last().map(|entry| entry.name.as_str())
    }

    /// The name of the edit `redo` puts back.
    pub fn redo_name(&self) -> Option<&str> {
        self.redo_entries.last().map(|entry| entry.name.as_str())
    }

    /// The names of the edits that can be undone, oldest first: the project history the app lists.
    pub fn undo_names(&self) -> Vec<&str> {
        self.undo_entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect()
    }

    /// Notes an edit that is about to happen (or just happened) with the value as it was before. A new edit ends what could be
    /// redone.
    pub fn record(&mut self, name: impl Into<String>, before: State) {
        self.undo_entries.push(UndoEntry {
            name: name.into(),
            state: before,
        });
        if self.undo_entries.len() > self.limit {
            let excess = self.undo_entries.len() - self.limit;
            self.undo_entries.drain(..excess);
        }
        self.redo_entries.clear();
    }

    /// Takes back the newest edit: returns the value from before it and keeps `current` for `redo`. `None` when there is nothing to
    /// undo.
    pub fn undo(&mut self, current: State) -> Option<State> {
        let entry = self.undo_entries.pop()?;
        self.redo_entries.push(UndoEntry {
            name: entry.name,
            state: current,
        });
        Some(entry.state)
    }

    /// Puts back the edit `undo` took back last. `None` when there is nothing to redo.
    pub fn redo(&mut self, current: State) -> Option<State> {
        let entry = self.redo_entries.pop()?;
        self.undo_entries.push(UndoEntry {
            name: entry.name,
            state: current,
        });
        Some(entry.state)
    }

    /// Forgets every edit, for a value that something else replaced (another project) or that changed in a way the stack cannot
    /// follow.
    pub fn clear(&mut self) {
        self.undo_entries.clear();
        self.redo_entries.clear();
    }
}

impl<State> Default for UndoHistory<State> {
    fn default() -> Self {
        UndoHistory::new()
    }
}
