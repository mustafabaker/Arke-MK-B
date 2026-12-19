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
}
