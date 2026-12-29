//! Browser storage contains only the same node array used by JSON export.
use crate::{
    editor::{Graph, History},
    model::{DialogNode, sample_dialog},
};

const KEY: &str = "dialog-editor.draft.v1";
const FAILED: &str = "Not saved · export JSON to keep your work";
const CORRUPT: &str = "Unreadable draft · autosave paused until Start fresh";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub struct Draft {
    pub history: History,
    pub status: &'static str,
    last_saved: Option<String>,
    corrupt: bool,
}

impl Draft {
    pub fn load() -> Self {
        let stored = storage().and_then(|s| s.get_item(KEY).ok());
        let last_saved = stored.clone().flatten();
        let parsed = last_saved.as_deref().map(Graph::parse).transpose();
        let corrupt = parsed.is_err();
        let status = match (&stored, corrupt) {
            (None, _) => FAILED,
            (_, true) => CORRUPT,
            (Some(None), _) => "Autosave on · this browser",
            _ => "Restored from this browser",
        };
        Self {
            history: History::new(
                parsed
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| Graph(sample_dialog())),
            ),
            last_saved,
            status,
            corrupt,
        }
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
        self.corrupt = false;
        self.history.edit(|g| *g = Graph::default());
        self.save();
    }

    fn save(&mut self) {
        if self.corrupt {
            return;
        }
        self.status = FAILED;
        let Some(store) = storage() else { return };
        let Ok(existing) = store.get_item(KEY) else {
            return;
        };
        if existing != self.last_saved {
            self.status = "Draft changed elsewhere · export JSON before reloading";
            return;
        }
        let Ok(json) = serde_json::to_string(self.nodes()) else {
            return;
        };
        if store.set_item(KEY, &json).is_ok() {
            self.last_saved = Some(json);
            self.status = "Saved in this browser";
        }
    }
}
