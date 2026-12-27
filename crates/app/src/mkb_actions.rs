//! MK-B: actions this build adds over upstream Arke. Kept in one file so upstream changes merge
//! cleanly.
//!
//! - Command palette: open the active folder in OpenCode, save the current search, share the
//!   active folder over the local network (HTTP, port 53318; the same command stops it).
//! - Background: the rules watcher carries out `rules_plan` on new files (move / tag / notify).

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{Context, Window};

use arke_mkb::rules::{RuleAction, RuleRun, RuleStore};
use arke_mkb::rules_plan::plan;
use arke_mkb::share::{SHARE_PORT, new_token, share_url};
use arke_mkb::share_routes::{
    DownloadError, Route, ShareEntry, content_disposition, html_index, resolve_download, route,
};
use arke_mkb::tags::TagStore;

use crate::workspace::{
    AiSuggestRenames, AiSuggestTags, AiSummarize, CopyFileNames, CopyFileNamesNoExt, CopyFileTable,
    CopyShareLink, OpenInOpenCode, SaveSearch, ShareFolder, SpeedTest, UndoRuleMove, Workspace,
};

/// Colours given to new tags in turn (`#rrggbb`).
const TAG_COLORS: [&str; 8] = [
    "#f5a623", "#4a9eff", "#3ecf8e", "#e5484d", "#a78bfa", "#f472b6", "#14b8a6", "#f97316",
];

/// Creates the MK-B data folder (`%APPDATA%\Arke\mkb`) where the JSON stores live.
pub(crate) fn init() {
    let _ = std::fs::create_dir_all(arke_mkb::data_dir());
    arke_mkb::store::set_load_reporter(report_store_problem);
}

/// Called by `arke_mkb` when a data file is corrupt: shows the error in the window once per
/// distinct message, so a bad file doesn't flood the notice area on every load.
fn report_store_problem(message: &str) {
    static SEEN: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    let first = SEEN
        .get_or_init(|| Mutex::new(BTreeSet::new()))
        .lock()
        .map(|mut seen| seen.insert(message.to_owned()))
        .unwrap_or(false);
    if first {
        log::warn!("MK-B: data file problem: {message}");
        crate::api_host::post_notice(
            true,
            rust_i18n::t!("mkb_act.data_read_error", message = message).to_string(),
        );
    }
}

/// Starts the background workers only the GUI process should run (the rules watcher); call once,
/// just before the UI starts (not for `--api` / CLI runs).
pub(crate) fn start_watchers() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("mkb-rules".to_owned())
        .spawn(watch_rules);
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
        let Some(dir) = self
            .active_view()
            .read(cx)
            .current_path()
            .map(Path::to_path_buf)
        else {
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
            (
                explorer.current_search_query(),
                explorer.current_search_scope(),
            )
        };
        if query.is_empty() {
            return;
        }
        let saved = arke_mkb::store::with_write_lock(|| {
            let mut store = arke_mkb::saved::SavedSearches::load();
            store.add(&query, &query, scope) && store.save().is_ok()
        });
        if saved {
            log::info!("MK-B: saved search {query:?} ({scope})");
        }
    }

    /// Command palette: share the active folder over the local network (`http://<ip>:53318/s/<token>/`),
    /// or stop sharing when it is already shared. The link is copied to the clipboard and shown.
    pub(crate) fn share_folder(
        &mut self,
        _: &ShareFolder,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dir) = self
            .active_view()
            .read(cx)
            .current_path()
            .map(Path::to_path_buf)
        else {
            return;
        };
        match toggle_share(&dir) {
            ShareResult::Started(url) => {
                let copied = copy_text(cx, &url);
                let text = if copied {
                    rust_i18n::t!("mkb_act.share_enabled_link", url = url).to_string()
                } else {
                    rust_i18n::t!("mkb_act.share_enabled", url = url).to_string()
                };
                let url_for_action = url.clone();
                let label = if copied {
                    rust_i18n::t!("mkb_act.copy_link_again")
                } else {
                    rust_i18n::t!("mkb_act.copy_link_btn")
                };
                self.show_notice_with_action(
                    text.clone(),
                    false,
                    crate::explorer::NoticeAction {
                        text,
                        label: gpui::SharedString::from(label),
                        run: std::rc::Rc::new(move |cx: &mut gpui::App| {
                            let _ = copy_text(cx, &url_for_action);
                        }),
                    },
                    cx,
                );
            }
            ShareResult::Stopped => {
                self.show_notice(
                    rust_i18n::t!("mkb_act.share_stopped").to_string(),
                    false,
                    cx,
                );
            }
            ShareResult::Failed(err) => self.show_notice(err, true, cx),
        }
    }

    /// Command palette: copies the running share's link to the clipboard again (`Ctrl+Alt+C`).
    pub(crate) fn copy_share_link(
        &mut self,
        _: &CopyShareLink,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(url) = current_share_url() else {
            self.show_notice(rust_i18n::t!("mkb_act.no_share").to_string(), true, cx);
            return;
        };
        if copy_text(cx, &url) {
            self.show_notice(
                rust_i18n::t!("mkb_act.copy_link", url = url).to_string(),
                false,
                cx,
            );
        } else {
            self.show_notice(
                rust_i18n::t!("mkb_act.copy_link_failed", url = url).to_string(),
                true,
                cx,
            );
        }
    }

    /// Command palette: copies the shown names (selection, or all when nothing is selected)
    /// in shown order, one per line.
    pub(crate) fn copy_file_names(
        &mut self,
        _: &CopyFileNames,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.active_view().clone();
        view.update(cx, |e, _cx| e.copy_file_names(false));
    }

    /// Command palette: copies the shown names without their extensions.
    pub(crate) fn copy_file_names_no_ext(
        &mut self,
        _: &CopyFileNamesNoExt,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.active_view().clone();
        view.update(cx, |e, _cx| e.copy_file_names(true));
    }

    /// Command palette: copies the listing as a tab-separated table (pastes into spreadsheet
    /// columns).
    pub(crate) fn copy_file_table(
        &mut self,
        _: &CopyFileTable,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.active_view().clone();
        view.update(cx, |e, _cx| e.copy_file_table());
    }

    /// Command palette: undo the last file move a rule made: the file goes back to its original
    /// path and that run is marked `undone` in `rules.json`.
    pub(crate) fn undo_rule_move(
        &mut self,
        _: &UndoRuleMove,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = arke_mkb::store::with_write_lock(|| {
            let mut store = RuleStore::load();
            let result = arke_mkb::rules_undo::undo_last_move(&mut store);
            if result.is_ok()
                && let Err(err) = store.save()
            {
                return Err(rust_i18n::t!("mkb_act.undo_failed", err = err).to_string());
            }
            result
        });
        match result {
            Ok(message) => self.show_notice(message, false, cx),
            Err(err) => self.show_notice(err, true, cx),
        }
    }

    /// Measures how long listing the active folder takes and shows the result as a notice.
    pub(crate) fn speed_test(
        &mut self,
        _: &SpeedTest,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self
            .active_view()
            .read(cx)
            .current_path()
            .map(PathBuf::from)
        else {
            return;
        };
        std::thread::spawn(move || {
            let started = Instant::now();
            let count = std::fs::read_dir(&path).map(|dir| dir.count()).unwrap_or(0);
            let millis = started.elapsed().as_millis();
            crate::api_host::post_speed_test_result(
                path.to_string_lossy().into_owned(),
                count,
                millis,
            );
        });
    }

    /// Displays one speed test result in the notice area.
    pub(crate) fn show_speed_test_result(
        &mut self,
        path: String,
        count: usize,
        millis: u128,
        cx: &mut Context<Self>,
    ) {
        use arke_mkb::speed::{SpeedVerdict, speed_verdict};
        let verdict = match speed_verdict(count, millis) {
            SpeedVerdict::Fast => rust_i18n::t!("mkb_speed.fast"),
            SpeedVerdict::Moderate => rust_i18n::t!("mkb_speed.moderate"),
            SpeedVerdict::Slow => rust_i18n::t!("mkb_speed.slow"),
        };
        let text = rust_i18n::t!(
            "mkb_speed.result",
            path = path,
            count = count,
            ms = millis,
            verdict = verdict
        )
        .to_string();
        self.show_notice(text, false, cx);
    }

    /// Cloud AI: cloud AI summary of the active folder (names only, background thread).
    pub(crate) fn ai_summarize(
        &mut self,
        _: &AiSummarize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.active_view().clone();
        view.update(cx, |explorer, _| explorer.ai_summarize_folder());
    }

    /// Command palette: cloud AI tag suggestions for the selected items (as a notice).
    pub(crate) fn ai_suggest_tags(
        &mut self,
        _: &AiSuggestTags,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.active_view().clone();
        view.update(cx, |explorer, _| explorer.ai_suggest_tags());
    }

    /// Command palette: cloud AI cleaner-name suggestions for the selected files (as a notice).
    pub(crate) fn ai_suggest_renames(
        &mut self,
        _: &AiSuggestRenames,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.active_view().clone();
        view.update(cx, |explorer, _| explorer.ai_suggest_renames());
    }
}

// ── Cloud AI (OpenAI-compatible chat completions) ───────────────────────────────────────────────

/// DPAPI: the AI key is kept encrypted for the Windows user account (the same protection
/// Credential Manager uses). A plaintext `ai_key.txt` is encrypted in place on first read.
#[cfg(windows)]
mod key_protect {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::PCWSTR;

    /// Marker at the start of an encrypted `ai_key.txt`.
    pub(super) const MAGIC: &[u8] = b"DPAPI1\0";

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(data.len()).unwrap_or(0),
            pbData: data.as_ptr().cast_mut(),
        }
    }

    /// Encrypts `plain` for the current Windows user; `None` when Windows refuses.
    pub(super) fn protect(plain: &str) -> Option<Vec<u8>> {
        let input = blob(plain.as_bytes());
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: `input` points at `plain` for the call; `out` is a blob the system fills and
        // frees with LocalFree below.
        let ok = unsafe { CryptProtectData(&input, PCWSTR::null(), None, None, None, 0, &mut out) };
        if ok.is_err() || out.pbData.is_null() {
            return None;
        }
        // SAFETY: the system returned `out.cbData` bytes at `out.pbData`.
        let data = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
        // SAFETY: `out.pbData` came from CryptProtectData and is freed once here.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        }
        Some(data)
    }

    /// Decrypts bytes made by [`protect`]; `None` when they aren't for this user.
    pub(super) fn unprotect(data: &[u8]) -> Option<String> {
        let input = blob(data);
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: `input` points at `data` for the call; `out` is freed below.
        let ok = unsafe { CryptUnprotectData(&input, None, None, None, None, 0, &mut out) };
        if ok.is_err() || out.pbData.is_null() {
            return None;
        }
        // SAFETY: the system returned `out.cbData` bytes at `out.pbData`.
        let plain = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
        // SAFETY: `out.pbData` came from CryptUnprotectData and is freed once here.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        }
        String::from_utf8(plain).ok()
    }
}

/// The cloud-AI key from `ai_key.txt`. On Windows a plaintext file is encrypted with DPAPI (for
/// this user) and rewritten the first time, then read back decrypted.
fn ai_key() -> String {
    let path = arke_mkb::data_dir().join("ai_key.txt");
    let Ok(raw) = std::fs::read(&path) else {
        return String::new();
    };
    #[cfg(windows)]
    {
        if let Some(enc) = raw.strip_prefix(key_protect::MAGIC) {
            return key_protect::unprotect(enc)
                .map(|key| key.trim().to_owned())
                .unwrap_or_default();
        }
        let key = String::from_utf8_lossy(&raw).trim().to_owned();
        if !key.is_empty()
            && let Some(enc) = key_protect::protect(&key)
        {
            let mut file = Vec::with_capacity(key_protect::MAGIC.len() + enc.len());
            file.extend_from_slice(key_protect::MAGIC);
            file.extend_from_slice(&enc);
            if let Err(err) = std::fs::write(&path, file) {
                log::warn!("MK-B: could not encrypt ai_key.txt: {err}");
            } else {
                log::info!("MK-B: ai_key.txt encrypted for this Windows user (DPAPI)");
            }
        }
        return key;
    }
    #[cfg(not(windows))]
    {
        String::from_utf8_lossy(&raw).trim().to_owned()
    }
}

/// Writes `key` to `ai_key.txt`: DPAPI-encrypted on Windows, plain text elsewhere (the format
/// [`ai_key`] reads back). The key itself is never logged.
fn write_key_file(path: &Path, key: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    #[cfg(windows)]
    {
        let Some(enc) = key_protect::protect(key) else {
            return Err(rust_i18n::t!("mkb_act.dpapi_failed").to_string());
        };
        let mut file = Vec::with_capacity(key_protect::MAGIC.len() + enc.len());
        file.extend_from_slice(key_protect::MAGIC);
        file.extend_from_slice(&enc);
        std::fs::write(path, file).map_err(|err| err.to_string())?;
    }
    #[cfg(not(windows))]
    {
        std::fs::write(path, format!("{key}\n")).map_err(|err| err.to_string())?;
    }
    Ok(())
}

/// Saves a cloud-AI API key from the settings page (encrypted at rest on Windows).
pub(crate) fn set_ai_key(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err(rust_i18n::t!("mkb_act.ai_test.key_empty").to_string());
    }
    if key.contains(['\n', '\r']) {
        return Err(rust_i18n::t!("mkb_act.ai_test.key_multiline").to_string());
    }
    write_key_file(&arke_mkb::data_dir().join("ai_key.txt"), key)?;
    log::info!("MK-B: AI key saved");
    Ok(())
}

/// Removes the saved cloud-AI API key.
pub(crate) fn clear_ai_key() -> Result<(), String> {
    match std::fs::remove_file(arke_mkb::data_dir().join("ai_key.txt")) {
        Ok(()) => {
            log::info!("MK-B: AI key removed");
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.to_string()),
    }
}

/// Whether an AI key is saved (without reading it into the UI).
pub(crate) fn ai_key_is_set() -> bool {
    let Ok(raw) = std::fs::read(arke_mkb::data_dir().join("ai_key.txt")) else {
        return false;
    };
    #[cfg(windows)]
    {
        if let Some(enc) = raw.strip_prefix(key_protect::MAGIC) {
            return key_protect::unprotect(enc).is_some_and(|key| !key.trim().is_empty());
        }
    }
    !String::from_utf8_lossy(&raw).trim().is_empty()
}

/// Fetches the provider's model list (`GET /models`): the settings page offers these ids so a
/// mistyped model name never reaches the chat call. Works keyless where the provider allows
/// it (OpenCode Go does); a saved key is sent when there is one. Blocking: worker thread.
pub(crate) fn fetch_ai_models() -> Result<Vec<String>, String> {
    let cfg = arke_mkb::ai::AiConfig::load();
    let endpoint = cfg.models_endpoint();
    if !arke_mkb::ai::AiConfig::url_is_allowed(&endpoint) {
        return Err(rust_i18n::t!("mkb_act.endpoint_disallowed", endpoint = endpoint).to_string());
    }
    let key = ai_key();
    let session_id = arke_mkb::ai::claimed_session_id();
    let mut pairs: Vec<(String, String)> = Vec::new();
    if !key.is_empty() {
        pairs.push(("Authorization".to_owned(), format!("Bearer {key}")));
    }
    if arke_mkb::ai::needs_session_header(cfg.provider, &endpoint) {
        pairs.push(("x-opencode-session".to_owned(), session_id));
    }
    let lines: Vec<String> = pairs.iter().map(|(n, v)| format!("{n}: {v}")).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let text = crate::platform::http::get_text(&endpoint, &refs).map_err(|err| match err {
        crate::platform::http::HttpError::Status(code) => {
            rust_i18n::t!("mkb_act.provider_models_http", code = code).to_string()
        }
        other => other.to_string(),
    })?;
    let json: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| rust_i18n::t!("mkb_act.unexpected_models").to_string())?;
    let ids = arke_mkb::ai::parse_model_ids(&json);
    if ids.is_empty() {
        return Err(rust_i18n::t!("mkb_act.no_models").to_string());
    }
    Ok(ids)
}

/// The settings page's connection test, step by step, so a failure says where it stopped:
/// config complete, endpoint allowed, key saved, models list answers, tiny chat answers.
/// Blocking: worker thread.
pub(crate) fn ai_test_detailed() -> Result<String, String> {
    let cfg = arke_mkb::ai::AiConfig::load();
    if !cfg.enabled {
        return Err(rust_i18n::t!("mkb_act.ai_test.step1_disabled").to_string());
    }
    if cfg.model.trim().is_empty() {
        return Err(rust_i18n::t!("mkb_act.ai_test.step1_empty_model").to_string());
    }
    if !arke_mkb::ai::AiConfig::url_is_allowed(&cfg.chat_endpoint()) {
        return Err(rust_i18n::t!(
            "mkb_act.endpoint_disallowed2",
            endpoint = cfg.effective_base_url()
        )
        .to_string());
    }
    if ai_key().is_empty() {
        return Err(rust_i18n::t!("mkb_act.ai_test.step2_no_key").to_string());
    }
    let note = match fetch_ai_models() {
        Ok(ids) => {
            let mut note = rust_i18n::t!("mkb_act.ai_step3_ok", count = ids.len()).to_string();
            if !ids.iter().any(|id| id == cfg.model.trim()) {
                note += &rust_i18n::t!("mkb_act.model_not_in_list", model = cfg.model.trim())
                    .to_string();
            }
            note
        }
        Err(err) => {
            return Err(rust_i18n::t!("mkb_act.step3_failed", err = err).to_string());
        }
    };
    let prompt = rust_i18n::t!("mkb_act.ai_system_prompt").to_string();
    match ai_chat(&prompt, "ok") {
        Ok(answer) => {
            let short: String = answer.split_whitespace().collect::<Vec<_>>().join(" ");
            let short: String = short.chars().take(80).collect();
            Ok(rust_i18n::t!("mkb_act.ai_step4_ok", note = note, short = short).to_string())
        }
        Err(err) => Err(rust_i18n::t!("mkb_act.ai_step4_fail", note = note, err = err).to_string()),
    }
}

/// Sends one chat request to the configured cloud AI (`%APPDATA%\Arke\mkb\ai.json` for provider,
/// endpoint and model; `ai_key.txt` next to it for the API key) and returns the assistant's text
/// or an Arabic error. Blocking: call from a worker thread.
pub(crate) fn ai_chat(system: &str, user: &str) -> Result<String, String> {
    ai_chat_parts(system, serde_json::json!([{"type": "text", "text": user}]))
}

/// [`ai_chat`] with a full content array (text and image parts from attachments).
/// Blocking: call from a worker thread.
pub(crate) fn ai_chat_parts(system: &str, content: serde_json::Value) -> Result<String, String> {
    let cfg = arke_mkb::ai::AiConfig::load();
    if !cfg.is_ready() {
        return Err(rust_i18n::t!("mkb_act.ai_not_ready").to_string());
    }
    if !arke_mkb::ai::AiConfig::url_is_allowed(&cfg.chat_endpoint()) {
        return Err(rust_i18n::t!("mkb_act.ai_endpoint_must_https").to_string());
    }
    let key = ai_key();
    if key.is_empty() {
        return Err(rust_i18n::t!("mkb_act.ai_key_missing").to_string());
    }
    let body = arke_mkb::ai::chat_request_parts(&cfg.model, system, content).to_string();
    let session_id = arke_mkb::ai::claimed_session_id();
    let headers = arke_mkb::ai::request_headers_for(
        cfg.provider,
        &cfg.chat_endpoint(),
        &key,
        Some(&session_id),
    );
    let (status, text) = http_post_json(&cfg.chat_endpoint(), &headers, &body)?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|_| {
        rust_i18n::t!(
            "mkb_act.unexpected_http",
            status = status,
            clip = clip(&text)
        )
        .to_string()
    })?;
    if !(200..300).contains(&status) {
        let detail = arke_mkb::ai::extract_error(&json).unwrap_or_else(|| clip(&text));
        return Err(
            rust_i18n::t!("mkb_act.provider_http", status = status, detail = detail).to_string(),
        );
    }
    arke_mkb::ai::extract_text(&json)
        .ok_or_else(|| rust_i18n::t!("mkb_act.empty_response").to_string())
}

/// First 300 characters of `text`, for error notices.
fn clip(text: &str) -> String {
    text.chars().take(300).collect()
}

/// POSTs `body` (UTF-8 JSON) to `url` with `headers` through WinHTTP and returns the status code
/// and the response body as text. A response body over 2 MiB is cut.
fn http_post_json(
    url: &str,
    headers: &[(String, String)],
    body: &str,
) -> Result<(u32, String), String> {
    let lines: Vec<String> = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}"))
        .collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    // One retry on a timeout: a model thinking past the first timeout must not lose the answer.
    for attempt in 0..2 {
        match crate::platform::http::post_text(url, &lines, body, 2 * 1024 * 1024) {
            Ok(done) => return Ok(done),
            Err(err) => {
                let text = err.to_string();
                if is_timeout_text(&text) && attempt == 0 {
                    std::thread::sleep(Duration::from_millis(800));
                    continue;
                }
                return Err(if is_timeout_text(&text) {
                    rust_i18n::t!("mkb_act.timeout_12002").to_string()
                } else {
                    text
                });
            }
        }
    }
    unreachable!("the loop returns on the first or second attempt")
}

/// Whether an HTTP error text is a timeout (WinHTTP 12002 words it "timed out (12002)").
fn is_timeout_text(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("12002") || lower.contains("timed out") || lower.contains("timeout")
}

/// Largest attachment read whole (images go as base64; bigger ones are noted, not sent).
const MAX_ATTACH_BYTES: u64 = 8 * 1024 * 1024;
/// Characters of extracted text sent per attachment.
const MAX_ATTACH_CHARS: usize = 12_000;

/// Builds the content parts for a chat send: the user's text first, then one part per
/// attachment (image as `image_url`, documents and text files as extracted text, anything
/// else as a name-and-size note). Blocking IO: call from a worker thread.
/// Downscales an image above 1600 px or 2 MB to JPEG at most 1600 px (white background).
/// Returns `None` for small images, so their original format and bytes are kept.
fn shrink_image(bytes: &[u8]) -> Option<(Vec<u8>, &'static str)> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = (img.width(), img.height());
    if bytes.len() <= 2 * 1024 * 1024 && w <= 1600 && h <= 1600 {
        return None;
    }
    let (nw, nh) = arke_mkb::docnano_text::image_downscale_dimensions(w, h, 1600);
    if (nw, nh) == (w, h) {
        return None;
    }
    let resized = img.resize(nw, nh, image::imageops::FilterType::Triangle);
    let mut canvas = image::RgbaImage::from_pixel(nw, nh, image::Rgba([255, 255, 255, 255]));
    image::imageops::overlay(&mut canvas, &resized.to_rgba8(), 0, 0);
    let rgb = image::DynamicImage::ImageRgba8(canvas).to_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(rgb)
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .ok()?;
    Some((out.into_inner(), "image/jpeg"))
}

pub(crate) fn prepare_chat_parts(
    user_text: &str,
    attachments: &[std::path::PathBuf],
) -> Vec<serde_json::Value> {
    let mut parts = vec![serde_json::json!({"type": "text", "text": user_text})];
    for path in attachments {
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let note = |text: String| serde_json::json!({"type": "text", "text": text});
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" => {
                let mime = match ext.as_str() {
                    "jpg" | "jpeg" => "image/jpeg",
                    "gif" => "image/gif",
                    "webp" => "image/webp",
                    _ => "image/png",
                };
                match std::fs::read(path) {
                    Ok(bytes) if (bytes.len() as u64) <= MAX_ATTACH_BYTES => {
                        // Shrink large images before upload: less memory and network, same view.
                        let (data, sent_mime) = shrink_image(&bytes).unwrap_or((bytes, mime));
                        parts.push(serde_json::json!({
                            "type": "image_url",
                            "image_url": {"url": format!("data:{sent_mime};base64,{}", arke_mkb::ai::base64_encode(&data))},
                        }));
                    }
                    Ok(_) => parts.push(note(
                        rust_i18n::t!("mkb_act.attach_large", name = name).to_string(),
                    )),
                    Err(_) => parts.push(note(
                        rust_i18n::t!("mkb_act.attach_unreadable", name = name).to_string(),
                    )),
                }
            }
            "pdf" => {
                let text = extract_pdf_text(path);
                parts.push(note(if text.trim().is_empty() {
                    rust_i18n::t!("mkb_act.attach_pdf", name = name).to_string()
                } else {
                    format!(
                        "{}\n{}",
                        rust_i18n::t!("mkb_act.attach_pdf", name = name),
                        truncate_chars(&text, MAX_ATTACH_CHARS)
                    )
                }));
            }
            "docx" => {
                let text = extract_docx_text(path);
                parts.push(note(if text.trim().is_empty() {
                    rust_i18n::t!("mkb_act.attach_docx", name = name).to_string()
                } else {
                    format!(
                        "{}\n{}",
                        rust_i18n::t!("mkb_act.attach_docx", name = name),
                        truncate_chars(&text, MAX_ATTACH_CHARS)
                    )
                }));
            }
            "xlsx" => {
                let text = extract_xlsx_text(path);
                parts.push(note(if text.trim().is_empty() {
                    rust_i18n::t!("mkb_act.attach_excel", name = name).to_string()
                } else {
                    format!(
                        "{}\n{}",
                        rust_i18n::t!("mkb_act.attach_excel", name = name),
                        truncate_chars(&text, MAX_ATTACH_CHARS)
                    )
                }));
            }
            "pptx" => {
                let text = extract_pptx_text(path);
                parts.push(note(if text.trim().is_empty() {
                    rust_i18n::t!("mkb_act.attach_pptx", name = name).to_string()
                } else {
                    format!(
                        "{}\n{}",
                        rust_i18n::t!("mkb_act.attach_pptx", name = name),
                        truncate_chars(&text, MAX_ATTACH_CHARS)
                    )
                }));
            }
            _ => {
                // Text-like files (and anything that decodes as text without NULs).
                match std::fs::read(path) {
                    Ok(bytes)
                        if (bytes.len() as u64) <= MAX_ATTACH_BYTES
                            && !bytes[..bytes.len().min(4096)].contains(&0) =>
                    {
                        let text = String::from_utf8_lossy(&bytes).into_owned();
                        parts.push(note(format!(
                            "{}\n{}",
                            rust_i18n::t!("mkb_act.attach_text", name = name),
                            truncate_chars(&text, MAX_ATTACH_CHARS)
                        )));
                    }
                    Ok(bytes) => parts.push(note(format!(
                        "{} ({} bytes, not read)",
                        rust_i18n::t!("mkb_act.attach_unreadable", name = name),
                        bytes.len()
                    ))),
                    Err(_) => parts.push(note(
                        rust_i18n::t!("mkb_act.attach_unreadable", name = name).to_string(),
                    )),
                }
            }
        }
    }
    parts
}

/// Text of a document extracted with MK-B's own readers, for the DocNano panel: Office files
/// and plain text go here because DocNano needs LibreOffice for Office files (which MK-B's
/// readers don't). `None` means DocNano should handle it: PDFs, images and old binary Office
/// formats.
pub(crate) fn extract_document_text(path: &Path) -> Option<String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(
        ext.as_str(),
        "pdf"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "bmp"
            | "ico"
            | "tif"
            | "tiff"
            | "doc"
            | "xls"
            | "ppt"
    ) {
        return None;
    }
    let text = match ext.as_str() {
        "docx" => extract_docx_text(path),
        "xlsx" => extract_xlsx_text(path),
        "pptx" => extract_pptx_text(path),
        _ => {
            let bytes = std::fs::read(path).ok()?;
            if bytes[..bytes.len().min(4096)].contains(&0) {
                return None;
            }
            String::from_utf8_lossy(&bytes).into_owned()
        }
    };
    Some(text)
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// PDF text lines via the same extractor the search uses, capped at the attachment limit.
fn extract_pdf_text(path: &Path) -> String {
    let Ok(file) = std::fs::File::open(path) else {
        return String::new();
    };
    let mut out = String::new();
    let _ = arke_core::pdf_text::search_text(file, &mut || false, &mut |line: &str| {
        out.push_str(line);
        out.push('\n');
        (out.chars().count() > MAX_ATTACH_CHARS).then_some(())
    });
    out
}

/// Word text: paragraph, heading, list and table blocks joined in order.
fn extract_docx_text(path: &Path) -> String {
    let Ok(file) = std::fs::File::open(path) else {
        return String::new();
    };
    let Ok(doc) = arke_core::office::read_document(file) else {
        return String::new();
    };
    let mut out = String::new();
    for block in &doc.blocks {
        match block {
            arke_core::office::Block::Heading { level, spans } => {
                out.push_str(&"#".repeat(usize::from(*level)));
                out.push(' ');
                out.push_str(&spans_text(spans));
                out.push('\n');
            }
            arke_core::office::Block::Paragraph(spans) => {
                out.push_str(&spans_text(spans));
                out.push('\n');
            }
            arke_core::office::Block::ListItem { spans, .. } => {
                out.push_str(spans_text(spans).trim());
                out.push('\n');
            }
            arke_core::office::Block::Table(rows) => {
                for row in rows {
                    out.push_str(&row.join(" | "));
                    out.push('\n');
                }
            }
            arke_core::office::Block::PageBreak | arke_core::office::Block::Image => {}
        }
        if out.chars().count() > MAX_ATTACH_CHARS {
            break;
        }
    }
    out
}

fn spans_text(spans: &[arke_core::office::Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

/// First sheet of a workbook as tab-separated rows (capped), prefixed by its sheet name.
fn extract_xlsx_text(path: &Path) -> String {
    let Ok(file) = std::fs::File::open(path) else {
        return String::new();
    };
    let Ok(book) = arke_core::office::read_workbook(file, 0) else {
        return String::new();
    };
    let mut out = String::new();
    if let Some(name) = book.names.get(book.index) {
        out.push_str(&rust_i18n::t!("mkb_act.sheet", name = name).to_string());
    }
    for row in book.sheet.rows.iter().take(60) {
        let cells: Vec<String> = row
            .iter()
            .take(12)
            .map(|c| c.text.replace(['\t', '\n', '\r'], " "))
            .collect();
        out.push_str(&cells.join("\t"));
        out.push('\n');
        if out.chars().count() > MAX_ATTACH_CHARS {
            break;
        }
    }
    out
}

/// Presentation text: slide titles and lines in show order.
fn extract_pptx_text(path: &Path) -> String {
    let Ok(file) = std::fs::File::open(path) else {
        return String::new();
    };
    let Ok(deck) = arke_core::office::read_presentation(file) else {
        return String::new();
    };
    let mut out = String::new();
    for (ix, slide) in deck.slides.iter().enumerate() {
        out.push_str(
            &rust_i18n::t!("mkb_act.slide", index = ix + 1, title = slide.title).to_string(),
        );
        for (_, line) in &slide.lines {
            out.push_str(line.trim());
            out.push('\n');
        }
        if out.chars().count() > MAX_ATTACH_CHARS {
            break;
        }
    }
    out
}

/// Executes one approved chat action inside `folder` (relative paths are confined there).
/// Blocking IO: call from a worker thread.
pub(crate) fn execute_ai_action(
    folder: &Path,
    action: &arke_mkb::ai_prompts::AiAction,
) -> Result<String, String> {
    use arke_mkb::ai_prompts::AiAction;
    match action {
        AiAction::Mkdir { path } => {
            let dest = confined_join(folder, path)?;
            std::fs::create_dir_all(&dest).map_err(|err| {
                rust_i18n::t!("mkb_act.mkdir_failed", path = path, err = err).to_string()
            })?;
            Ok(rust_i18n::t!("mkb_act.mkdir_ok", path = path).to_string())
        }
        AiAction::Move { from, to } | AiAction::Rename { from, to } => {
            let source = confined_join(folder, from)?;
            let dest = confined_join(folder, to)?;
            if !source.exists() {
                return Err(rust_i18n::t!("mkb_act.src_missing", from = from).to_string());
            }
            if dest.exists() {
                return Err(rust_i18n::t!("mkb_act.dest_exists", to = to).to_string());
            }
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|err| {
                    rust_i18n::t!("mkb_act.dest_mkdir_failed", err = err).to_string()
                })?;
            }
            if std::fs::rename(&source, &dest).is_ok() {
                return Ok(rust_i18n::t!("mkb_act.moved", from = from, to = to).to_string());
            }
            // Another volume: copy then remove; a failed copy leaves neither behind.
            match (std::fs::copy(&source, &dest), std::fs::remove_file(&source)) {
                (Ok(_), Ok(())) => {
                    Ok(rust_i18n::t!("mkb_act.moved", from = from, to = to).to_string())
                }
                _ => {
                    let _ = std::fs::remove_file(&dest);
                    Err(rust_i18n::t!("mkb_act.move_failed").to_string())
                }
            }
        }
    }
}

/// Joins a model-suggested relative path onto `folder`, refusing anything that leaves it:
/// `..` components are rejected outright, and the deepest existing ancestor must canonicalize
/// inside the canonical folder.
fn confined_join(folder: &Path, rel: &str) -> Result<PathBuf, String> {
    use std::path::Component;
    let rel_path = std::path::Path::new(rel);
    if rel_path.is_absolute()
        || rel_path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(rust_i18n::t!("mkb_act.path_outside", rel = rel).to_string());
    }
    let joined = folder.join(rel_path);
    let base = folder
        .canonicalize()
        .map_err(|err| rust_i18n::t!("mkb_act.read_folder_failed", err = err).to_string())?;
    let mut ancestor = joined.parent().unwrap_or(&joined).to_path_buf();
    loop {
        match ancestor.canonicalize() {
            Ok(real) => {
                if !real.starts_with(&base) {
                    return Err(rust_i18n::t!("mkb_act.path_outside", rel = rel).to_string());
                }
                break;
            }
            Err(_) => {
                if !ancestor.pop() {
                    return Err(rust_i18n::t!("mkb_act.path_outside", rel = rel).to_string());
                }
            }
        }
    }
    Ok(joined)
}

// ── Open in OpenCode ────────────────────────────────────────────────────────────────────────────

/// Path of OpenCode's CLI: the desktop app's bundled `opencode-cli.exe` under this account's
/// `%LOCALAPPDATA%`, or `opencode-cli.exe` on PATH when it isn't there.
#[cfg(windows)]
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

/// OpenCode's CLI on Linux: `opencode-cli` or `opencode` on PATH, else the bare `opencode`.
#[cfg(not(windows))]
fn opencode_cli() -> PathBuf {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            for name in ["opencode-cli", "opencode"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
    }
    PathBuf::from("opencode")
}

/// Opens `dir` in OpenCode: `wt.exe -d <dir> opencode-cli.exe <dir>`, falling back to the CLI
/// directly (its own console window) when Windows Terminal can't be started.
#[cfg(windows)]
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

/// Opens `dir` in OpenCode on Linux: a terminal emulator (`$TERMINAL`, `x-terminal-emulator`,
/// or a common one) runs the CLI in `dir`; without one the CLI runs detached.
#[cfg(not(windows))]
fn launch_opencode(dir: &Path) -> std::io::Result<()> {
    use std::process::Stdio;

    let cli = opencode_cli();
    let mut terminals: Vec<std::ffi::OsString> = Vec::new();
    if let Some(term) = std::env::var_os("TERMINAL").filter(|t| !t.is_empty()) {
        terminals.push(term);
    }
    for name in [
        "x-terminal-emulator",
        "konsole",
        "gnome-terminal",
        "alacritty",
        "kitty",
        "foot",
    ] {
        terminals.push(name.into());
    }
    for term in terminals {
        if Command::new(&term)
            .arg("-e")
            .arg(&cli)
            .arg(dir)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }
    Command::new(&cli)
        .arg(dir)
        .current_dir(dir)
        .spawn()
        .map(|_| ())
}

/// Copies `text` to the clipboard and checks the clipboard really got it (retrying: another
/// program can hold the clipboard for a moment). Returns whether the text is on the clipboard.
fn copy_text(cx: &mut gpui::App, text: &str) -> bool {
    let item = gpui::ClipboardItem::new_string(text.to_owned());
    for attempt in 0..6 {
        cx.write_to_clipboard(item.clone());
        if cx
            .read_from_clipboard()
            .and_then(|clip| clip.text())
            .as_deref()
            == Some(text)
        {
            return true;
        }
        if attempt < 5 {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    false
}

/// The URL (with its secret token) of the share running right now, if any.
fn current_share_url() -> Option<String> {
    share_slot()
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|active| active.url.clone()))
}

// ── Local share (HTTP, port 53318) ──────────────────────────────────────────────────────────────

/// The folder being shared right now, if any.
struct ActiveShare {
    dir: PathBuf,
    url: String,
    stop: Arc<AtomicBool>,
    /// Set when the share stopped itself (no client for half an hour), so the
    /// next command starts a fresh share instead of just stopping again.
    expired: Arc<AtomicBool>,
}

/// A share that sees no request for this long stops itself.
const SHARE_IDLE_LIMIT: Duration = Duration::from_secs(30 * 60);
/// Most clients served at once; extra connections are dropped.
const SHARE_MAX_CLIENTS: usize = 16;

fn share_slot() -> &'static Mutex<Option<ActiveShare>> {
    static SHARE: OnceLock<Mutex<Option<ActiveShare>>> = OnceLock::new();
    SHARE.get_or_init(|| Mutex::new(None))
}

/// What one `share_folder` command did, for the message shown in the window.
enum ShareResult {
    Started(String),
    Stopped,
    Failed(String),
}

/// Stops the current share (that is `Stopped` when it was the same folder); otherwise starts
/// sharing `dir`, or fails with an Arabic message when the port can't be opened.
fn toggle_share(dir: &Path) -> ShareResult {
    let mut guard = share_slot()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(active) = guard.take() {
        active.stop.store(true, Ordering::SeqCst);
        log::info!("MK-B: share stopped: {}", active.url);
        if active.dir == dir && !active.expired.load(Ordering::SeqCst) {
            return ShareResult::Stopped;
        }
    }
    let listener = match TcpListener::bind(("0.0.0.0", SHARE_PORT)) {
        Ok(listener) => listener,
        Err(err) => {
            log::warn!("MK-B: cannot share (port {SHARE_PORT}): {err}");
            return ShareResult::Failed(
                rust_i18n::t!("mkb_act.share_port_failed", err = err).to_string(),
            );
        }
    };
    let _ = listener.set_nonblocking(true);
    let stop = Arc::new(AtomicBool::new(false));
    let expired = Arc::new(AtomicBool::new(false));
    let last_request = Arc::new(Mutex::new(Instant::now()));
    let clients = Arc::new(AtomicUsize::new(0));
    let serving_dir = dir.to_path_buf();
    let serving_token = new_token();
    let ip = local_ip().map_or_else(|| "127.0.0.1".to_owned(), |ip| ip.to_string());
    let url = share_url(&ip, &serving_token);
    log::info!("MK-B: sharing {} at {url}", dir.display());
    let serving_stop = Arc::clone(&stop);
    let serving_expired = Arc::clone(&expired);
    let serving_last = Arc::clone(&last_request);
    let serving_clients = Arc::clone(&clients);
    let serving_url = url.clone();
    let _ = std::thread::Builder::new()
        .name("mkb-share".to_owned())
        .spawn(move || {
            while !serving_stop.load(Ordering::SeqCst) {
                let idle = serving_last
                    .lock()
                    .map(|t| t.elapsed() >= SHARE_IDLE_LIMIT)
                    .unwrap_or(false);
                if idle {
                    serving_expired.store(true, Ordering::SeqCst);
                    serving_stop.store(true, Ordering::SeqCst);
                    log::info!(
                        "MK-B: share stopped after {} minutes without requests: {serving_url}",
                        SHARE_IDLE_LIMIT.as_secs() / 60
                    );
                    break;
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        if serving_clients.load(Ordering::SeqCst) >= SHARE_MAX_CLIENTS {
                            continue;
                        }
                        serving_clients.fetch_add(1, Ordering::SeqCst);
                        if let Ok(mut t) = serving_last.lock() {
                            *t = Instant::now();
                        }
                        let dir = serving_dir.clone();
                        let token = serving_token.clone();
                        let last = Arc::clone(&serving_last);
                        let clients = Arc::clone(&serving_clients);
                        let _ = std::thread::Builder::new()
                            .name("mkb-share-conn".to_owned())
                            .spawn(move || {
                                let _ = serve_client(stream, &dir, &token);
                                if let Ok(mut t) = last.lock() {
                                    *t = Instant::now();
                                }
                                clients.fetch_sub(1, Ordering::SeqCst);
                            });
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(120));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(300)),
                }
            }
        });
    let shown = url.clone();
    *guard = Some(ActiveShare {
        dir: dir.to_path_buf(),
        url,
        stop,
        expired,
    });
    ShareResult::Started(shown)
}

/// This machine's address on the network the default route goes out through (no packet is sent).
fn local_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    socket.local_addr().ok().map(|addr| addr.ip())
}

/// One request on the share: reads the request line, routes it with `share_routes` and answers.
fn serve_client(mut stream: TcpStream, dir: &Path, token: &str) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let mut buffer = [0_u8; 8192];
    let read = stream.read(&mut buffer)?;
    let request = String::from_utf8_lossy(&buffer[..read]);
    let mut parts = request.lines().next().unwrap_or("").split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");
    let head = method == "HEAD";
    match route(method, target, token) {
        Route::List => {
            let mut entries = Vec::new();
            if let Ok(listing) = std::fs::read_dir(dir) {
                for item in listing.flatten() {
                    let meta = item.metadata().ok();
                    entries.push(ShareEntry {
                        name: item.file_name().to_string_lossy().into_owned(),
                        is_dir: meta.as_ref().is_some_and(std::fs::Metadata::is_dir),
                        size: meta.map_or(0, |m| m.len()),
                    });
                }
            }
            entries.sort_by(|a, b| {
                b.is_dir
                    .cmp(&a.is_dir)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
            let title = dir
                .file_name()
                .map_or_else(|| "MK-B".to_owned(), |n| n.to_string_lossy().into_owned());
            let page = html_index(&entries, &title);
            write_page(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                "",
                page.as_bytes(),
                head,
            )
        }
        Route::Download(name) => {
            let path = match resolve_download(dir, &name) {
                Ok(path) => path,
                Err(DownloadError::Forbidden) => {
                    return write_page(
                        &mut stream,
                        "403 Forbidden",
                        "text/plain; charset=utf-8",
                        "",
                        b"Forbidden",
                        head,
                    );
                }
                Err(DownloadError::NotFound) => {
                    return write_page(
                        &mut stream,
                        "404 Not Found",
                        "text/plain; charset=utf-8",
                        "",
                        b"Not found",
                        head,
                    );
                }
            };
            let Ok(meta) = std::fs::metadata(&path) else {
                return write_page(
                    &mut stream,
                    "404 Not Found",
                    "text/plain; charset=utf-8",
                    "",
                    b"Not found",
                    head,
                );
            };
            let disposition = format!("Content-Disposition: {}\r\n", content_disposition(&name));
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n{disposition}Connection: close\r\n\r\n",
                meta.len()
            );
            stream.write_all(header.as_bytes())?;
            if !head {
                let mut file = std::fs::File::open(&path)?;
                std::io::copy(&mut file, &mut stream)?;
            }
            stream.flush()
        }
        Route::Forbidden => write_page(
            &mut stream,
            "403 Forbidden",
            "text/plain; charset=utf-8",
            "",
            b"Forbidden",
            head,
        ),
        Route::NotFound => write_page(
            &mut stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            "",
            b"Not found",
            head,
        ),
    }
}

/// Writes a complete small HTTP response with `Connection: close` (no body for HEAD).
fn write_page(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    extra: &str,
    body: &[u8],
    head: bool,
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    if !head {
        stream.write_all(body)?;
    }
    stream.flush()
}

// ── Rules watcher ───────────────────────────────────────────────────────────────────────────────

/// Every 12 s: reloads `rules.json` and, for each enabled rule's folder, plans what new files
/// need (`rules_plan::plan`) and carries it out: move, tag, or a log line for notify. Files that
/// were already in a folder when the watcher first saw it are left alone.
fn watch_rules() {
    let mut handled: BTreeSet<PathBuf> = BTreeSet::new();
    let mut known_folders: BTreeSet<String> = BTreeSet::new();
    let mut warned_unconfirmed = false;
    let mut warned_unreadable: Option<String> = None;
    loop {
        std::thread::sleep(Duration::from_secs(12));
        let rules_path = arke_mkb::data_dir().join(RuleStore::FILE_NAME);
        let mut store = match arke_mkb::store::load_json_checked::<RuleStore>(&rules_path) {
            Ok(store) => {
                warned_unreadable = None;
                store
            }
            Err(err) => {
                if warned_unreadable.as_deref() != Some(err.as_str()) {
                    log::warn!("MK-B: rules.json unreadable: {err}");
                    crate::api_host::post_notice(
                        true,
                        rust_i18n::t!("mkb_act.rules_read_error", err = err).to_string(),
                    );
                    warned_unreadable = Some(err);
                }
                continue;
            }
        };
        if !store.rules.iter().any(|rule| rule.enabled) {
            continue;
        }
        if !store.confirmed {
            if !warned_unconfirmed {
                warned_unconfirmed = true;
                log::warn!(
                    "MK-B: rules are not confirmed; add \"confirmed\": true to rules.json to run them"
                );
                crate::api_host::post_notice(
                    false,
                    rust_i18n::t!("mkb_act.rules_disabled").to_string(),
                );
            }
            continue;
        }
        warned_unconfirmed = false;
        let mut dirty = false;
        for folder in rule_folders(&store) {
            let folder_key = folder.to_string_lossy().to_lowercase();
            let Ok(listing) = std::fs::read_dir(&folder) else {
                continue;
            };
            let mut entries: Vec<(String, u64)> = Vec::new();
            for item in listing.flatten() {
                let Ok(meta) = item.metadata() else {
                    continue;
                };
                if meta.is_file() {
                    entries.push((item.file_name().to_string_lossy().into_owned(), meta.len()));
                }
            }
            if known_folders.insert(folder_key) {
                // First sight of this folder: what is already there stays as it is.
                for (name, _) in &entries {
                    handled.insert(folder.join(name));
                }
                continue;
            }
            let existing = destination_paths(&store);
            let planned = plan(&store, &folder, &entries, &handled, &existing);
            if planned.is_empty() {
                continue;
            }
            for action in planned {
                let status = carry_out(&action.action, &action.source, action.target.as_deref());
                store.log_run(RuleRun {
                    rule: action.rule.clone(),
                    path: action.source.to_string_lossy().into_owned(),
                    action: action_text(&action.action),
                    status: status.to_owned(),
                    at: unix_now(),
                    target: action
                        .target
                        .as_ref()
                        .map(|path| path.to_string_lossy().into_owned()),
                });
                dirty = true;
                // A failed move or tag is retried on the next tick; only a run
                // that finished (done, skipped or notified) is marked handled.
                if status != "failed" {
                    handled.insert(action.source);
                    if let Some(target) = &action.target {
                        handled.insert(target.clone());
                    }
                }
            }
        }
        if dirty && let Err(err) = store.save() {
            log::warn!("MK-B: saving rules failed: {err}");
        }
    }
}

/// The folders watched by enabled rules, once each (case-insensitive), in rule order.
fn rule_folders(store: &RuleStore) -> Vec<PathBuf> {
    let mut seen = BTreeSet::new();
    let mut folders = Vec::new();
    for rule in store.rules.iter().filter(|rule| rule.enabled) {
        let folder = PathBuf::from(rule.folder.trim());
        if rule.folder.trim().is_empty() || !seen.insert(folder.to_string_lossy().to_lowercase()) {
            continue;
        }
        folders.push(folder);
    }
    folders
}

/// Lower-cased full paths of what is already in every MoveTo destination (so a move never
/// overwrites an existing file).
fn destination_paths(store: &RuleStore) -> BTreeSet<String> {
    let mut existing = BTreeSet::new();
    for rule in &store.rules {
        if let RuleAction::MoveTo(dest) = &rule.action {
            if let Ok(listing) = std::fs::read_dir(dest.trim()) {
                for item in listing.flatten() {
                    existing.insert(item.path().to_string_lossy().to_lowercase());
                }
            }
        }
    }
    existing
}

/// Carries out one planned action; returns the run's status word (`done`, `skipped`, `failed`,
/// `notified`).
fn carry_out(action: &RuleAction, source: &Path, target: Option<&Path>) -> &'static str {
    match action {
        RuleAction::MoveTo(_) => {
            let Some(target) = target else {
                return "skipped";
            };
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::rename(source, target).is_ok() {
                return "done";
            }
            // Another volume: copy then remove the source; a failed copy leaves neither behind.
            match (std::fs::copy(source, target), std::fs::remove_file(source)) {
                (Ok(_), Ok(())) => "done",
                _ => {
                    let _ = std::fs::remove_file(target);
                    "failed"
                }
            }
        }
        RuleAction::Tag(tag) => {
            let tag = tag.trim();
            if tag.is_empty() {
                return "skipped";
            }
            let written = arke_mkb::store::with_write_lock(|| {
                let mut tags = TagStore::load();
                if !tags.tags.iter().any(|t| t.name.eq_ignore_ascii_case(tag)) {
                    let _ = tags.create(tag, TAG_COLORS[tags.tags.len() % TAG_COLORS.len()]);
                }
                tags.assign(&source.to_string_lossy(), tag) && tags.save().is_ok()
            });
            if written { "done" } else { "skipped" }
        }
        RuleAction::Notify => {
            log::info!("MK-B rule: {}", source.display());
            let name = source.file_name().map_or_else(
                || source.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            crate::api_host::post_notice(
                false,
                rust_i18n::t!("mkb_act.new_file", name = name).to_string(),
            );
            "notified"
        }
    }
}

/// Short Arabic label of an action for the run log.
fn action_text(action: &RuleAction) -> String {
    match action {
        RuleAction::MoveTo(dest) => {
            rust_i18n::t!("mkb_act.rule_move", dest = dest.trim()).to_string()
        }
        RuleAction::Tag(tag) => rust_i18n::t!("mkb_act.rule_tag", tag = tag.trim()).to_string(),
        RuleAction::Notify => rust_i18n::t!("mkb_act.notice").to_string(),
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}
