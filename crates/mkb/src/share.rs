//! Sharing helpers: LocalSend protocol v2.2 register messages and the URLs of the local HTTP
//! share and LocalSend upload. Pure JSON and URL builders; no servers here.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Port LocalSend listens on; discovery announces go to [`LOCALSEND_MULTICAST`] on it.
pub const LOCALSEND_PORT: u16 = 53317;
/// Multicast group LocalSend discovery broadcasts on.
pub const LOCALSEND_MULTICAST: &str = "224.0.0.167";
/// Port of the built-in local HTTP share served by Arke itself.
pub const SHARE_PORT: u16 = 53318;

/// A LocalSend device announcement (the register message), in LocalSend's camelCase JSON.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalSendInfo {
    /// Display name other devices see.
    pub alias: String,
    /// LocalSend protocol version announced, e.g. `"2.0"`.
    pub version: String,
    /// Device model to announce, if any.
    #[serde(default)]
    pub device_model: Option<String>,
    /// Device kind to announce, e.g. `"desktop"`; empty when not announced.
    #[serde(default)]
    pub device_type: String,
    /// This device's fingerprint (the SHA-256 of its certificate).
    pub fingerprint: String,
    /// Port the device listens on.
    pub port: u16,
    /// Scheme the device serves on, e.g. `"https"`.
    #[serde(default)]
    pub protocol: String,
    /// Whether the device is only offering downloads.
    #[serde(default)]
    pub download: bool,
    /// Whether this announcement is a discovery ping; omitted for plain registrations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announce: Option<bool>,
}

impl LocalSendInfo {
    /// The announcement Arke's desktop receiver sends as itself.
    pub fn desktop(alias: &str, fingerprint: &str) -> Self {
        Self {
            alias: alias.to_string(),
            version: "2.0".to_string(),
            device_model: Some("Windows".to_string()),
            device_type: "desktop".to_string(),
            fingerprint: fingerprint.to_string(),
            port: LOCALSEND_PORT,
            protocol: "https".to_string(),
            download: false,
            announce: Some(true),
        }
    }
}

/// Serializes `info` as a LocalSend register message.
#[expect(
    clippy::expect_used,
    reason = "serializing this plain struct of strings and numbers cannot fail"
)]
pub fn register_message(info: &LocalSendInfo) -> String {
    serde_json::to_string(info).expect("LocalSendInfo serializes")
}

/// Parses a register message. Returns `None` for undecodable input and for announcements
/// with an empty alias, an empty fingerprint or a zero port.
pub fn parse_register(text: &str) -> Option<LocalSendInfo> {
    let info: LocalSendInfo = serde_json::from_str(text).ok()?;
    if info.alias.is_empty() || info.fingerprint.is_empty() || info.port == 0 {
        return None;
    }
    Some(info)
}

/// Socket address discovery is sent to: multicast group and LocalSend port.
pub fn multicast_address() -> String {
    format!("{}:{}", LOCALSEND_MULTICAST, LOCALSEND_PORT)
}

/// One file offered in a LocalSend prepare-upload body.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PrepareFile {
    /// File identifier, used as the key in the files map and in the upload URL.
    pub id: String,
    /// Name of the file.
    pub file_name: String,
    /// Size in bytes.
    pub size: u64,
    /// MIME type of the file.
    pub file_type: String,
    /// SHA-256 of the file, when known; omitted from JSON when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Preview to show the receiver, when there is one; omitted when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

/// A LocalSend prepare-upload body: the sender's info plus its files keyed by file id.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PrepareUpload {
    /// The sending device.
    pub info: LocalSendInfo,
    /// Files on offer, keyed by [`PrepareFile::id`].
    pub files: BTreeMap<String, PrepareFile>,
}

/// Builds a prepare-upload JSON body from `info` and `files` (keyed by each file's id).
#[expect(
    clippy::expect_used,
    reason = "serializing this plain struct of strings and numbers cannot fail"
)]
pub fn prepare_upload_json(info: &LocalSendInfo, files: &[PrepareFile]) -> String {
    let body = PrepareUpload {
        info: info.clone(),
        files: files
            .iter()
            .cloned()
            .map(|f| (f.id.clone(), f))
            .collect(),
    };
    serde_json::to_string(&body).expect("PrepareUpload serializes")
}

/// Parses a prepare-upload response: `{"sessionId":"..","files":{"id":"token"}}`.
/// Returns the session id and the per-file upload tokens, or `None` when the session id
/// is missing or empty (or the body does not decode).
pub fn parse_session(text: &str) -> Option<(String, BTreeMap<String, String>)> {
    #[derive(Deserialize)]
    struct Body {
        #[serde(rename = "sessionId")]
        session_id: String,
        #[serde(default)]
        files: BTreeMap<String, String>,
    }

    let body: Body = serde_json::from_str(text).ok()?;
    if body.session_id.is_empty() {
        return None;
    }
    Some((body.session_id, body.files))
}

/// Percent-encodes `value` for a URL query: unreserved characters (`A-Z a-z 0-9 - _ . ~`)
/// pass through, every other UTF-8 byte becomes `%XX` with uppercase hex.
pub fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(char::from(HEX[usize::from(byte >> 4)]));
                out.push(char::from(HEX[usize::from(byte & 0x0F)]));
            }
        }
    }
    out
}

/// URL a LocalSend file upload is sent to. `addr` is host and port, e.g.
/// `"192.168.1.5:53317"`; the query values are percent-encoded.
pub fn upload_url(addr: &str, session_id: &str, file_id: &str, token: &str) -> String {
    format!(
        "http://{addr}/api/localsend/v2/upload?sessionId={}&fileId={}&token={}",
        percent_encode(session_id),
        percent_encode(file_id),
        percent_encode(token),
    )
}

/// URL of the built-in local HTTP share on `host_ip` under its secret `token`.
pub fn share_url(host_ip: &str, token: &str) -> String {
    format!("http://{}:{}/s/{}/", host_ip, SHARE_PORT, token)
}

/// The secret path token of one share: 32 lower-case hex characters drawn
/// from the standard library's OS-seeded hasher keys, so a device on the
/// network can't list or download without the full link.
pub fn new_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::with_capacity(32);
    for round in 0u64..2 {
        let state = RandomState::new();
        let mut hasher = state.build_hasher();
        hasher.write_u64(round);
        hasher.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", hasher.finish()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(id: &str, sha256: Option<&str>) -> PrepareFile {
        PrepareFile {
            id: id.to_string(),
            file_name: format!("{id}.pdf"),
            size: 123,
            file_type: "application/pdf".to_string(),
            sha256: sha256.map(str::to_string),
            preview: None,
        }
    }

    #[test]
    fn desktop_defaults_and_camel_case_keys() {
        let info = LocalSendInfo::desktop("My PC", "fp123");
        assert_eq!(info.alias, "My PC");
        assert_eq!(info.version, "2.0");
        assert_eq!(info.device_model.as_deref(), Some("Windows"));
        assert_eq!(info.device_type, "desktop");
        assert_eq!(info.port, LOCALSEND_PORT);
        assert_eq!(info.protocol, "https");
        assert!(!info.download);
        assert_eq!(info.announce, Some(true));

        let json = register_message(&info);
        assert!(json.contains("\"deviceModel\":\"Windows\""), "{json}");
        assert!(json.contains("\"deviceType\":\"desktop\""), "{json}");
        assert!(json.contains("\"fingerprint\":\"fp123\""), "{json}");
        assert!(!json.contains("device_model"), "{json}");
    }

    #[test]
    fn register_message_roundtrips_through_parse_register() {
        let info = LocalSendInfo::desktop("My PC", "fp123");
        let text = register_message(&info);
        assert_eq!(parse_register(&text), Some(info));
    }

    #[test]
    fn parse_register_rejects_empty_identity_and_zero_port() {
        let good = LocalSendInfo::desktop("My PC", "fp123");

        let mut no_alias = good.clone();
        no_alias.alias = String::new();
        assert_eq!(parse_register(&register_message(&no_alias)), None);

        let mut no_fingerprint = good.clone();
        no_fingerprint.fingerprint = String::new();
        assert_eq!(parse_register(&register_message(&no_fingerprint)), None);

        let mut no_port = good;
        no_port.port = 0;
        assert_eq!(parse_register(&register_message(&no_port)), None);

        assert_eq!(parse_register("not json"), None);
        assert_eq!(parse_register("{}"), None);
    }

    #[test]
    fn prepare_upload_json_keys_files_by_id_and_omits_empty_optionals() {
        let info = LocalSendInfo::desktop("My PC", "fp123");
        let files = vec![file("f2", Some("deadbeef")), file("f1", None)];
        let json = prepare_upload_json(&info, &files);

        assert!(json.contains("\"info\":{"), "{json}");
        assert!(json.contains("\"files\":{"), "{json}");
        assert!(json.contains("\"f1\":{"), "{json}");
        assert!(json.contains("\"f1.pdf\""), "{json}");
        assert!(json.contains("\"fileType\":\"application/pdf\""), "{json}");
        // Keys come out sorted by id (BTreeMap), whatever order the files were given in.
        assert!(json.find("\"f1\"").unwrap() < json.find("\"f2\"").unwrap(), "{json}");
        // Only the file with a hash carries sha256; preview is unset on both.
        assert_eq!(json.matches("\"sha256\"").count(), 1, "{json}");
        assert!(json.contains("\"sha256\":\"deadbeef\""), "{json}");
        assert!(!json.contains("preview"), "{json}");

        // And the body parses back to the same files.
        let back: PrepareUpload = serde_json::from_str(&json).unwrap();
        assert_eq!(back.info, info);
        assert_eq!(back.files.get("f1"), Some(&files[1]));
        assert_eq!(back.files.get("f2"), Some(&files[0]));
    }

    #[test]
    fn parse_session_reads_session_id_and_tokens() {
        let parsed =
            parse_session(r#"{"sessionId":"s1","files":{"f1":"t1","f2":"t2"}}"#).unwrap();
        let mut tokens = BTreeMap::new();
        tokens.insert("f1".to_string(), "t1".to_string());
        tokens.insert("f2".to_string(), "t2".to_string());
        assert_eq!(parsed, ("s1".to_string(), tokens));

        assert_eq!(parse_session(r#"{"files":{"f1":"t1"}}"#), None);
        assert_eq!(parse_session(r#"{"sessionId":"","files":{}}"#), None);
        assert_eq!(parse_session("not json"), None);
    }

    #[test]
    fn percent_encode_keeps_unreserved_and_encodes_the_rest() {
        assert_eq!(percent_encode("AZaz09-_.~"), "AZaz09-_.~");
        assert_eq!(percent_encode("a b/c?d=e&f"), "a%20b%2Fc%3Fd%3De%26f");
        assert_eq!(percent_encode("é"), "%C3%A9");
        assert_eq!(percent_encode(""), "");
    }

    #[test]
    fn upload_url_builds_the_localsend_upload_address() {
        assert_eq!(
            upload_url("192.168.1.5:53317", "sess 1", "file/1", "tok&en"),
            "http://192.168.1.5:53317/api/localsend/v2/upload?\
             sessionId=sess%201&fileId=file%2F1&token=tok%26en"
        );
    }

    #[test]
    fn share_and_multicast_urls_use_their_ports() {
        assert_eq!(LOCALSEND_PORT, 53317);
        assert_eq!(LOCALSEND_MULTICAST, "224.0.0.167");
        assert_eq!(SHARE_PORT, 53318);
        assert_eq!(multicast_address(), "224.0.0.167:53317");
        assert_eq!(
            share_url("192.168.1.5", "abc123"),
            "http://192.168.1.5:53318/s/abc123/"
        );
        let token = new_token();
        assert_eq!(token.len(), 32, "{token}");
        assert!(
            token
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_ne!(token, new_token());
    }
}
