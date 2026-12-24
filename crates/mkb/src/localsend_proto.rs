//! MK-B: pure LocalSend Protocol v2 data types and safety rules.
//!
//! The JSON shapes follow the LocalSend v2.2 wire format (camelCase). No sockets, no TLS, no
//! platform calls: everything here is covered by `cargo test -p arke-mkb` on Linux and Windows.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// LocalSend's protocol version string advertised by MK-B.
pub const PROTOCOL_VERSION: &str = "2.2";
/// LocalSend's default UDP multicast group and TCP/HTTPS port.
pub const DEFAULT_PORT: u16 = 53317;
/// LocalSend UDP multicast group.
pub const MULTICAST_GROUP: &str = "224.0.0.251";

/// Device information shared by the multicast announcement and `/register` & `/info`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// Display name shown to other devices.
    pub alias: String,
    /// Protocol version, e.g. "2.2".
    pub version: String,
    /// Optional device model, e.g. "Windows".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_model: Option<String>,
    /// Lowercase device type ("desktop", "mobile", ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_type: Option<String>,
    /// HTTPS certificate SHA-256 fingerprint (hex), or a random string in HTTP mode.
    pub fingerprint: String,
    /// Listening port.
    pub port: u16,
    /// "https" or "http".
    pub protocol: String,
    /// Whether the download API is active.
    #[serde(default)]
    pub download: bool,
}

impl DeviceInfo {
    /// Builds MK-B's HTTPS announcement.
    pub fn new(alias: String, port: u16, fingerprint: String) -> Self {
        Self {
            alias,
            version: PROTOCOL_VERSION.to_owned(),
            device_model: Some("Windows".to_owned()),
            device_type: Some("desktop".to_owned()),
            fingerprint,
            port,
            protocol: "https".to_owned(),
            download: false,
        }
    }

    /// Whether the announcement is usable for a transfer.
    pub fn usable(&self) -> bool {
        !self.alias.trim().is_empty()
            && self.port > 0
            && (self.protocol == "https" || self.protocol == "http")
            && !self.fingerprint.trim().is_empty()
    }
}

/// One file offered in `/prepare-upload`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDto {
    /// Caller-chosen file id (unique inside the session).
    pub id: String,
    /// File name (no path separators).
    pub file_name: String,
    /// Size in bytes.
    pub size: u64,
    /// MIME type or empty string.
    pub file_type: String,
    /// Optional SHA-256 of the file's bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

/// Body of `POST /api/localsend/v2/prepare-upload`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepareUpload {
    /// Sender's device information.
    pub info: DeviceInfo,
    /// Offered files, keyed by id.
    pub files: BTreeMap<String, FileDto>,
}

/// Body of the response to `/prepare-upload`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepareUploadResponse {
    /// Session id used by `/upload` and `/cancel`.
    pub session_id: String,
    /// Accepted file ids and their upload tokens.
    pub files: BTreeMap<String, String>,
}

/// Rejects file names that could escape a folder or break on Windows.
pub fn valid_file_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 255 {
        return false;
    }
    if name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return false;
    }
    if name.chars().any(char::is_control) {
        return false;
    }
    let trimmed = name.trim_end_matches([' ', '.']);
    if trimmed.is_empty() {
        return false;
    }
    let stem = trimmed.split('.').next().unwrap_or("");
    let upper = stem.to_ascii_uppercase();
    !matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Resolves an incoming `file_name` under `dir`, refusing anything that leaves `dir`.
pub fn safe_destination(dir: &Path, name: &str) -> Option<PathBuf> {
    if !valid_file_name(name) {
        return None;
    }
    let path = dir.join(name);
    (path.parent() == Some(dir)).then_some(path)
}

/// A LocalSend PIN is 4 to 8 ASCII digits.
pub fn valid_pin(pin: &str) -> bool {
    (4..=8).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_info_wire_format_is_camel_case() {
        let info = DeviceInfo::new("MK-B".into(), DEFAULT_PORT, "abc123".into());
        let json = serde_json::to_value(&info).unwrap();
        assert_eq!(json["version"], "2.2");
        assert_eq!(json["deviceModel"], "Windows");
        assert_eq!(json["deviceType"], "desktop");
        assert_eq!(json["fingerprint"], "abc123");
        assert_eq!(json["protocol"], "https");
        assert!(info.usable());
        assert!(!DeviceInfo::new(String::new(), 0, String::new()).usable());
    }

    #[test]
    fn prepare_upload_roundtrips() {
        let mut files = BTreeMap::new();
        files.insert(
            "f1".into(),
            FileDto {
                id: "f1".into(),
                file_name: "report.pdf".into(),
                size: 42,
                file_type: "application/pdf".into(),
                sha256: None,
            },
        );
        let msg = PrepareUpload {
            info: DeviceInfo::new("Phone".into(), 53317, "aa".into()),
            files,
        };
        let json = serde_json::to_string(&msg).unwrap();
        let back: PrepareUpload = serde_json::from_str(&json).unwrap();
        assert_eq!(back, msg);
        assert_eq!(back.files["f1"].file_name, "report.pdf");
    }

    #[test]
    fn file_names_and_destinations_reject_escapes() {
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            r"a\b",
            "CON.txt",
            "lpt9",
            "bad\0name",
            "a\n",
        ] {
            assert!(!valid_file_name(bad), "{bad}");
            assert!(
                safe_destination(Path::new(r"C:\incoming"), bad).is_none(),
                "{bad}"
            );
        }
        assert!(valid_file_name("تقرير.pdf"));
        let dir = Path::new(r"C:\incoming");
        assert_eq!(
            safe_destination(dir, "تقرير.pdf"),
            Some(dir.join("تقرير.pdf"))
        );
    }

    #[test]
    fn pin_validation() {
        assert!(valid_pin("1234"));
        assert!(valid_pin("12345678"));
        assert!(!valid_pin("123"));
        assert!(!valid_pin("123456789"));
        assert!(!valid_pin("12a4"));
    }
}
