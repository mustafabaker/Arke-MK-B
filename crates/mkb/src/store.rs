//! Where MK-B keeps its files and how they are read and written: one JSON file per feature,
//! written whole to a temporary file first so a crash never leaves half a file.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Serializes writers inside this process (the UI thread and the rules watcher can both save the
/// same file). Hold it across a load-change-save sequence with [`with_write_lock`] when the write
/// depends on what was read.
static WRITE_LOCK: Mutex<()> = Mutex::new(());
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Told about every corrupt data file `load_json` falls back from (the app installs a reporter
/// that shows it in the window once).
static LOAD_REPORTER: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

/// Installs the function `load_json` calls with the error text when a file is corrupt or
/// unreadable; call once at startup.
pub fn set_load_reporter(reporter: fn(&str)) {
    let _ = LOAD_REPORTER.set(reporter);
}

/// Runs `f` while holding the process-wide store write lock.
pub fn with_write_lock<R>(f: impl FnOnce() -> R) -> R {
    let _guard = WRITE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    f()
}

/// `%APPDATA%\Arke\mkb` on Windows, `$XDG_DATA_HOME/arke/mkb` (or `~/.local/share/arke/mkb`)
/// elsewhere. The `ARKE_MKB_DIR` environment variable overrides it (tests, portable runs).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("ARKE_MKB_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(appdata).join("Arke").join("mkb");
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("arke").join("mkb");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("arke")
            .join("mkb");
    }
    PathBuf::from(".arke-mkb")
}

/// Reads a JSON file; a missing, unreadable or corrupt file reads as `T::default()`, and a
/// corrupt file is reported to the reporter installed with [`set_load_reporter`].
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    match load_json_checked(path) {
        Ok(value) => value,
        Err(err) => {
            if let Some(reporter) = LOAD_REPORTER.get() {
                reporter(&err);
            }
            T::default()
        }
    }
}

/// Reads a JSON file; a missing or empty file reads as `T::default()`, while corrupt JSON or an
/// unreadable file comes back as an error naming the file (so callers can tell the user instead
/// of silently starting over).
pub fn load_json_checked<T: DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    match std::fs::read_to_string(path) {
        Ok(text) if !text.trim().is_empty() => {
            serde_json::from_str(&text).map_err(|err| format!("{}: {err}", path.display()))
        }
        Ok(_) => Ok(T::default()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(err) => Err(format!("{}: {err}", path.display())),
    }
}

/// Writes `value` as JSON to `path`, creating its folder; the file is replaced in one rename,
/// with the previous file kept as `<name>.bak`. Every save uses its own temporary name, so two
/// concurrent saves can't write into the same temporary file.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    let file_name = path.file_name().map_or_else(
        || String::from("store.json"),
        |n| n.to_string_lossy().into_owned(),
    );
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));
    std::fs::write(&tmp, text)?;
    if path.exists() {
        let _ = std::fs::copy(path, path.with_file_name(format!("{file_name}.bak")));
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_reads_as_default_and_written_file_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("tags.json");
        let empty: Vec<String> = load_json(&path);
        assert!(empty.is_empty());
        save_json(&path, &vec!["a".to_string(), "b".to_string()]).unwrap();
        let back: Vec<String> = load_json(&path);
        assert_eq!(back, vec!["a".to_string(), "b".to_string()]);
        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn corrupt_file_reads_as_default_but_checked_reports_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        std::fs::write(&path, "{ not json").unwrap();
        let back: Vec<String> = load_json(&path);
        assert!(back.is_empty());
        let err = load_json_checked::<Vec<String>>(&path).unwrap_err();
        assert!(err.contains("x.json"), "{err}");
        assert_eq!(
            load_json_checked::<Vec<String>>(&dir.path().join("missing.json")).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn save_keeps_the_previous_file_as_bak() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tags.json");
        save_json(&path, &vec!["first".to_string()]).unwrap();
        save_json(&path, &vec!["second".to_string()]).unwrap();
        let bak = dir.path().join("tags.json.bak");
        assert_eq!(
            std::fs::read_to_string(&bak).unwrap(),
            serde_json::to_string_pretty(&vec!["first".to_string()]).unwrap()
        );
        assert_eq!(load_json::<Vec<String>>(&path), vec!["second".to_string()]);
    }

    #[test]
    fn concurrent_saves_leave_valid_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tags.json");
        save_json(&path, &vec!["seed".to_string()]).unwrap();
        let handles: Vec<_> = (0..8)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for round in 0..10 {
                        save_json(&path, &vec![format!("{i}-{round}")]).unwrap();
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let back: Vec<String> = load_json_checked(&path).unwrap();
        assert_eq!(back.len(), 1, "{back:?}");
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn with_write_lock_serializes() {
        let seen = with_write_lock(|| 7);
        assert_eq!(seen, 7);
    }

    static REPORTED: AtomicU64 = AtomicU64::new(0);
    fn count_report(_: &str) {
        REPORTED.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn reporter_is_told_about_corrupt_files() {
        set_load_reporter(count_report);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.json");
        std::fs::write(&path, "{ nope").unwrap();
        let before = REPORTED.load(Ordering::SeqCst);
        let _: Vec<String> = load_json(&path);
        assert!(REPORTED.load(Ordering::SeqCst) > before);
    }
}
