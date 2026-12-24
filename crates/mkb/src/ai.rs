//! Cloud AI settings and request builders (OpenAI-compatible chat completions). No network here:
//! the app sends what these functions build. There is no local model.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The chat-completion service an [`AiConfig`] points at.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    /// OpenCode Go's free OpenAI-compatible inference endpoint.
    #[default]
    OpenCodeGo,
    /// OpenRouter's OpenAI-compatible gateway.
    OpenRouter,
    /// OpenAI's own API.
    OpenAi,
    /// Any other OpenAI-compatible endpoint, supplied through [`AiConfig::base_url`].
    Custom,
}

impl ProviderKind {
    /// The endpoint base used when the config leaves its base URL empty.
    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::OpenCodeGo => "https://opencode.ai/inference/go/openai/v1",
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Custom => "",
        }
    }

    /// Whether this service needs the `x-opencode-session` request header.
    pub fn needs_session_header(self) -> bool {
        matches!(self, Self::OpenCodeGo)
    }

    /// A short name for the service, suitable for a settings picker.
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenCodeGo => "OpenCode Go",
            Self::OpenRouter => "OpenRouter",
            Self::OpenAi => "OpenAI",
            Self::Custom => "مخصص",
        }
    }
}

/// Saved cloud-AI settings, stored in [`AiConfig::FILE_NAME`].
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AiConfig {
    /// Whether cloud AI features are switched on.
    pub enabled: bool,
    /// Which service to talk to.
    pub provider: ProviderKind,
    /// Explicit endpoint base; empty means use [`ProviderKind::default_base_url`].
    pub base_url: String,
    /// Model id to send with each chat request.
    pub model: String,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: ProviderKind::OpenCodeGo,
            base_url: String::new(),
            model: String::new(),
        }
    }
}

impl AiConfig {
    /// Name of the JSON file holding these settings.
    pub const FILE_NAME: &'static str = "ai.json";

    /// The configured base URL, trimmed and normalized (a pasted `/models` or
    /// `/chat/completions` endpoint folds back to its base); falls back to the provider
    /// default when blank.
    pub fn effective_base_url(&self) -> &str {
        let mut base = self.base_url.trim().trim_end_matches('/');
        if base.is_empty() {
            return self.provider.default_base_url();
        }
        // Fold pasted full endpoints (`.../models`, `.../chat/completions`, even stacked
        // `.../models/chat/completions`) back to the base, one suffix at a time.
        loop {
            let lower = base.to_ascii_lowercase();
            let stripped = ["/chat/completions", "/models"].iter().find_map(|suffix| {
                (lower.ends_with(suffix) && base.len() > suffix.len())
                    // The suffix is ASCII, so this byte index is a char boundary.
                    .then(|| base[..base.len() - suffix.len()].trim_end_matches('/'))
            });
            match stripped {
                Some(next) if !next.is_empty() => base = next,
                _ => return base,
            }
        }
    }

    /// The full chat-completions URL for the effective base.
    pub fn chat_endpoint(&self) -> String {
        format!(
            "{}/chat/completions",
            self.effective_base_url().trim_end_matches('/')
        )
    }

    /// The models-list URL for the effective base (`GET`, OpenAI-shaped `data[].id`).
    pub fn models_endpoint(&self) -> String {
        format!("{}/models", self.effective_base_url().trim_end_matches('/'))
    }

    /// Whether `url` may carry the API key: `https://` always, plain `http://`
    /// only for a loopback host (a local mock server on the same machine).
    pub fn url_is_allowed(url: &str) -> bool {
        let lower = url.trim().to_ascii_lowercase();
        if lower.starts_with("https://") {
            return true;
        }
        let Some(rest) = lower.strip_prefix("http://") else {
            return false;
        };
        let host_port = rest.split('/').next().unwrap_or("");
        ["localhost", "127.0.0.1", "[::1]"].iter().any(|host| {
            host_port == *host
                || host_port
                    .strip_prefix(host)
                    .is_some_and(|rest| rest.starts_with(':'))
        })
    }

    /// Loads the settings from the app data directory, defaulting on any read error.
    pub fn load() -> Self {
        Self::load_from(&crate::data_dir().join(Self::FILE_NAME))
    }

    /// Loads the settings from `path`, defaulting on any read error.
    pub fn load_from(path: &Path) -> Self {
        crate::load_json(path)
    }

    /// Saves the settings to the app data directory.
    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&crate::data_dir().join(Self::FILE_NAME))
    }

    /// Saves the settings to `path`.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        crate::save_json(path, self)
    }

    /// Whether a request can be built: switched on, with a model and an endpoint.
    pub fn is_ready(&self) -> bool {
        self.enabled && !self.model.trim().is_empty() && !self.effective_base_url().is_empty()
    }
}

/// Builds a non-streaming request whose user message is `content` (a string, or OpenAI-style
/// parts: `{"type":"text",...}` / `{"type":"image_url",...}` for attachments).
pub fn chat_request_parts(
    model: &str,
    system: &str,
    content: serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": content},
        ],
        "stream": false,
    })
}

/// Builds a non-streaming OpenAI-compatible chat-completions request body.
pub fn chat_request(model: &str, system: &str, user: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "stream": false,
    })
}

/// Headers for a chat request: bearer auth, JSON content type, and the OpenCode Go session id.
pub fn request_headers(
    provider: ProviderKind,
    api_key: &str,
    session_id: Option<&str>,
) -> Vec<(String, String)> {
    request_headers_for(provider, "", api_key, session_id)
}

/// [`request_headers`] for one concrete endpoint: the session header also goes when the
/// endpoint itself is OpenCode Go's, even under the `Custom` provider (the common mistake:
/// picking a custom provider with a Go base URL gets a bare 400 without it).
pub fn request_headers_for(
    provider: ProviderKind,
    endpoint: &str,
    api_key: &str,
    session_id: Option<&str>,
) -> Vec<(String, String)> {
    let mut headers = vec![
        (
            "Authorization".to_owned(),
            format!("Bearer {}", api_key.trim()),
        ),
        ("Content-Type".to_owned(), "application/json".to_owned()),
    ];
    if needs_session_header(provider, endpoint)
        && let Some(id) = session_id.filter(|id| !id.is_empty())
    {
        headers.push(("x-opencode-session".to_owned(), id.to_owned()));
    }
    headers
}

/// Whether requests to `endpoint` under `provider` need the `x-opencode-session` header.
pub fn needs_session_header(provider: ProviderKind, endpoint: &str) -> bool {
    provider.needs_session_header()
        || endpoint
            .to_ascii_lowercase()
            .contains("opencode.ai/inference/go")
}

/// The model ids of a `GET /models` reply (`data[].id`), in order, without duplicates.
pub fn parse_model_ids(response: &serde_json::Value) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut ids = Vec::new();
    if let Some(list) = response
        .pointer("/data")
        .and_then(serde_json::Value::as_array)
    {
        for item in list {
            if let Some(id) = item.pointer("/id").and_then(serde_json::Value::as_str) {
                let id = id.trim();
                if !id.is_empty() && seen.insert(id.to_owned()) {
                    ids.push(id.to_owned());
                }
            }
        }
    }
    ids
}

/// A fresh, non-empty session id for one claimed OpenCode Go session.
pub fn claimed_session_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("mkb-{}-{:x}", std::process::id(), nanos)
}

/// Pulls the assistant text out of a chat-completions response, if present and non-blank.
pub fn extract_text(response: &serde_json::Value) -> Option<String> {
    trimmed_text(
        response
            .pointer("/choices/0/message/content")
            .and_then(serde_json::Value::as_str),
    )
}

/// Pulls an error message out of an API response, object or string form, if non-blank.
pub fn extract_error(response: &serde_json::Value) -> Option<String> {
    trimmed_text(
        response
            .pointer("/error/message")
            .and_then(serde_json::Value::as_str)
            .or_else(|| {
                response
                    .pointer("/error")
                    .and_then(serde_json::Value::as_str)
            }),
    )
}

fn trimmed_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn provider_defaults_and_session_header() {
        assert_eq!(
            ProviderKind::OpenCodeGo.default_base_url(),
            "https://opencode.ai/inference/go/openai/v1"
        );
        assert_eq!(
            ProviderKind::OpenRouter.default_base_url(),
            "https://openrouter.ai/api/v1"
        );
        assert_eq!(
            ProviderKind::OpenAi.default_base_url(),
            "https://api.openai.com/v1"
        );
        assert_eq!(ProviderKind::Custom.default_base_url(), "");

        assert!(ProviderKind::OpenCodeGo.needs_session_header());
        assert!(!ProviderKind::OpenRouter.needs_session_header());
        assert!(!ProviderKind::OpenAi.needs_session_header());
        assert!(!ProviderKind::Custom.needs_session_header());

        assert_eq!(ProviderKind::default(), ProviderKind::OpenCodeGo);
        assert_eq!(ProviderKind::OpenCodeGo.label(), "OpenCode Go");
        assert_eq!(
            serde_json::to_string(&ProviderKind::OpenCodeGo).unwrap(),
            "\"open-code-go\""
        );
    }

    #[test]
    fn ai_config_default_is_disabled() {
        let config = AiConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.provider, ProviderKind::OpenCodeGo);
        assert!(config.base_url.is_empty());
        assert!(config.model.is_empty());
        assert_eq!(AiConfig::FILE_NAME, "ai.json");
    }

    #[test]
    fn effective_base_url_prefers_configured_url() {
        let mut config = AiConfig::default();
        assert_eq!(
            config.effective_base_url(),
            ProviderKind::OpenCodeGo.default_base_url()
        );

        config.base_url = "  https://local.test/v1  ".to_owned();
        assert_eq!(config.effective_base_url(), "https://local.test/v1");

        config.base_url = "   ".to_owned();
        assert_eq!(
            config.effective_base_url(),
            ProviderKind::OpenCodeGo.default_base_url()
        );

        config.provider = ProviderKind::Custom;
        assert_eq!(config.effective_base_url(), "");
    }

    #[test]
    fn chat_endpoint_trims_trailing_slashes() {
        let mut config = AiConfig::default();
        assert_eq!(
            config.chat_endpoint(),
            "https://opencode.ai/inference/go/openai/v1/chat/completions"
        );

        config.base_url = "https://local.test/v1///".to_owned();
        assert_eq!(
            config.chat_endpoint(),
            "https://local.test/v1/chat/completions"
        );
    }

    #[test]
    fn is_ready_needs_enabled_model_and_endpoint() {
        let mut config = AiConfig::default();
        assert!(!config.is_ready());

        config.enabled = true;
        assert!(!config.is_ready());

        config.model = "gpt-5".to_owned();
        assert!(config.is_ready());

        config.model = "  ".to_owned();
        assert!(!config.is_ready());

        config.model = "gpt-5".to_owned();
        config.provider = ProviderKind::Custom;
        assert!(!config.is_ready());

        config.base_url = "https://local.test/v1".to_owned();
        assert!(config.is_ready());
    }

    #[test]
    fn chat_request_has_model_messages_and_stream_flag() {
        let request = chat_request("m1", "be brief", "hello");
        assert_eq!(request["model"], "m1");
        assert_eq!(request["stream"], false);
        assert_eq!(
            request["messages"],
            json!([
                {"role": "system", "content": "be brief"},
                {"role": "user", "content": "hello"},
            ])
        );
    }

    #[test]
    fn request_headers_auth_content_type_and_session() {
        assert_eq!(
            request_headers(ProviderKind::OpenRouter, " key ", Some("s1")),
            vec![
                ("Authorization".to_owned(), "Bearer key".to_owned()),
                ("Content-Type".to_owned(), "application/json".to_owned()),
            ]
        );

        assert_eq!(
            request_headers(ProviderKind::OpenCodeGo, "key", Some("s1")),
            vec![
                ("Authorization".to_owned(), "Bearer key".to_owned()),
                ("Content-Type".to_owned(), "application/json".to_owned()),
                ("x-opencode-session".to_owned(), "s1".to_owned()),
            ]
        );

        assert_eq!(
            request_headers(ProviderKind::OpenCodeGo, "key", None).len(),
            2
        );
        assert_eq!(
            request_headers(ProviderKind::OpenCodeGo, "key", Some("")).len(),
            2
        );
    }

    #[test]
    fn claimed_session_id_is_nonempty_and_prefixed() {
        let id = claimed_session_id();
        assert!(id.starts_with("mkb-"));
        assert!(id.len() > 4);
        assert!(id.contains(&format!("{}", std::process::id())));
    }

    #[test]
    fn extract_text_trims_and_rejects_missing_or_empty() {
        let ok = json!({"choices": [{"message": {"content": "  hello  "}}]});
        assert_eq!(extract_text(&ok).as_deref(), Some("hello"));
        assert_eq!(extract_text(&json!({})), None);
        assert_eq!(
            extract_text(&json!({"choices": [{"message": {"content": "   "}}]})),
            None
        );
    }

    #[test]
    fn extract_error_reads_object_or_string() {
        assert_eq!(
            extract_error(&json!({"error": {"message": " bad request "}})).as_deref(),
            Some("bad request")
        );
        assert_eq!(
            extract_error(&json!({"error": "oops"})).as_deref(),
            Some("oops")
        );
        assert_eq!(extract_error(&json!({})), None);
        assert_eq!(extract_error(&json!({"error": {"message": " "}})), None);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join(AiConfig::FILE_NAME);

        assert_eq!(AiConfig::load_from(&path), AiConfig::default());

        let config = AiConfig {
            enabled: true,
            provider: ProviderKind::OpenRouter,
            base_url: "https://router.test/v1".to_owned(),
            model: "model-x".to_owned(),
        };
        config.save_to(&path).unwrap();
        assert_eq!(AiConfig::load_from(&path), config);

        std::fs::write(&path, "{ broken json").unwrap();
        assert_eq!(AiConfig::load_from(&path), AiConfig::default());
    }

    #[test]
    fn endpoint_must_be_https_except_loopback() {
        for ok in [
            "https://api.openai.com/v1/chat/completions",
            "https://opencode.ai/inference/go/openai/v1/chat/completions",
            "http://localhost:11434/v1/chat/completions",
            "http://127.0.0.1:8080/v1/chat/completions",
            "http://[::1]:8080/v1/chat/completions",
        ] {
            assert!(AiConfig::url_is_allowed(ok), "{ok}");
        }
        for bad in [
            "http://api.openai.com/v1/chat/completions",
            "http://192.168.1.5:8080/v1/chat/completions",
            "http://localhost.evil.example/v1",
            "http://127.0.0.1.evil.example/v1",
            "ftp://example.com/v1",
            "api.openai.com/v1",
        ] {
            assert!(!AiConfig::url_is_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn pasted_endpoints_fold_back_to_the_base() {
        let cfg = |base_url: &str| AiConfig {
            base_url: base_url.to_owned(),
            ..AiConfig::default()
        };
        assert_eq!(
            cfg("https://opencode.ai/inference/go/v1/models").chat_endpoint(),
            "https://opencode.ai/inference/go/v1/chat/completions"
        );
        assert_eq!(
            cfg("https://opencode.ai/inference/go/v1/models/chat/completions").chat_endpoint(),
            "https://opencode.ai/inference/go/v1/chat/completions"
        );
        assert_eq!(
            cfg("https://opencode.ai/inference/go/v1/chat/completions/models").models_endpoint(),
            "https://opencode.ai/inference/go/v1/models"
        );
        assert_eq!(
            cfg("https://api.example.com/v1/chat/completions").chat_endpoint(),
            "https://api.example.com/v1/chat/completions"
        );
        assert_eq!(
            cfg("https://api.example.com/v1/").models_endpoint(),
            "https://api.example.com/v1/models"
        );
        assert_eq!(
            cfg("https://api.example.com/v1").effective_base_url(),
            "https://api.example.com/v1"
        );
        assert_eq!(cfg("  ").effective_base_url(), cfg("").effective_base_url());
    }

    #[test]
    fn session_header_follows_the_endpoint_too() {
        let go = "https://opencode.ai/inference/go/openai/v1/chat/completions";
        assert!(needs_session_header(ProviderKind::Custom, go));
        assert!(needs_session_header(
            ProviderKind::OpenCodeGo,
            "https://example.com/v1"
        ));
        assert!(!needs_session_header(
            ProviderKind::Custom,
            "https://api.example.com/v1/chat/completions"
        ));
        let headers = request_headers_for(ProviderKind::Custom, go, "key", Some("s1"));
        assert!(
            headers
                .iter()
                .any(|(n, v)| n == "x-opencode-session" && v == "s1")
        );
        let headers = request_headers_for(ProviderKind::OpenRouter, go, "key", Some("s1"));
        assert!(headers.iter().any(|(n, _)| n == "x-opencode-session"));
    }

    #[test]
    fn model_ids_come_from_the_data_list_in_order() {
        let json = serde_json::json!({
            "object": "list",
            "data": [
                {"id": "deepseek-v4.1-flash"},
                {"id": "muse-ember-1.1"},
                {"id": "deepseek-v4.1-flash"},
                {"id": " "},
                {"name": "no id"},
                "junk",
            ],
        });
        assert_eq!(
            parse_model_ids(&json),
            ["deepseek-v4.1-flash", "muse-ember-1.1"]
        );
        assert!(parse_model_ids(&serde_json::json!({})).is_empty());
        assert!(parse_model_ids(&serde_json::json!({"data": []})).is_empty());
    }

    #[test]
    fn parts_request_carries_attachments_verbatim() {
        let content = serde_json::json!([
            {"type": "text", "text": "ما هذا؟"},
            {"type": "image_url", "image_url": {"url": "data:image/png;base64,AA=="}},
        ]);
        let request = chat_request_parts("m1", "sys", content);
        assert_eq!(request["model"], "m1");
        assert_eq!(request["messages"][0]["role"], "system");
        assert_eq!(request["messages"][1]["content"][1]["type"], "image_url");
        assert!(request["stream"].as_bool() == Some(false));
    }

    #[test]
    fn base64_matches_the_standard_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(&[0xff, 0xee]), "/+4=");
    }
}

/// Standard-alphabet base64 with padding (for `data:` image attachments).
pub fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}
