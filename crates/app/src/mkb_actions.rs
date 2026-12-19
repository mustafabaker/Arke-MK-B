//! MK-B: actions this build adds over upstream Arke. Kept in one file so upstream changes merge
//! cleanly.

use std::path::{Path, PathBuf};
use std::process::Command;

use gpui::{Context, Window};

use crate::workspace::{OpenInOpenCode, SaveSearch, Workspace};

/// Creates the MK-B data folder (`%APPDATA%\Arke\mkb`) where the JSON stores live.
pub(crate) fn init() {
    let _ = std::fs::create_dir_all(arke_mkb::data_dir());
}

impl Workspace {
    /// Command palette: open the active folder in OpenCode (`opencode-cli.exe <folder>` in a
    /// Windows Terminal window; a plain console window when Windows Terminal isn't there).
    pub(crate) fn open_in_opencode(
        &mut self,
        _: &OpenInOpenCode,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dir) = self.active_view().read(cx).current_path().map(Path::to_path_buf) else {
            return;
        };
        if let Err(err) = launch_opencode(&dir) {
            log::warn!("open in OpenCode failed: {err}");
        }
    }

    /// Command palette: remember the active pane's filter/search text as a saved search, so the
    /// Ctrl+T palette lists it and runs it again in one selection. The name is the query text.
    pub(crate) fn save_search(
        &mut self,
        _: &SaveSearch,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.active_view().clone();
        let (query, scope) = {
            let explorer = view.read(cx);
            (explorer.current_search_query(), explorer.current_search_scope())
        };
        if query.is_empty() {
            return;
        }
        let mut store = arke_mkb::saved::SavedSearches::load();
        if store.add(&query, &query, scope) && store.save().is_ok() {
            log::info!("MK-B: saved search {query:?} ({scope})");
        }
    }
}

/// Path of OpenCode's CLI: the desktop app's bundled `opencode-cli.exe` under this account's
/// `%LOCALAPPDATA%`, or `opencode-cli.exe` on PATH when it isn't there.
fn opencode_cli() -> PathBuf {
    let bundled = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|base| {
            base.join("Programs")
                .join("ai.opencode.desktop")
                .join("opencode-cli.exe")
        })
        .filter(|path| path.exists());
    bundled.unwrap_or_else(|| PathBuf::from("opencode-cli.exe"))
}

/// Opens `dir` in OpenCode: `wt.exe -d <dir> opencode-cli.exe <dir>`, falling back to the CLI
/// directly (its own console window) when Windows Terminal can't be started.
fn launch_opencode(dir: &Path) -> std::io::Result<()> {
    let cli = opencode_cli();
    // `;` separates commands in a Windows Terminal command line and must be escaped.
    let escaped = dir.to_string_lossy().replace(';', "\\;");
    let wt = Command::new("wt.exe")
        .arg("-d")
        .arg(&escaped)
        .arg(&cli)
        .arg(&escaped)
        .spawn();
    match wt {
        Ok(_) => Ok(()),
        Err(_) => Command::new(&cli)
            .arg(dir)
            .current_dir(dir)
            .spawn()
            .map(|_| ()),
    }
}
