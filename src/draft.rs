//! Browser storage contains only the same node array used by JSON export.
use crate::{
    editor::{Graph, History},
    model::{DialogNode, sample_dialog},
};

const KEY: &str = "dialog-editor.draft.v1";
const TAB: &str = "dialog-editor.tab.v1";
const CONFLICT: &str = "Draft changed elsewhere · saved in this tab only";
const FAILED: &str = "Not saved · export JSON to keep your work";
const CORRUPT: &str = "Unreadable draft · autosave paused until Start fresh";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn tab_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok()?
}

pub struct Draft {
    pub conflict: bool,
    pub history: History,
    pub status: &'static str,
    last_saved: Option<String>,
    pub corrupt: bool,
}

impl Draft {
    pub fn is_new(&self) -> bool {
        self.last_saved.is_none() && !self.conflict && !self.history.can_undo()
    }

    pub fn load() -> Self {
        let stored = storage().and_then(|s| s.get_item(KEY).ok());
        let last_saved = stored.clone().flatten();
        let parsed = last_saved.as_deref().map(Graph::parse).transpose();
        let corrupt = parsed.is_err();
        // Keep both versions even when two tabs wrote between the storage check and set.
        let tab = tab_storage().and_then(|s| s.get_item(TAB).ok().flatten());
        let recovery = tab
            .as_ref()
            .filter(|text| Some(*text) != last_saved.as_ref())
            .and_then(|text| Graph::parse(text).ok());
        let conflict = recovery.is_some();
        let status = match (&stored, corrupt, conflict) {
            (_, true, true) => "Unreadable browser draft · recovered this tab",
            (_, true, _) => CORRUPT,
            (_, _, true) => CONFLICT,
            (None, _, _) => FAILED,
            (Some(None), _, _) => "Autosave on · this browser",
            _ => "Restored from this browser",
        };
        let graph = recovery.or_else(|| parsed.ok().flatten());
        Self {
            history: History::new(graph.unwrap_or_else(|| Graph(sample_dialog()))),
            last_saved,
            status,
            corrupt,
            conflict,
        }
    }

    pub fn use_browser_copy(&mut self) {
        let Some(store) = storage() else { return };
        let Ok(existing) = store.get_item(KEY) else {
            return;
        };
        let Ok(graph) = Graph::parse(existing.as_deref().unwrap_or("[]")) else {
            return;
        };
        self.history.edit(|g| *g = graph);
        self.last_saved = existing;
        self.conflict = false;
        self.save();
    }

    pub fn confirm_replacement(&self) -> bool {
        let readable = tab_storage()
            .and_then(|s| s.get_item(TAB).ok().flatten())
            .is_some_and(|json| Graph::parse(&json).is_ok_and(|g| !g.0.is_empty()));
        if !readable {
            return self.confirm_shared_replacement();
        }
        web_sys::window().is_some_and(|w| {
            w.confirm_with_message("This will overwrite the readable recovery copy in this tab. Discard that copy too?").unwrap_or(false)
        })
    }

    pub fn confirm_shared_replacement(&self) -> bool {
        let shared = self
            .last_saved
            .as_deref()
            .is_some_and(|s| Graph::parse(s).is_ok_and(|g| !g.0.is_empty()));
        !shared
            || web_sys::window().is_some_and(|w| {
                w.confirm_with_message(
                    "The browser still has a readable draft. Overwrite that saved copy?",
                )
                .unwrap_or(false)
            })
    }

    pub fn keep_tab_copy(&mut self) {
        self.corrupt = false;
        self.conflict = false;
        self.save();
    }

    pub fn nodes(&self) -> &[DialogNode] {
        &self.history.current.0
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Graph) -> T) -> T {
        let (result, changed) = self.history.edit(change);
        if changed {
            self.save();
        }
        result
    }

    pub fn step(&mut self, redo: bool) {
        if self.history.step(redo) {
            self.save();
        }
    }

    pub fn fresh(&mut self) {
        self.conflict = false;
        self.corrupt = false;
        self.history.edit(|g| *g = Graph::default());
        self.save();
    }

    fn save(&mut self) {
        if self.corrupt && !self.conflict {
            return;
        }
        self.status = FAILED;
        let Ok(json) = serde_json::to_string(self.nodes()) else {
            return;
        };
        // A failed shared write must not leave this tab with a stale recovery snapshot.
        let protected = tab_storage().is_some_and(|store| store.set_item(TAB, &json).is_ok());
        if self.corrupt {
            if protected {
                self.status = "Unreadable browser draft · saved in this tab only";
            }
            return;
        }
        if protected {
            self.status = "Not saved to browser · kept in this tab until closed";
        }
        let Some(store) = storage() else { return };
        let Ok(existing) = store.get_item(KEY) else {
            return;
        };
        if existing != self.last_saved || self.conflict {
            self.last_saved = existing;
            self.conflict = true;
            self.status = if protected {
                CONFLICT
            } else {
                "Draft changed elsewhere · not saved · export JSON"
            };
            return;
        }
        if store.set_item(KEY, &json).is_ok() {
            self.last_saved = Some(json);
            self.status = "Saved in this browser";
        }
    }
}
