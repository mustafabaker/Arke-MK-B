//! Tags: colored names that files and folders carry wherever they are, kept in `tags.json`.
//!
//! Tag names are matched without regard to case and compared trimmed. Paths are matched the way
//! Windows does: case-insensitively, with `/` and `\` treated the same and trailing separators
//! dropped.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The color a tag gets when none, or a malformed one, is given.
const DEFAULT_COLOR: &str = "#f5a623";

/// A colored name that files and folders carry.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tag {
    /// The name, unique among the tags without regard to case.
    pub name: String,
    /// The color, `#rrggbb`.
    pub color: String,
}

/// Every tag and the paths carrying them, as kept in `tags.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TagStore {
    /// The tags in display order.
    pub tags: Vec<Tag>,
    /// Path to the names of the tags it carries.
    pub assignments: BTreeMap<String, Vec<String>>,
}

/// The key a path is compared by: `/` read as `\`, trailing separators dropped and the whole key
/// lowercased. A drive root (`C:\`) and a path of separators only keep their trailing separator.
pub fn path_key(path: &str) -> String {
    trim_trailing_separators(&path.replace('/', "\\")).to_ascii_lowercase()
}

/// Drops trailing separators, keeping those of a drive root or of a path made of separators only.
fn trim_trailing_separators(path: &str) -> String {
    let is_separator = |byte: u8| byte == b'\\' || byte == b'/';
    let bytes = path.as_bytes();
    let drive_root = bytes.len() == 3 && bytes[1] == b':' && is_separator(bytes[2]);
    let separators_only = !bytes.is_empty() && bytes.iter().all(|&byte| is_separator(byte));
    if drive_root || separators_only {
        return path.to_string();
    }
    path.trim_end_matches(['\\', '/']).to_string()
}

/// The key a path is stored under: as given, trailing separators dropped, case kept.
fn store_key(path: &str) -> String {
    trim_trailing_separators(path)
}

/// The stored key matching `path`, if the store has an entry for it.
fn find_key(assignments: &BTreeMap<String, Vec<String>>, path: &str) -> Option<String> {
    let key = path_key(path);
    assignments
        .keys()
        .find(|stored| path_key(stored) == key)
        .cloned()
}

/// A color as stored: `#rrggbb` as given, otherwise the default color.
fn normalize_color(color: &str) -> String {
    let color = color.trim();
    let hex = color.strip_prefix('#').unwrap_or_default();
    if hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        color.to_string()
    } else {
        DEFAULT_COLOR.to_string()
    }
}

impl TagStore {
    /// The file this store is kept in, under [`crate::data_dir`].
    pub const FILE_NAME: &'static str = "tags.json";

    /// Reads the store from [`Self::FILE_NAME`] in [`crate::data_dir`]; a missing file is empty.
    pub fn load() -> Self {
        Self::load_from(&crate::data_dir().join(Self::FILE_NAME))
    }

    /// Reads the store from `path`; a missing or corrupt file is empty.
    pub fn load_from(path: &Path) -> Self {
        crate::load_json(path)
    }

    /// Writes the store to [`Self::FILE_NAME`] in [`crate::data_dir`].
    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&crate::data_dir().join(Self::FILE_NAME))
    }

    /// Writes the store to `path`, creating its folder.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        crate::save_json(path, self)
    }

    /// Adds a tag; false if the name is empty or already taken without regard to case. An empty
    /// or malformed color becomes `#f5a623`.
    pub fn create(&mut self, name: &str, color: &str) -> bool {
        let name = name.trim();
        if name.is_empty()
            || self
                .tags
                .iter()
                .any(|tag| tag.name.eq_ignore_ascii_case(name))
        {
            return false;
        }
        self.tags.push(Tag {
            name: name.to_string(),
            color: normalize_color(color),
        });
        true
    }

    /// Removes the tag named `name` without regard to case, and takes it off every path; false if
    /// there is no such tag.
    pub fn remove(&mut self, name: &str) -> bool {
        let Some(index) = self
            .tags
            .iter()
            .position(|tag| tag.name.eq_ignore_ascii_case(name))
        else {
            return false;
        };
        let removed = self.tags.remove(index).name;
        self.assignments.retain(|_, names| {
            names.retain(|name| !name.eq_ignore_ascii_case(&removed));
            !names.is_empty()
        });
        true
    }

    /// Renames the tag `old` to `new` (trimmed) in the tags and on every path; false if `old` is
    /// unknown, `new` is empty, or `new` names another tag.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        let Some(index) = self
            .tags
            .iter()
            .position(|tag| tag.name.eq_ignore_ascii_case(old))
        else {
            return false;
        };
        let collides = self
            .tags
            .iter()
            .enumerate()
            .any(|(other, tag)| other != index && tag.name.eq_ignore_ascii_case(new));
        if new.is_empty() || collides {
            return false;
        }
        let old_name = std::mem::replace(&mut self.tags[index].name, new.to_string());
        for names in self.assignments.values_mut() {
            for name in names.iter_mut() {
                if name.eq_ignore_ascii_case(&old_name) {
                    *name = new.to_string();
                }
            }
        }
        true
    }

    /// Puts the tag `tag` on `path`; false if the tag is unknown, the path is empty, or the path
    /// already carries that tag.
    pub fn assign(&mut self, path: &str, tag: &str) -> bool {
        let Some(canonical) = self
            .tags
            .iter()
            .find(|known| known.name.eq_ignore_ascii_case(tag))
            .map(|known| known.name.clone())
        else {
            return false;
        };
        let path = path.trim();
        if path.is_empty() {
            return false;
        }
        if let Some(stored) = find_key(&self.assignments, path) {
            let Some(names) = self.assignments.get_mut(&stored) else {
                return false;
            };
            if names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&canonical))
            {
                return false;
            }
            names.push(canonical);
            return true;
        }
        self.assignments.insert(store_key(path), vec![canonical]);
        true
    }

    /// Takes the tag `tag` off `path`; false if the path does not carry it.
    pub fn unassign(&mut self, path: &str, tag: &str) -> bool {
        let Some(stored) = find_key(&self.assignments, path) else {
            return false;
        };
        let Some(names) = self.assignments.get_mut(&stored) else {
            return false;
        };
        let Some(position) = names.iter().position(|name| name.eq_ignore_ascii_case(tag)) else {
            return false;
        };
        names.remove(position);
        if names.is_empty() {
            self.assignments.remove(&stored);
        }
        true
    }

    /// The tags `path` carries, in the store's tag order.
    pub fn tags_of(&self, path: &str) -> Vec<String> {
        let Some(stored) = find_key(&self.assignments, path) else {
            return Vec::new();
        };
        let Some(names) = self.assignments.get(&stored) else {
            return Vec::new();
        };
        self.tags
            .iter()
            .filter(|tag| {
                names
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&tag.name))
            })
            .map(|tag| tag.name.clone())
            .collect()
    }

    /// The stored paths carrying the tag `tag` without regard to case, in path order.
    pub fn paths_with_tag(&self, tag: &str) -> Vec<String> {
        self.assignments
            .iter()
            .filter(|(_, names)| names.iter().any(|name| name.eq_ignore_ascii_case(tag)))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// Whether `path` carries the tag `tag` without regard to case.
    pub fn has_tag(&self, path: &str, tag: &str) -> bool {
        find_key(&self.assignments, path)
            .and_then(|stored| self.assignments.get(&stored))
            .is_some_and(|names| names.iter().any(|name| name.eq_ignore_ascii_case(tag)))
    }

    /// The tags with how many paths carry each, in display order.
    pub fn tags_with_counts(&self) -> Vec<(Tag, usize)> {
        self.tags
            .iter()
            .map(|tag| {
                let count = self
                    .assignments
                    .values()
                    .filter(|names| {
                        names
                            .iter()
                            .any(|name| name.eq_ignore_ascii_case(&tag.name))
                    })
                    .count();
                (tag.clone(), count)
            })
            .collect()
    }

    /// Every path that carries at least one tag, in path order.
    pub fn all_paths(&self) -> Vec<String> {
        self.assignments.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with(names: &[&str]) -> TagStore {
        let mut store = TagStore::default();
        for name in names {
            assert!(store.create(name, "#123456"));
        }
        store
    }

    #[test]
    fn create_rejects_empty_and_duplicate_names() {
        let mut store = TagStore::default();
        assert!(!store.create("   ", "#123456"));
        assert!(store.create("Work", "#123456"));
        assert!(!store.create("work", "#654321"));
        assert!(!store.create(" WORK ", "#654321"));
        assert_eq!(store.tags.len(), 1);
        assert_eq!(store.tags[0].name, "Work");
        assert_eq!(store.tags[0].color, "#123456");
    }

    #[test]
    fn create_defaults_a_missing_or_malformed_color() {
        let mut store = TagStore::default();
        assert!(store.create("Empty", ""));
        assert!(store.create("Space", "   "));
        assert!(store.create("Word", "red"));
        assert!(store.create("Short", "#12345"));
        assert!(store.create("Long", "#1234567"));
        assert!(store.create("NoHash", "123456"));
        for tag in &store.tags {
            assert_eq!(tag.color, DEFAULT_COLOR, "tag {:?}", tag.name);
        }
        assert!(store.create("Kept", " #a1B2c3 "));
        assert_eq!(
            store.tags.last().map(|tag| tag.color.as_str()),
            Some("#a1B2c3")
        );
    }

    #[test]
    fn assign_unassign_tags_of_and_has_tag() {
        let mut store = store_with(&["Work", "Home"]);
        assert!(store.assign("C:\\Users\\x\\Documents", "work"));
        assert!(store.assign("C:\\Users\\x\\Documents", "Home"));
        assert_eq!(
            store.tags_of("C:\\Users\\x\\Documents"),
            vec!["Work", "Home"]
        );
        assert_eq!(store.tags_of("c:/users/X/documents/"), vec!["Work", "Home"]);
        assert!(store.has_tag("C:/Users/x/Documents/", "WORK"));
        assert!(!store.has_tag("C:/Users/x/Documents/", "Other"));

        assert!(store.unassign("c:/users/x/documents", "work"));
        assert_eq!(store.tags_of("C:\\Users\\x\\Documents"), vec!["Home"]);
        assert!(!store.unassign("c:/users/x/documents", "work"));
        assert!(store.unassign("C:\\Users\\x\\Documents", "home"));
        assert!(store.all_paths().is_empty());
    }

    #[test]
    fn assign_refuses_unknown_tag_and_empty_path() {
        let mut store = store_with(&["Work"]);
        assert!(!store.assign("C:\\a", "Missing"));
        assert!(!store.assign("   ", "Work"));
        assert!(store.assignments.is_empty());
        assert!(!store.unassign("C:\\a", "Work"));
        assert!(store.tags_of("C:\\a").is_empty());
    }

    #[test]
    fn assign_twice_in_another_case_is_refused_and_keeps_one_key() {
        let mut store = store_with(&["Work"]);
        assert!(store.assign("C:\\Users\\x", "Work"));
        assert!(!store.assign("c:/USERS/X/", "work"));
        assert_eq!(store.all_paths(), vec!["C:\\Users\\x"]);
        assert_eq!(store.tags_of("C:\\users\\x").len(), 1);
    }

    #[test]
    fn paths_with_tag_and_counts_follow_tag_order() {
        let mut store = store_with(&["Work", "Home"]);
        assert!(store.assign("C:\\a", "Work"));
        assert!(store.assign("C:\\b", "work"));
        assert!(store.assign("C:\\b", "Home"));
        assert_eq!(store.paths_with_tag("WORK"), vec!["C:\\a", "C:\\b"]);
        assert_eq!(store.paths_with_tag("home"), vec!["C:\\b"]);
        assert!(store.paths_with_tag("missing").is_empty());
        let counts = store.tags_with_counts();
        assert_eq!(counts.len(), 2);
        assert_eq!(counts[0].0.name, "Work");
        assert_eq!(counts[0].1, 2);
        assert_eq!(counts[1].0.name, "Home");
        assert_eq!(counts[1].1, 1);
    }

    #[test]
    fn rename_updates_the_tag_and_every_assignment() {
        let mut store = store_with(&["Work", "Home"]);
        assert!(store.assign("C:\\a", "Work"));
        assert!(store.assign("C:\\b", "work"));
        assert!(store.rename("work", "  Office  "));
        assert_eq!(store.tags[0].name, "Office");
        assert_eq!(store.tags_of("C:\\a"), vec!["Office"]);
        assert_eq!(store.tags_of("C:\\b"), vec!["Office"]);
        assert_eq!(store.paths_with_tag("office"), vec!["C:\\a", "C:\\b"]);
        assert!(store.paths_with_tag("work").is_empty());
    }

    #[test]
    fn rename_refuses_empty_colliding_and_unknown_names() {
        let mut store = store_with(&["Work", "Home"]);
        assert!(store.assign("C:\\a", "Work"));
        assert!(!store.rename("Work", "   "));
        assert!(!store.rename("Work", "home"));
        assert!(!store.rename("Nope", "Other"));
        assert!(store.rename("Work", "WORK"));
        assert_eq!(store.tags[0].name, "WORK");
        assert_eq!(store.tags_of("C:\\a"), vec!["WORK"]);
    }

    #[test]
    fn remove_cleans_assignments_and_drops_emptied_paths() {
        let mut store = store_with(&["Work", "Home"]);
        assert!(store.assign("C:\\a", "Work"));
        assert!(store.assign("C:\\a", "Home"));
        assert!(store.assign("C:\\b", "Work"));
        assert!(store.remove("WORK"));
        assert_eq!(store.tags.len(), 1);
        assert_eq!(store.tags[0].name, "Home");
        assert_eq!(store.all_paths(), vec!["C:\\a"]);
        assert_eq!(store.tags_of("C:\\a"), vec!["Home"]);
        assert!(!store.remove("Work"));
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join(TagStore::FILE_NAME);
        let mut store = store_with(&["Work", "Home"]);
        assert!(store.assign("C:\\a", "Work"));
        assert!(store.assign("C:\\b", "Home"));
        store.save_to(&path).unwrap();

        let back = TagStore::load_from(&path);
        assert_eq!(back.tags, store.tags);
        assert_eq!(back.assignments, store.assignments);
        assert_eq!(back.tags_of("c:/A/"), vec!["Work"]);
    }

    #[test]
    fn missing_file_loads_as_an_empty_store() {
        let dir = tempfile::tempdir().unwrap();
        let store = TagStore::load_from(&dir.path().join("none.json"));
        assert!(store.tags.is_empty());
        assert!(store.assignments.is_empty());
    }

    #[test]
    fn path_key_normalizes_slashes_case_and_trailing_separators() {
        assert_eq!(path_key("C:\\Users\\x\\"), "c:\\users\\x");
        assert_eq!(path_key("C:/Users/x/"), "c:\\users\\x");
        assert_eq!(path_key("C:/Users/x"), "c:\\users\\x");
        assert_eq!(path_key("D:/Data//"), "d:\\data");
        assert_eq!(path_key("C:\\"), "c:\\");
        assert_eq!(path_key("C:/"), "c:\\");
        assert_eq!(path_key("\\\\server\\share\\"), "\\\\server\\share");
        assert_eq!(path_key("\\\\server\\share"), "\\\\server\\share");
        assert_eq!(path_key("\\\\"), "\\\\");
        assert_eq!(path_key(""), "");
    }
}
