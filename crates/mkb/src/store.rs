//! Where MK-B keeps its files and how they are read and written: one JSON file per feature,
//! written whole to a temporary file first so a crash never leaves half a file.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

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
        return PathBuf::from(home).join(".local").join("share").join("arke").join("mkb");
    }
    PathBuf::from(".arke-mkb")
}

/// Reads a JSON file; a missing, unreadable or corrupt file reads as `T::default()`.
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes `value` as JSON to `path`, creating its folder; the file is replaced in one rename.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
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
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn corrupt_file_reads_as_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        std::fs::write(&path, "{ not json").unwrap();
        let back: Vec<String> = load_json(&path);
        assert!(back.is_empty());
    }
}
