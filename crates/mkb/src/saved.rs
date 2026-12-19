//! Saved searches: a name, a query and a scope, kept in `saved_searches.json` so a search can be
//! run again with one command.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// The scopes a search can run in.
const SCOPES: [&str; 4] = ["folder", "subfolders", "tabs", "pc"];

/// The scope an unknown one falls back to.
const DEFAULT_SCOPE: &str = "folder";

/// One saved search: a name, the query text and the scope it runs in.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedSearch {
    /// The name the search is found and run by, unique without regard to case.
    pub name: String,
    /// The query text.
    pub query: String,
    /// Where it looks: `folder`, `subfolders`, `tabs` or `pc`.
    pub scope: String,
}

/// Every saved search in the order it was added, as kept in `saved_searches.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SavedSearches {
    /// The saved searches.
    pub searches: Vec<SavedSearch>,
}

/// A scope as stored: one of the four, lowercased, or the default one.
fn normalize_scope(scope: &str) -> String {
    let scope = scope.trim().to_ascii_lowercase();
    if SCOPES.contains(&scope.as_str()) {
        scope
    } else {
        DEFAULT_SCOPE.to_string()
    }
}

impl SavedSearches {
    /// The file this list is kept in, under [`crate::data_dir`].
    pub const FILE_NAME: &'static str = "saved_searches.json";

    /// Reads the list from [`Self::FILE_NAME`] in [`crate::data_dir`]; a missing file is empty.
    pub fn load() -> Self {
        Self::load_from(&crate::data_dir().join(Self::FILE_NAME))
    }

    /// Reads the list from `path`; a missing or corrupt file is empty.
    pub fn load_from(path: &Path) -> Self {
        crate::load_json(path)
    }

    /// Writes the list to [`Self::FILE_NAME`] in [`crate::data_dir`].
    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&crate::data_dir().join(Self::FILE_NAME))
    }

    /// Writes the list to `path`, creating its folder.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        crate::save_json(path, self)
    }

    /// Saves a search; false if the name or the query is blank. A scope other than `folder`,
    /// `subfolders`, `tabs` or `pc` becomes `folder`. A name already saved without regard to case
    /// is updated in place, keeping its place in the list.
    pub fn add(&mut self, name: &str, query: &str, scope: &str) -> bool {
        let name = name.trim();
        let query = query.trim();
        if name.is_empty() || query.is_empty() {
            return false;
        }
        let scope = normalize_scope(scope);
        if let Some(saved) = self
            .searches
            .iter_mut()
            .find(|saved| saved.name.eq_ignore_ascii_case(name))
        {
            saved.name = name.to_string();
            saved.query = query.to_string();
            saved.scope = scope;
            return true;
        }
        self.searches.push(SavedSearch {
            name: name.to_string(),
            query: query.to_string(),
            scope,
        });
        true
    }

    /// Forgets the search named `name` without regard to case; false if there is none.
    pub fn remove(&mut self, name: &str) -> bool {
        let Some(index) = self
            .searches
            .iter()
            .position(|saved| saved.name.eq_ignore_ascii_case(name))
        else {
            return false;
        };
        self.searches.remove(index);
        true
    }

    /// Renames the search `old` to `new` (trimmed); false if `old` is unknown, `new` is blank or
    /// another search already has that name.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        let Some(index) = self
            .searches
            .iter()
            .position(|saved| saved.name.eq_ignore_ascii_case(old))
        else {
            return false;
        };
        let collides = self
            .searches
            .iter()
            .enumerate()
            .any(|(other, saved)| other != index && saved.name.eq_ignore_ascii_case(new));
        if new.is_empty() || collides {
            return false;
        }
        self.searches[index].name = new.to_string();
        true
    }

    /// The search named `name` without regard to case.
    pub fn get(&self, name: &str) -> Option<&SavedSearch> {
        self.searches
            .iter()
            .find(|saved| saved.name.eq_ignore_ascii_case(name))
    }

    /// Every saved search, in the order it was added.
    pub fn all(&self) -> &[SavedSearch] {
        &self.searches
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_trims_names_and_queries_and_normalizes_the_scope() {
        let mut saved = SavedSearches::default();
        assert!(saved.add("  Reports  ", "  *.pdf  ", " TABS "));
        let search = saved.get("reports").unwrap();
        assert_eq!(search.name, "Reports");
        assert_eq!(search.query, "*.pdf");
        assert_eq!(search.scope, "tabs");

        assert!(saved.add("Pc", "notes", "  PC  "));
        assert_eq!(saved.get("PC").map(|s| s.scope.as_str()), Some("pc"));

        assert!(saved.add("Odd", "x", "everywhere"));
        assert_eq!(saved.get("odd").map(|s| s.scope.as_str()), Some("folder"));
        assert!(saved.add("Empty", "x", ""));
        assert_eq!(saved.get("empty").map(|s| s.scope.as_str()), Some("folder"));

        assert!(!saved.add("   ", "query", "folder"));
        assert!(!saved.add("Name", "   ", "folder"));
        assert_eq!(saved.all().len(), 4);
    }

    #[test]
    fn add_with_an_existing_name_replaces_it_in_place() {
        let mut saved = SavedSearches::default();
        assert!(saved.add("Reports", "*.pdf", "folder"));
        assert!(saved.add("Other", "*.txt", "pc"));
        assert!(saved.add("reports", "*.docx", "subfolders"));
        assert_eq!(saved.all().len(), 2);
        assert_eq!(saved.all()[0].name, "reports");
        assert_eq!(saved.all()[0].query, "*.docx");
        assert_eq!(saved.all()[0].scope, "subfolders");
        assert_eq!(saved.all()[1].name, "Other");
    }

    #[test]
    fn remove_and_get_match_names_without_regard_to_case() {
        let mut saved = SavedSearches::default();
        assert!(saved.add("Reports", "*.pdf", "folder"));
        assert!(saved.get("REPORTS").is_some());
        assert!(saved.get("Missing").is_none());
        assert!(!saved.remove("Missing"));
        assert!(saved.remove("reports"));
        assert!(saved.get("Reports").is_none());
        assert!(saved.all().is_empty());
    }

    #[test]
    fn rename_checks_blank_colliding_and_unknown_names() {
        let mut saved = SavedSearches::default();
        assert!(saved.add("Reports", "*.pdf", "folder"));
        assert!(saved.add("Photos", "*.jpg", "pc"));

        assert!(!saved.rename("Reports", "   "));
        assert!(!saved.rename("Reports", "photos"));
        assert!(!saved.rename("Missing", "Other"));

        assert!(saved.rename("reports", "  Documents  "));
        assert_eq!(saved.all()[0].name, "Documents");
        assert_eq!(saved.all()[0].query, "*.pdf");
        assert!(saved.get("documents").is_some());
        assert!(saved.get("reports").is_none());
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join(SavedSearches::FILE_NAME);
        let mut saved = SavedSearches::default();
        assert!(saved.add("Reports", "*.pdf", "folder"));
        assert!(saved.add("Photos", "*.jpg", "tabs"));
        saved.save_to(&path).unwrap();

        let back = SavedSearches::load_from(&path);
        assert_eq!(back.searches, saved.searches);
        assert_eq!(back.all().len(), 2);
        assert_eq!(back.get("photos").map(|s| s.scope.as_str()), Some("tabs"));
    }

    #[test]
    fn missing_file_loads_as_an_empty_list() {
        let dir = tempfile::tempdir().unwrap();
        let saved = SavedSearches::load_from(&dir.path().join("none.json"));
        assert!(saved.all().is_empty());
    }
}
