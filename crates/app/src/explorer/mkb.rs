//! MK-B: saved searches in a pane. A saved search is a query text and a scope
//! (`folder`/`subfolders`/`tabs`/`pc`, [`arke_mkb::saved`]): running it types the query in the
//! filter/search box and switches the box to that scope.

use gpui::{Context, Window};

use super::Explorer;
use super::scope::Scope;

impl Explorer {
    /// Puts `query` in the filter/search box and searches in `scope`: `"folder"` in the folder
    /// shown, `"subfolders"` below it, `"pc"` (and `"tabs"`, unsupported for now) the whole PC.
    pub(crate) fn run_saved_search(
        &mut self,
        query: &str,
        scope: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scope = match scope {
            "folder" => Scope::Here,
            "pc" | "tabs" => Scope::Computer,
            _ => Scope::Subfolders,
        };
        self.set_scope(scope, cx);
        self.write_query(query.to_string(), None, true, window, cx);
    }

    /// The query text of the filter/search box, trimmed; empty when there is none.
    pub(crate) fn current_search_query(&self) -> String {
        self.query.trim().to_string()
    }

    /// The scope searched right now, as a saved search stores it.
    pub(crate) fn current_search_scope(&self) -> &'static str {
        match self.active_scope() {
            Scope::Here => "folder",
            Scope::Subfolders => "subfolders",
            Scope::Computer => "pc",
        }
    }

    /// Puts `tag` on every item selected in this pane, creating the tag on first use with the
    /// next colour of [`TAG_COLORS`]; returns how many items carry it afterwards (0 when nothing
    /// is selected or the tag name is blank).
    pub(crate) fn assign_tag_to_selection(&mut self, tag: &str) -> usize {
        let tag = tag.trim().trim_start_matches('#').trim();
        let targets = self.menu_targets();
        if tag.is_empty() || targets.is_empty() {
            return 0;
        }
        let mut store = arke_mkb::tags::TagStore::load();
        if !store.tags.iter().any(|t| t.name.eq_ignore_ascii_case(tag))
            && !store.create(tag, TAG_COLORS[store.tags.len() % TAG_COLORS.len()])
        {
            return 0;
        }
        for (path, _) in &targets {
            store.assign(&path.to_string_lossy(), tag);
        }
        if let Err(err) = store.save() {
            log::warn!("MK-B: saving tags failed: {err}");
        }
        targets.len()
    }

    /// Takes `tag` off every item selected in this pane; returns how many lost it.
    pub(crate) fn unassign_tag_from_selection(&mut self, tag: &str) -> usize {
        let tag = tag.trim().trim_start_matches('#').trim();
        let targets = self.menu_targets();
        if tag.is_empty() || targets.is_empty() {
            return 0;
        }
        let mut store = arke_mkb::tags::TagStore::load();
        let mut removed = 0;
        for (path, _) in &targets {
            if store.unassign(&path.to_string_lossy(), tag) {
                removed += 1;
            }
        }
        if removed > 0 && let Err(err) = store.save() {
            log::warn!("MK-B: saving tags failed: {err}");
        }
        removed
    }
}

/// Colours given to new tags in turn (`#rrggbb`).
const TAG_COLORS: [&str; 8] = [
    "#f5a623", "#4a9eff", "#3ecf8e", "#e5484d", "#a78bfa", "#f472b6", "#14b8a6", "#f97316",
];
