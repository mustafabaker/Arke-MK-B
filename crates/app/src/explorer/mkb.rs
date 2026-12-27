//! MK-B: saved searches in a pane. A saved search is a query text and a scope
//! (`folder`/`subfolders`/`tabs`/`pc`, [`arke_mkb::saved`]): running it types the query in the
//! filter/search box and switches the box to that scope.

use gpui::{Context, Window};

use super::scope::Scope;
use super::{AppEvent, Explorer};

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
        let assigned = arke_mkb::store::with_write_lock(|| {
            let mut store = arke_mkb::tags::TagStore::load();
            if !store.tags.iter().any(|t| t.name.eq_ignore_ascii_case(tag))
                && !store.create(tag, TAG_COLORS[store.tags.len() % TAG_COLORS.len()])
            {
                return false;
            }
            for (path, _) in &targets {
                store.assign(&path.to_string_lossy(), tag);
            }
            if let Err(err) = store.save() {
                log::warn!("MK-B: saving tags failed: {err}");
            }
            true
        });
        if assigned { targets.len() } else { 0 }
    }

    /// Takes `tag` off every item selected in this pane; returns how many lost it.
    pub(crate) fn unassign_tag_from_selection(&mut self, tag: &str) -> usize {
        let tag = tag.trim().trim_start_matches('#').trim();
        let targets = self.menu_targets();
        if tag.is_empty() || targets.is_empty() {
            return 0;
        }
        arke_mkb::store::with_write_lock(|| {
            let mut store = arke_mkb::tags::TagStore::load();
            let mut removed = 0;
            for (path, _) in &targets {
                if store.unassign(&path.to_string_lossy(), tag) {
                    removed += 1;
                }
            }
            if removed > 0
                && let Err(err) = store.save()
            {
                log::warn!("MK-B: saving tags failed: {err}");
            }
            removed
        })
    }

    /// Cloud AI: asks for a short summary of this folder from its name and file names only (no
    /// file contents); the answer comes back as a notice. Runs on a background thread.
    pub(crate) fn ai_summarize_folder(&mut self) {
        let Some(dir) = self.current_path().map(std::path::Path::to_path_buf) else {
            return;
        };
        let mut names: Vec<String> = Vec::new();
        if let Ok(listing) = std::fs::read_dir(&dir) {
            for item in listing.flatten() {
                names.push(item.file_name().to_string_lossy().into_owned());
                if names.len() >= 250 {
                    break;
                }
            }
        }
        let folder_name = dir.file_name().map_or_else(
            || dir.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let (system, user) =
                arke_mkb::ai_prompts::summarize_folder_messages(&folder_name, &names, 200);
            let event = match crate::mkb_actions::ai_chat(&system, &user) {
                Ok(answer) => AppEvent::Notice(Ok(rust_i18n::t!(
                    "mkb_act.ai_summary",
                    folder = folder_name,
                    answer = answer
                )
                .to_string())),
                Err(err) => {
                    AppEvent::Notice(Err(rust_i18n::t!("mkb_act.ai_error", err = err).to_string()))
                }
            };
            let _ = tx.send(event);
        });
    }

    /// Cloud AI: asks for tag suggestions for the selected items (names only) and shows them as
    /// a notice; nothing is tagged without the user running `#tag` in the palette.
    pub(crate) fn ai_suggest_tags(&mut self) {
        let names: Vec<String> = self
            .menu_targets()
            .iter()
            .filter_map(|(path, _)| path.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        if names.is_empty() {
            return;
        }
        let existing: Vec<String> = arke_mkb::tags::TagStore::load()
            .tags
            .into_iter()
            .map(|tag| tag.name)
            .collect();
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let (system, user) = arke_mkb::ai_prompts::suggest_tags_messages(&names, &existing);
            let event = match crate::mkb_actions::ai_chat(&system, &user) {
                Ok(answer) => {
                    let tags = arke_mkb::ai_prompts::parse_tag_suggestions(&answer);
                    if tags.is_empty() {
                        AppEvent::Notice(Err(rust_i18n::t!("mkb_act.ai_tags_fail").to_string()))
                    } else {
                        let list: Vec<String> = tags.iter().map(|tag| format!("#{tag}")).collect();
                        AppEvent::Notice(Ok(rust_i18n::t!(
                            "mkb_act.ai_tags_ok",
                            list = list.join("  ")
                        )
                        .to_string()))
                    }
                }
                Err(err) => {
                    AppEvent::Notice(Err(rust_i18n::t!("mkb_act.ai_error", err = err).to_string()))
                }
            };
            let _ = tx.send(event);
        });
    }

    /// Cloud AI: asks for cleaner names for the selected files (names only) and shows the
    /// suggestions as a notice; nothing is renamed without the user.
    pub(crate) fn ai_suggest_renames(&mut self) {
        let names: Vec<String> = self
            .menu_targets()
            .iter()
            .filter(|(_, is_dir)| !*is_dir)
            .filter_map(|(path, _)| path.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        if names.is_empty() {
            return;
        }
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let (system, user) = arke_mkb::ai_prompts::suggest_renames_messages(&names);
            let event = match crate::mkb_actions::ai_chat(&system, &user) {
                Ok(answer) => {
                    let pairs = arke_mkb::ai_prompts::parse_rename_suggestions(&answer);
                    if pairs.is_empty() {
                        AppEvent::Notice(Err(rust_i18n::t!("mkb_act.ai_renames_fail").to_string()))
                    } else {
                        let lines: Vec<String> = pairs
                            .iter()
                            .take(6)
                            .map(|(from, to)| format!("{from} ← {to}"))
                            .collect();
                        AppEvent::Notice(Ok(rust_i18n::t!(
                            "mkb_act.ai_renames_ok",
                            list = lines.join("   ·   ")
                        )
                        .to_string()))
                    }
                }
                Err(err) => {
                    AppEvent::Notice(Err(rust_i18n::t!("mkb_act.ai_error", err = err).to_string()))
                }
            };
            let _ = tx.send(event);
        });
    }

    /// Copies the names of the selected items (or of everything shown when nothing is
    /// selected), in the order they are shown, to the clipboard: one name per line, ready to
    /// paste into a spreadsheet or a document without the browser round-trip.
    pub(crate) fn copy_file_names(&self, without_extension: bool) {
        let rows = self.listing_name_rows();
        if rows.is_empty() {
            let _ = self.events_tx.send(AppEvent::Notice(Err(rust_i18n::t!(
                "mkb_act.copy_names_empty"
            )
            .to_string())));
            return;
        }
        let text = if without_extension {
            arke_mkb::names::names_without_extension(&rows)
        } else {
            arke_mkb::names::names_text(&rows)
        };
        let count = rows.len();
        let notice = if count == 1 {
            rust_i18n::t!("mkb_act.copy_names_one").to_string()
        } else {
            rust_i18n::t!("mkb_act.copy_names_many", count = count).to_string()
        };
        self.copy_listing_text(text, notice);
    }

    /// Copies the listing as a tab-separated table (Name, Size, Type, Modified, Path) that
    /// pastes into spreadsheet columns in one go. Selection and order as in
    /// [`copy_file_names`](Self::copy_file_names).
    pub(crate) fn copy_file_table(&self) {
        let rows = self.listing_name_rows();
        if rows.is_empty() {
            let _ = self.events_tx.send(AppEvent::Notice(Err(rust_i18n::t!(
                "mkb_act.copy_table_empty"
            )
            .to_string())));
            return;
        }
        let text = arke_mkb::names::table_tsv(&rows);
        let count = rows.len();
        let notice = if count == 1 {
            rust_i18n::t!("mkb_act.copy_table_one").to_string()
        } else {
            rust_i18n::t!("mkb_act.copy_table_many", count = count).to_string()
        };
        self.copy_listing_text(text, notice);
    }

    /// The rows [`copy_file_names`](Self::copy_file_names) copies: the selection when there is
    /// one (a search's hits included), otherwise everything the pane shows, in shown order.
    fn listing_name_rows(&self) -> Vec<arke_mkb::names::NameRow> {
        if self.search.mode {
            return self
                .menu_targets()
                .iter()
                .map(|(path, is_dir)| {
                    let meta = std::fs::metadata(path).ok();
                    arke_mkb::names::NameRow {
                        name: path.file_name().map_or_else(
                            || path.to_string_lossy().into_owned(),
                            |n| n.to_string_lossy().into_owned(),
                        ),
                        is_dir: *is_dir,
                        is_link: false,
                        size: meta.as_ref().map_or(0, std::fs::Metadata::len),
                        modified: meta
                            .and_then(|m| m.modified().ok())
                            .map(|t| self.date_text(Some(t), true).to_string())
                            .unwrap_or_default(),
                        path: path.to_string_lossy().into_owned(),
                    }
                })
                .collect();
        }
        let (Some(model), Some(view)) = (self.model.as_ref(), self.view()) else {
            return Vec::new();
        };
        let has_selection = !self.selection.is_empty();
        view.iter()
            .filter(|e| !has_selection || self.selection.contains(&e.name))
            .map(|e| {
                let (is_dir, is_link) = match e.kind {
                    arke_core::EntryKind::Dir => (true, false),
                    arke_core::EntryKind::File => (false, false),
                    arke_core::EntryKind::Link { .. } => (false, true),
                };
                arke_mkb::names::NameRow {
                    name: e.name.to_string(),
                    is_dir,
                    is_link,
                    size: e.size,
                    modified: e
                        .modified
                        .map(|t| self.date_text(Some(t), true).to_string())
                        .unwrap_or_default(),
                    path: model.path.join(&*e.name).to_string_lossy().into_owned(),
                }
            })
            .collect()
    }

    /// Puts `text` on the clipboard on a worker thread and reports `notice` (like
    /// `copy_paths` in the context menu).
    fn copy_listing_text(&self, text: String, notice: String) {
        let shell = std::sync::Arc::clone(&self.services.shell);
        let tx = self.events_tx.clone();
        crate::platform::spawn_thread("copy-names", move || {
            let result = shell
                .set_clipboard_text(&text)
                .map(|()| notice)
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::Notice(result));
        });
    }

    /// The selected items' paths (what the chat panel attaches on "attach selected").
    pub(crate) fn selected_paths(&self) -> Vec<std::path::PathBuf> {
        self.menu_targets()
            .into_iter()
            .map(|(path, _)| path)
            .collect()
    }

    /// What the AI chat panel sends as context: the folder's display name, the shown names
    /// (capped at 200) and the selected names (capped at 100), in shown order.
    pub(crate) fn ai_chat_context(&self) -> (String, Vec<String>, Vec<String>) {
        let folder = self
            .current_path()
            .map(|p| {
                p.file_name().map_or_else(
                    || p.to_string_lossy().into_owned(),
                    |n| n.to_string_lossy().into_owned(),
                )
            })
            .unwrap_or_default();
        if self.search.mode {
            let names: Vec<String> = self
                .menu_targets()
                .iter()
                .map(|(path, _)| {
                    path.file_name().map_or_else(
                        || path.to_string_lossy().into_owned(),
                        |n| n.to_string_lossy().into_owned(),
                    )
                })
                .collect();
            return (folder, names.clone(), names);
        }
        let Some(view) = self.view() else {
            return (folder, Vec::new(), Vec::new());
        };
        let has_selection = !self.selection.is_empty();
        let mut names = Vec::new();
        let mut selected = Vec::new();
        for entry in view.iter() {
            if names.len() < 200 {
                names.push(entry.name.to_string());
            }
            if has_selection && self.selection.contains(&entry.name) && selected.len() < 100 {
                selected.push(entry.name.to_string());
            }
        }
        (folder, names, selected)
    }

    /// Counts for the chat panel's context line: folder display name, shown count, selected
    /// count (no name lists built).
    pub(crate) fn ai_chat_header(&self) -> (String, usize, usize) {
        let folder = self
            .current_path()
            .map(|p| {
                p.file_name().map_or_else(
                    || p.to_string_lossy().into_owned(),
                    |n| n.to_string_lossy().into_owned(),
                )
            })
            .unwrap_or_default();
        if self.search.mode {
            let count = self.menu_targets().len();
            return (folder, count, count);
        }
        let Some(view) = self.view() else {
            return (folder, 0, 0);
        };
        let has_selection = !self.selection.is_empty();
        let selected = if has_selection {
            view.iter()
                .filter(|e| self.selection.contains(&e.name))
                .count()
        } else {
            0
        };
        (folder, view.len(), selected)
    }
}

/// Colours given to new tags in turn (`#rrggbb`).
const TAG_COLORS: [&str; 8] = [
    "#f5a623", "#4a9eff", "#3ecf8e", "#e5484d", "#a78bfa", "#f472b6", "#14b8a6", "#f97316",
];
