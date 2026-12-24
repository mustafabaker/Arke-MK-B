//! MK-B: DocNano integration (`docnano`, a Python document parser).
//!
//! Keeps the exe light: DocNano is never embedded. It is detected on PATH or in MK-B's tools
//! folder and run as an outside process; when missing, the app installs it on request into
//! `%APPDATA%\Arke\mkb\tools` (a `uv`-managed venv from a pinned commit) and then runs it
//! automatically. The OCR model (~166 MB) is pulled by LiteParse on the first parse.
//!
//! Nothing here touches the network or the disk until the user presses the install or analyze
//! button; a run never leaves the selected file's own folder as working directory.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use rust_i18n::t;

/// The DocNano commit MK-B installs: a fixed version, never `main`'s head.
const DOCNANO_COMMIT: &str = "f7e63412985ec66f0f48b4ab99f2fde903d93e8a";
/// The DocNano source archive at [`DOCNANO_COMMIT`].
const DOCNANO_ZIP_URL: &str =
    "https://github.com/afizs/docnano/archive/f7e63412985ec66f0f48b4ab99f2fde903d93e8a.zip";
/// SHA-256 of [`DOCNANO_ZIP_URL`], checked before unpacking.
const DOCNANO_ZIP_SHA256: &str = "1caecc1ff058cfed315cdad9cf6d7a7fb1fa74085626591199b1904048512d96";
/// `uv` 0.14.0's pinned Windows standalone archive (contains `uv.exe`).
#[cfg(windows)]
const UV_ZIP_URL: &str =
    "https://github.com/astral-sh/uv/releases/download/0.14.0/uv-x86_64-pc-windows-msvc.zip";
/// SHA-256 of [`UV_ZIP_URL`] (matches the upstream `.sha256` file).
#[cfg(windows)]
const UV_ZIP_SHA256: &str = "4599e5fcab7f4eb1c1524c2ead0a95f825971b5d32015cdc22477193b4b7e27f";
/// How long one analysis may take. The first run also pulls the OCR model, so it is generous.
const ANALYZE_TIMEOUT: Duration = Duration::from_secs(20 * 60);
/// The most text kept from one document (the rest is cut with a note).
const OUTPUT_CAP: usize = 100_000;
/// Hidden console for every child process on Windows (the app is a GUI subsystem exe).
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// MK-B's tools folder: `%APPDATA%\Arke\mkb\tools` (or the data folder's equivalent).
pub(crate) fn tools_dir() -> PathBuf {
    arke_mkb::data_dir().join("tools")
}

fn docnano_dir() -> PathBuf {
    tools_dir().join("docnano")
}

fn venv_dir() -> PathBuf {
    docnano_dir().join("venv")
}

fn venv_python() -> PathBuf {
    #[cfg(windows)]
    {
        venv_dir().join("Scripts").join("python.exe")
    }
    #[cfg(not(windows))]
    {
        venv_dir().join("bin").join("python")
    }
}

fn venv_docnano() -> PathBuf {
    #[cfg(windows)]
    {
        venv_dir().join("Scripts").join("docnano.exe")
    }
    #[cfg(not(windows))]
    {
        venv_dir().join("bin").join("docnano")
    }
}

/// The cached answer to "where is DocNano?"; `None` is "not looked yet".
fn exe_cache() -> &'static Mutex<Option<Option<PathBuf>>> {
    static CACHE: OnceLock<Mutex<Option<Option<PathBuf>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

/// Looks for `name` (`name.exe` on Windows) in every `PATH` folder.
fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_docnano() -> Option<PathBuf> {
    let installed = venv_docnano();
    if installed.is_file() {
        return Some(installed);
    }
    find_on_path(&["docnano", "docnano.exe"])
}

/// The DocNano command MK-B runs (the app's own install first, then PATH), if any.
pub(crate) fn docnano_exe() -> Option<PathBuf> {
    let mut cache = exe_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(hit) = cache.as_ref() {
        return hit.clone();
    }
    let found = find_docnano();
    *cache = Some(found.clone());
    found
}

/// Forgets the cached location (after an install).
fn refresh_exe_cache() {
    let mut cache = exe_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *cache = None;
}

/// The output capped at [`OUTPUT_CAP`] bytes, with a translated note when it was cut.
fn cap_text(text: &str) -> String {
    match arke_mkb::docnano_text::cap_prefix(text, OUTPUT_CAP) {
        Some(prefix) => format!(
            "{}{}",
            prefix,
            t!(
                "mkb_docnano.result_capped",
                shown = prefix.len(),
                total = text.len()
            )
        ),
        None => text.to_owned(),
    }
}

/// Runs `program` with `args` and returns its stdout; a failure carries the end of its stderr.
fn run(program: &Path, args: &[&OsStr]) -> Result<String, String> {
    let mut command = std::process::Command::new(program);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().map_err(|err| {
        t!("mkb_docnano.err_run", path = program.display(), err = err).to_string()
    })?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let out = String::from_utf8_lossy(&output.stdout);
        let detail = if err.trim().is_empty() { out } else { err };
        return Err(t!(
            "mkb_docnano.err_command",
            name = program.file_name().map_or_else(
                || t!("mkb_docnano.err_command_name").to_string(),
                |n| n.to_string_lossy().into_owned(),
            ),
            detail = arke_mkb::docnano_text::tail_slice(&detail, 800)
        )
        .to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// SHA-256 of a file, lowercase hex.
fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path)
        .map_err(|err| t!("mkb_docnano.err_read", path = path.display(), err = err).to_string())?;
    Ok(arke_core::format::hex(&Sha256::digest(&bytes)))
}

/// Downloads `url` into `target` through the platform's HTTPS stack and checks its SHA-256
/// before anything unpacks or runs it.
fn download(url: &str, target: &Path, expected_sha256: &str) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            t!("mkb_docnano.err_create", path = parent.display(), err = err).to_string()
        })?;
    }
    let mut file = std::fs::File::create(target).map_err(|err| {
        t!("mkb_docnano.err_write", path = target.display(), err = err).to_string()
    })?;
    crate::platform::http::get_resumed_via(url, &mut file, &mut |_, _| true, None)
        .map_err(|err| t!("mkb_docnano.err_download", url = url, err = err).to_string())?;
    drop(file);
    let actual = sha256_file(target)?;
    if actual != expected_sha256 {
        let _ = std::fs::remove_file(target);
        return Err(t!("mkb_docnano.err_sha256", name = url).to_string());
    }
    Ok(())
}

/// Extracts every file of `zip_path` under `target` (entries that leave it are skipped).
fn extract_zip(zip_path: &Path, target: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|err| {
        t!("mkb_docnano.err_open", path = zip_path.display(), err = err).to_string()
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        t!("mkb_docnano.err_zip", path = zip_path.display(), err = err).to_string()
    })?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|err| {
            t!("mkb_docnano.err_read", path = zip_path.display(), err = err).to_string()
        })?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let out = target.join(relative);
        if entry.is_dir() {
            let _ = std::fs::create_dir_all(&out);
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                t!("mkb_docnano.err_create", path = parent.display(), err = err).to_string()
            })?;
        }
        let mut outfile = std::fs::File::create(&out).map_err(|err| {
            t!("mkb_docnano.err_write", path = out.display(), err = err).to_string()
        })?;
        std::io::copy(&mut entry, &mut outfile).map_err(|err| {
            t!("mkb_docnano.err_extract", path = out.display(), err = err).to_string()
        })?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode));
        }
    }
    Ok(())
}

/// `uv` to use: the one on PATH, MK-B's own download, or a fresh download (Windows).
fn ensure_uv() -> Result<PathBuf, String> {
    if let Some(uv) = find_on_path(&["uv", "uv.exe"]) {
        return Ok(uv);
    }
    let uv_dir = tools_dir().join("uv");
    #[cfg(windows)]
    let uv_exe = uv_dir.join("uv.exe");
    #[cfg(not(windows))]
    let uv_exe = uv_dir.join("uv");
    if uv_exe.is_file() {
        return Ok(uv_exe);
    }
    #[cfg(windows)]
    {
        let zip = tools_dir().join("uv.zip");
        download(UV_ZIP_URL, &zip, UV_ZIP_SHA256)?;
        let extracted = tools_dir().join("uv-extract");
        let _ = std::fs::remove_dir_all(&extracted);
        extract_zip(&zip, &extracted)?;
        std::fs::create_dir_all(&uv_dir).map_err(|err| {
            t!("mkb_docnano.err_create", path = uv_dir.display(), err = err).to_string()
        })?;
        std::fs::copy(extracted.join("uv.exe"), &uv_exe)
            .map_err(|err| t!("mkb_docnano.err_uv_install", err = err).to_string())?;
        let _ = std::fs::remove_file(&zip);
        let _ = std::fs::remove_dir_all(&extracted);
        Ok(uv_exe)
    }
    #[cfg(not(windows))]
    {
        Err(t!("mkb_docnano.err_uv_missing").to_string())
    }
}

/// The DocNano project folder (holds `pyproject.toml`) under `src`.
fn find_project(src: &Path) -> Result<PathBuf, String> {
    let mut stack = vec![src.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if dir.join("pyproject.toml").is_file() {
            return Ok(dir);
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            }
        }
    }
    Err(t!("mkb_docnano.err_project").to_string())
}

/// Installs DocNano into MK-B's tools folder (background thread): `uv` (downloaded if missing),
/// a Python 3.12 venv, then the pinned DocNano commit. Idempotent; a rerun repairs a partial
/// install. Returns the Arabic note shown when it succeeds.
pub(crate) fn install() -> Result<String, String> {
    let base = docnano_dir();
    std::fs::create_dir_all(&base).map_err(|err| {
        t!("mkb_docnano.err_create", path = base.display(), err = err).to_string()
    })?;
    let uv = ensure_uv()?;
    let venv = venv_dir();
    let python = venv_python();
    if !python.is_file() {
        run(
            &uv,
            &[
                OsStr::new("venv"),
                venv.as_os_str(),
                OsStr::new("--python"),
                OsStr::new("3.12"),
            ],
        )?;
    }
    if !python.is_file() {
        return Err(t!("mkb_docnano.err_venv").to_string());
    }
    let zip = base.join("docnano.zip");
    download(DOCNANO_ZIP_URL, &zip, DOCNANO_ZIP_SHA256)?;
    let src = base.join("src");
    let _ = std::fs::remove_dir_all(&src);
    extract_zip(&zip, &src)?;
    let project = find_project(&src)?;
    run(
        &uv,
        &[
            OsStr::new("pip"),
            OsStr::new("install"),
            OsStr::new("--python"),
            python.as_os_str(),
            project.as_os_str(),
        ],
    )?;
    let _ = std::fs::remove_file(&zip);
    let short = &DOCNANO_COMMIT[..8];
    std::fs::write(
        base.join("installed.json"),
        format!(
            "{{\"source\": \"github.com/afizs/docnano\", \"commit\": \"{DOCNANO_COMMIT}\", \"short\": \"{short}\"}}\n"
        ),
    )
    .map_err(|err| t!("mkb_docnano.err_record", err = err).to_string())?;
    refresh_exe_cache();
    if docnano_exe().is_none() {
        return Err(t!("mkb_docnano.err_not_runnable").to_string());
    }
    Ok(t!(
        "mkb_docnano.install_ok",
        short = short,
        dir = venv.display()
    )
    .to_string())
}

/// What an analysis returns.
pub(crate) struct Analyzed {
    /// The document's Markdown/text (capped by [`OUTPUT_CAP`]).
    pub(crate) text: String,
}

/// A `--summary` payload as Markdown: its text, then every recovered table as a real table.
fn render_summary(payload: &serde_json::Value) -> String {
    let mut out = arke_mkb::docnano_text::summary_text(payload)
        .unwrap_or_default()
        .to_owned();
    for (index, table) in arke_mkb::docnano_text::tables_from_summary(payload)
        .iter()
        .enumerate()
    {
        let page = table
            .page
            .map(|page| t!("mkb_docnano.table_page", page = page).to_string())
            .unwrap_or_default();
        out.push_str(&t!("mkb_docnano.table", index = index + 1, page = page));
        let width = table.headers.len().max(1);
        out.push_str(&format!("| {} |\n", table.headers.join(" | ")));
        out.push_str(&format!("|{}|\n", vec![" --- "; width].join("|")));
        for row in &table.rows {
            out.push_str(&format!("| {} |\n", row.join(" | ")));
        }
    }
    out
}

/// Parses one file with DocNano (background thread). Blocking: the caller runs it off the UI
/// thread. Output goes to files, not pipes, so a huge document cannot deadlock the wait.
pub(crate) fn analyze(path: &Path, pages: &str) -> Result<Analyzed, String> {
    let exe = docnano_exe().ok_or_else(|| t!("mkb_docnano.not_installed").to_string())?;
    let base = docnano_dir();
    std::fs::create_dir_all(&base).map_err(|err| {
        t!("mkb_docnano.err_create", path = base.display(), err = err).to_string()
    })?;
    let out_path = base.join("last-run.out");
    let err_path = base.join("last-run.err");
    let out_file = std::fs::File::create(&out_path).map_err(|err| {
        t!(
            "mkb_docnano.err_write",
            path = out_path.display(),
            err = err
        )
        .to_string()
    })?;
    let err_file = std::fs::File::create(&err_path).map_err(|err| {
        t!(
            "mkb_docnano.err_write",
            path = err_path.display(),
            err = err
        )
        .to_string()
    })?;
    let mut command = std::process::Command::new(&exe);
    command
        .arg(path)
        // The structured payload (text plus recovered tables); `-f json` alone prints raw text.
        .arg("--summary")
        // Optional page range (e.g. "1-3" or "1,4,7"); empty means the whole document.
        .args(pages.trim().is_empty().then(Vec::new).unwrap_or_else(|| vec!["--pages", pages.trim()]))
        // A redirected stdout on Windows takes the ANSI code page (cp1252...), and OCR text
        // often holds Arabic or other characters it can't encode (charmap errors): force UTF-8.
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .stdin(std::process::Stdio::null())
        .stdout(out_file)
        .stderr(err_file);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|err| t!("mkb_docnano.err_run_docnano", err = err).to_string())?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() > ANALYZE_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(t!("mkb_docnano.err_timeout").to_string());
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            Err(err) => return Err(t!("mkb_docnano.err_follow", err = err).to_string()),
        }
    };
    let raw = std::fs::read_to_string(&out_path).unwrap_or_default();
    let err = std::fs::read_to_string(&err_path).unwrap_or_default();
    if !status.success() {
        let detail = if err.trim().is_empty() { raw } else { err };
        return Err(t!(
            "mkb_docnano.err_failed",
            detail = arke_mkb::docnano_text::tail_slice(&detail, 800)
        )
        .to_string());
    }
    // `--summary` is JSON: keep the text and append the recovered tables as real Markdown
    // tables (the raw text often loses the cells' order). Not JSON: keep it as it came.
    let text = match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(serde_json::Value::Array(items)) => {
            let joined: Vec<String> = items.iter().map(render_summary).collect();
            let joined = joined.join("\n\n");
            if joined.trim().is_empty() {
                raw
            } else {
                joined
            }
        }
        Ok(value) => {
            let rendered = render_summary(&value);
            if rendered.trim().is_empty() {
                raw
            } else {
                rendered
            }
        }
        Err(_) => raw,
    };
    Ok(Analyzed {
        text: cap_text(&text),
    })
}
