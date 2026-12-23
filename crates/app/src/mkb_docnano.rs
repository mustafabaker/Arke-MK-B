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

/// The DocNano commit MK-B installs: a fixed version, never `main`'s head.
const DOCNANO_COMMIT: &str = "f7e63412985ec66f0f48b4ab99f2fde903d93e8a";
/// The DocNano source archive at [`DOCNANO_COMMIT`].
const DOCNANO_ZIP_URL: &str =
    "https://github.com/afizs/docnano/archive/f7e63412985ec66f0f48b4ab99f2fde903d93e8a.zip";
/// `uv`'s Windows standalone archive (contains `uv.exe`).
#[cfg(windows)]
const UV_ZIP_URL: &str =
    "https://github.com/astral-sh/uv/releases/latest/download/uv-x86_64-pc-windows-msvc.zip";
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

/// The last [`OUTPUT_CAP`] characters of `text`, with a note when it was cut.
fn cap_text(text: &str) -> String {
    if text.len() <= OUTPUT_CAP {
        return text.to_owned();
    }
    let mut end = OUTPUT_CAP;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n\n… (قُصّ الناتج: {} حرفًا من {} )", &text[..end], end, text.len())
}

/// The last 800 characters of a process's output, for an error message.
fn tail(text: &str) -> String {
    let text = text.trim();
    let mut start = text.len().saturating_sub(800);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_owned()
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
    let output = command
        .output()
        .map_err(|err| format!("تعذّر تشغيل {}: {err}", program.display()))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let out = String::from_utf8_lossy(&output.stdout);
        let detail = if err.trim().is_empty() { out } else { err };
        return Err(format!(
            "فشل {}: {}",
            program.file_name().map_or_else(|| "الأمر".to_owned(), |n| n.to_string_lossy().into_owned()),
            tail(&detail)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Downloads `url` into `target` through the platform's HTTPS stack.
fn download(url: &str, target: &Path) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("تعذّر إنشاء {}: {err}", parent.display()))?;
    }
    let mut file = std::fs::File::create(target)
        .map_err(|err| format!("تعذّر كتابة {}: {err}", target.display()))?;
    crate::platform::http::get_resumed_via(url, &mut file, &mut |_, _| true, None)
        .map_err(|err| format!("تعذّر تنزيل {url}: {err}"))
}

/// Extracts every file of `zip_path` under `target` (entries that leave it are skipped).
fn extract_zip(zip_path: &Path, target: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path)
        .map_err(|err| format!("تعذّر فتح {}: {err}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|err| format!("ملف مضغوط تالف {}: {err}", zip_path.display()))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|err| format!("تعذّر قراءة {}: {err}", zip_path.display()))?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let out = target.join(relative);
        if entry.is_dir() {
            let _ = std::fs::create_dir_all(&out);
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("تعذّر إنشاء {}: {err}", parent.display()))?;
        }
        let mut outfile = std::fs::File::create(&out)
            .map_err(|err| format!("تعذّر كتابة {}: {err}", out.display()))?;
        std::io::copy(&mut entry, &mut outfile)
            .map_err(|err| format!("تعذّر فك {}: {err}", out.display()))?;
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
        download(UV_ZIP_URL, &zip)?;
        let extracted = tools_dir().join("uv-extract");
        let _ = std::fs::remove_dir_all(&extracted);
        extract_zip(&zip, &extracted)?;
        std::fs::create_dir_all(&uv_dir)
            .map_err(|err| format!("تعذّر إنشاء {}: {err}", uv_dir.display()))?;
        std::fs::copy(extracted.join("uv.exe"), &uv_exe)
            .map_err(|err| format!("تعذّر تثبيت uv: {err}"))?;
        let _ = std::fs::remove_file(&zip);
        let _ = std::fs::remove_dir_all(&extracted);
        Ok(uv_exe)
    }
    #[cfg(not(windows))]
    {
        Err("uv غير موجود: ثبّته أولًا (curl -LsSf https://astral.sh/uv/install.sh | sh)".to_owned())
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
    Err("لم يُعثر على مشروع DocNano في الأرشيف".to_owned())
}

/// Installs DocNano into MK-B's tools folder (background thread): `uv` (downloaded if missing),
/// a Python 3.12 venv, then the pinned DocNano commit. Idempotent; a rerun repairs a partial
/// install. Returns the Arabic note shown when it succeeds.
pub(crate) fn install() -> Result<String, String> {
    let base = docnano_dir();
    std::fs::create_dir_all(&base).map_err(|err| format!("تعذّر إنشاء {}: {err}", base.display()))?;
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
        return Err("تعذّر إنشاء بيئة Python لـ DocNano".to_owned());
    }
    let zip = base.join("docnano.zip");
    download(DOCNANO_ZIP_URL, &zip)?;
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
    .map_err(|err| format!("تعذّر تسجيل التثبيت: {err}"))?;
    refresh_exe_cache();
    if docnano_exe().is_none() {
        return Err("اكتمل التثبيت لكن docnano غير قابل للتشغيل".to_owned());
    }
    Ok(format!(
        "تم تثبيت DocNano ({short}) في {}.\nأول تحليل ينزّل نموذج OCR (~166 MB) تلقائيًا من LiteParse، ثم يعمل محليًا.",
        venv.display()
    ))
}

/// What an analysis returns.
pub(crate) struct Analyzed {
    /// The document's Markdown/text (capped by [`OUTPUT_CAP`]).
    pub(crate) text: String,
}

/// One table cell as Markdown: pipes escaped, newlines flattened.
fn table_cell(value: &serde_json::Value) -> String {
    let text = value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned);
    text.replace('|', "\\|")
        .replace(['\n', '\r'], " ")
        .trim()
        .to_owned()
}

/// A `--summary` payload as Markdown: its text, then every recovered table as a real table.
fn summary_text(payload: &serde_json::Value) -> String {
    let mut out = String::new();
    if let Some(text) = payload.get("text").and_then(|value| value.as_str()) {
        out.push_str(text);
    }
    let Some(tables) = payload.get("tables").and_then(|value| value.as_array()) else {
        return out;
    };
    for (index, table) in tables.iter().enumerate() {
        let headers: Vec<String> = table
            .get("headers")
            .and_then(|value| value.as_array())
            .map(|cells| cells.iter().map(table_cell).collect())
            .unwrap_or_default();
        let rows: Vec<Vec<String>> = table
            .get("rows")
            .and_then(|value| value.as_array())
            .map(|rows| {
                rows.iter()
                    .map(|row| {
                        row.as_array()
                            .map(|cells| cells.iter().map(table_cell).collect())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default();
        if headers.is_empty() && rows.is_empty() {
            continue;
        }
        let width = headers
            .len()
            .max(rows.iter().map(Vec::len).max().unwrap_or(0))
            .max(1);
        let page = table
            .get("page")
            .and_then(serde_json::Value::as_u64)
            .map(|page| format!(" (صفحة {page})"))
            .unwrap_or_default();
        out.push_str(&format!("\n\n### جدول {}{page}\n\n", index + 1));
        let mut header = headers;
        header.resize(width, String::new());
        out.push_str(&format!("| {} |\n", header.join(" | ")));
        out.push_str(&format!("|{}|\n", vec![" --- "; width].join("|")));
        for row in rows {
            let mut row = row;
            row.resize(width, String::new());
            out.push_str(&format!("| {} |\n", row.join(" | ")));
        }
    }
    out
}

/// Parses one file with DocNano (background thread). Blocking: the caller runs it off the UI
/// thread. Output goes to files, not pipes, so a huge document cannot deadlock the wait.
pub(crate) fn analyze(path: &Path) -> Result<Analyzed, String> {
    let exe = docnano_exe().ok_or_else(|| {
        "DocNano غير مثبت: اضغط «تثبيت DocNano» في لوحة المحادثة أولًا".to_owned()
    })?;
    let base = docnano_dir();
    std::fs::create_dir_all(&base).map_err(|err| format!("تعذّر إنشاء {}: {err}", base.display()))?;
    let out_path = base.join("last-run.out");
    let err_path = base.join("last-run.err");
    let out_file = std::fs::File::create(&out_path)
        .map_err(|err| format!("تعذّر كتابة {}: {err}", out_path.display()))?;
    let err_file = std::fs::File::create(&err_path)
        .map_err(|err| format!("تعذّر كتابة {}: {err}", err_path.display()))?;
    let mut command = std::process::Command::new(&exe);
    command
        .arg(path)
        // The structured payload (text plus recovered tables); `-f json` alone prints raw text.
        .arg("--summary")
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
        .map_err(|err| format!("تعذّر تشغيل DocNano: {err}"))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() > ANALYZE_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("انتهت مهلة التحليل (20 دقيقة)".to_owned());
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            Err(err) => return Err(format!("تعذّر متابعة DocNano: {err}")),
        }
    };
    let raw = std::fs::read_to_string(&out_path).unwrap_or_default();
    let err = std::fs::read_to_string(&err_path).unwrap_or_default();
    if !status.success() {
        let detail = if err.trim().is_empty() { raw } else { err };
        return Err(format!("فشل DocNano: {}", tail(&detail)));
    }
    // `--summary` is JSON: keep the text and append the recovered tables as real Markdown
    // tables (the raw text often loses the cells' order). Not JSON: keep it as it came.
    let text = match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(serde_json::Value::Array(items)) => {
            let joined: Vec<String> = items.iter().map(summary_text).collect();
            let joined = joined.join("\n\n");
            if joined.trim().is_empty() { raw } else { joined }
        }
        Ok(value) => {
            let rendered = summary_text(&value);
            if rendered.trim().is_empty() { raw } else { rendered }
        }
        Err(_) => raw,
    };
    Ok(Analyzed {
        text: cap_text(&text),
    })
}
