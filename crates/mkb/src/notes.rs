//! MK-B: user notes attached to a file or folder path, with optional tags.
//!
//! Pure JSON store in `%APPDATA%\Arke\mkb\notes.json`, keyed like [`crate::tags::path_key`] so
//! Windows paths match case-insensitively. No UI, no I/O beyond `store::load_json`/`save_json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::store;
use crate::tags::path_key;

/// One note attached to a path.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// The original path as the user saw it.
    pub path: String,
    /// The note's text.
    pub text: String,
    /// Unix timestamp of the last edit (seconds).
    pub updated: u64,
    /// Tags attached to this note (in addition to the shared colour tags).
    #[serde(default)]
    pub tags: Vec<String>,
}

/// The on-disk notes table, keyed by [`path_key`].
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NoteStore {
    /// Notes by normalized path.
    #[serde(default)]
    pub notes: BTreeMap<String, Note>,
}

impl NoteStore {
    /// Loads `notes.json` from the MK-B data folder.
    pub fn load() -> Self {
        Self::load_from(&store::data_dir().join("notes.json"))
    }

    /// Loads a note store from one JSON file; a missing or corrupt file reads as empty.
    pub fn load_from(path: &Path) -> Self {
        store::load_json(path)
    }

    /// Saves the store to `notes.json` in the MK-B data folder.
    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&store::data_dir().join("notes.json"))
    }

    /// Saves the store to one JSON file, atomically through [`store::save_json`].
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        store::save_json(path, self)
    }

    /// Writes (or clears, when `text` is empty) the note for `path`. Returns whether anything
    /// changed.
    pub fn set(&mut self, path: &str, text: &str, updated: u64) -> bool {
        let key = path_key(path);
        let text = text.trim();
        if text.is_empty() {
            return self.notes.remove(&key).is_some();
        }
        let tags = self
            .notes
            .get(&key)
            .map_or_else(Vec::new, |note| note.tags.clone());
        let changed = self
            .notes
            .get(&key)
            .is_none_or(|old| old.text != text || old.tags != tags);
        if changed {
            self.notes.insert(
                key,
                Note {
                    path: path.to_owned(),
                    text: text.to_owned(),
                    updated,
                    tags,
                },
            );
        }
        changed
    }

    /// Reads the note for `path`, case-insensitively on Windows.
    pub fn get(&self, path: &str) -> Option<&Note> {
        self.notes.get(&path_key(path))
    }

    /// Removes the note for `path`; returns whether one existed.
    pub fn remove(&mut self, path: &str) -> bool {
        self.notes.remove(&path_key(path)).is_some()
    }

    /// Adds a tag to the note for `path` (creating an empty note when needed).
    pub fn tag(&mut self, path: &str, tag: &str) -> bool {
        let tag = tag.trim();
        if tag.is_empty() {
            return false;
        }
        let key = path_key(path);
        let note = self.notes.entry(key).or_insert_with(|| Note {
            path: path.to_owned(),
            text: String::new(),
            updated: 0,
            tags: Vec::new(),
        });
        if note
            .tags
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(tag))
        {
            return false;
        }
        note.tags.push(tag.to_owned());
        true
    }

    /// Notes in reverse update order (most recent first), optionally filtered by a case-insensitive
    /// substring over path, text and tags.
    pub fn recent(&self, query: &str) -> Vec<&Note> {
        let needle = query.trim().to_lowercase();
        let mut out: Vec<&Note> = self
            .notes
            .values()
            .filter(|note| {
                if needle.is_empty() {
                    return !note.text.is_empty() || !note.tags.is_empty();
                }
                note.path.to_lowercase().contains(&needle)
                    || note.text.to_lowercase().contains(&needle)
                    || note
                        .tags
                        .iter()
                        .any(|tag| tag.to_lowercase().contains(&needle))
            })
            .collect();
        out.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.path.cmp(&b.path)));
        out
    }
}

/// Storage path for notes (overridden by `ARKE_MKB_DIR` in tests).
pub fn notes_file() -> PathBuf {
    store::data_dir().join("notes.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_and_remove_are_case_insensitive_on_paths() {
        let mut store = NoteStore::default();
        assert!(!store.set(r"C:\Work\Report.pdf", "  ", 10));
        assert!(store.set(r"C:\Work\Report.pdf", "Call Ada", 10));
        assert_eq!(
            store.get(r"c:\work\report.PDF").map(|n| n.text.as_str()),
            Some("Call Ada")
        );
        assert!(!store.set(r"c:\work\report.pdf", "Call Ada", 11));
        assert!(store.set(r"c:\work\report.pdf", "Call Ada again", 12));
        assert!(store.remove(r"C:\WORK\REPORT.PDF"));
        assert!(store.get(r"C:\Work\Report.pdf").is_none());
    }

    #[test]
    fn tags_and_recent_search_work() {
        let mut store = NoteStore::default();
        store.set(r"C:\a.txt", "first note", 1);
        store.tag(r"C:\a.txt", "urgent");
        assert!(!store.tag(r"c:\A.TXT", "URGENT"));
        store.set(r"C:\b.txt", "second note", 2);
        assert_eq!(store.recent("").len(), 2);
        assert_eq!(store.recent("")[0].path, r"C:\b.txt");
        assert_eq!(store.recent("urgent").len(), 1);
        assert_eq!(store.recent("URGENT")[0].path, r"C:\a.txt");
        assert_eq!(store.recent("first")[0].tags, vec!["urgent"]);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.json");
        let mut store = NoteStore::default();
        store.set(r"C:\Work\A.pdf", "مراجعة الغد", 99);
        store.tag(r"C:\Work\A.pdf", "مهم");
        store.save_to(&file).unwrap();
        let loaded = NoteStore::load_from(&file);
        assert_eq!(loaded.get(r"c:\work\a.pdf").unwrap().text, "مراجعة الغد");
        assert_eq!(loaded.get(r"c:\work\a.pdf").unwrap().tags, vec!["مهم"]);
    }
}
