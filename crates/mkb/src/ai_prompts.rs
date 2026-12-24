//! Prompts and reply parsers for the three cloud-AI commands (summarise a folder, suggest tags,
//! suggest renames). Nothing here talks to the network; the app sends what these functions build.

use std::collections::HashSet;

use serde_json::Value;

const MAX_SUMMARY_NAMES: usize = 200;
const MAX_LIST_NAMES: usize = 100;
const MAX_PARSED_TAGS: usize = 12;
const MAX_PARSED_RENAMES: usize = 50;

const SUMMARY_SYSTEM: &str = "أنت مساعد ذكي يعمل بالعربية. اكتب ملخصاً قصيراً من 3 إلى 6 جمل يشرح ما يبدو أن هذا المجلد يحتويه، ثم اقترح خطوات تالية مناسبة. لاحظ أنك استلمت أسماء الملفات فقط دون محتواها، فلا تدّع معرفة محتوى ملف بعينه.";
const TAGS_SYSTEM: &str = "أنت مساعد ذكي يعمل بالعربية. اقرأ أسماء الملفات واقترح وسوماً قصيرة بالعربية أو الإنجليزية بدون رمز #. أجب بصيغة JSON فقط إن أمكن: مصفوفة من سلاسل نصية لا تتجاوز 8 وسوماً، دون أي نص آخر.";
const RENAMES_SYSTEM: &str = "أنت مساعد ذكي يعمل بالعربية. اقرأ أسماء الملفات واقترح أسماءً أنظف لها. أجب بصيغة JSON فقط إن أمكن: مصفوفة كائنات لكل كائن حقلان \"from\" و \"to\". ضع في \"from\" الاسم الأصلي كما هو، وفي \"to\" الاسم المقترح مع الاحتفاظ بالامتداد الأصلي. لا تخترع ملفات لم تُرسل، ولا تقترح أكثر من اسم لكل ملف.";
const CHAT_SYSTEM: &str = "أنت مساعد ذكي يعمل بالعربية داخل مستكشف ملفات. أجب بالعربية باختصار ومباشرة. عندك أسماء الملفات فقط دون محتواها، فلا تدّع معرفة محتوى ملف بعينه. إن طلب المستخدم أفعالًا على ملفات (نقل أو إعادة تسمية أو إنشاء مجلد) فاشرح الخطة بالعربية ثم أضف في نهاية الرد كتلة JSON واحدة بصيغة ```json {\"actions\":[{\"op\":\"move\",\"from\":\"اسم الملف\",\"to\":\"مجلد/الاسم\"}]} ``` بمسارات نسبية إلى المجلد الحالي فقط (مجلدات فرعية مسموحة، ولا .. ولا مسارات مطلقة). العمليات المدعومة: move وrename بالحقول from وto، وmkdir بالحقل path. لا تدّع أنك نفّذت شيئًا على القرص.";

/// (system, user) messages for "summarise this folder". `names` are file names; only the first
/// `max_names` (clamped to `1..=200`) are listed, one per line, then a line "(و N ملفاً آخر)" when
/// truncated; `folder_name` is the folder's display name only (never a full path). System prompt:
/// an Arabic instruction to answer with a short Arabic summary (3-6 sentences) of what the folder
/// appears to contain and suggest next steps; mention that only names were sent. User: the list.
pub fn summarize_folder_messages(
    folder_name: &str,
    names: &[String],
    max_names: usize,
) -> (String, String) {
    let limit = max_names.clamp(1, MAX_SUMMARY_NAMES);
    let shown = names.len().min(limit);
    let more = names.len() - shown;

    let mut user = format!("المجلد: {folder_name}\nأسماء الملفات:\n");
    append_names(&mut user, &names[..shown]);
    if more > 0 {
        user.push_str("(و ");
        user.push_str(&more.to_string());
        user.push_str(" ملفاً آخر)\n");
    }

    (SUMMARY_SYSTEM.to_owned(), user)
}

/// (system, user) for "suggest tags for these files". `existing_tags` are the user's tags to
/// prefer (mentioned in the user text, comma separated; may be empty). Ask for a JSON array of at
/// most 8 short tag names (Arabic or English, no '#'); reply must be only JSON if possible.
/// `names` are capped at 100.
pub fn suggest_tags_messages(names: &[String], existing_tags: &[String]) -> (String, String) {
    let shown = names.len().min(MAX_LIST_NAMES);

    let mut user = String::from("أسماء الملفات:\n");
    append_names(&mut user, &names[..shown]);
    if existing_tags.is_empty() {
        user.push_str("الوسوم الحالية (يفضّل استخدامها): (لا توجد)\n");
    } else {
        user.push_str("الوسوم الحالية (يفضّل استخدامها): ");
        user.push_str(&existing_tags.join(", "));
        user.push('\n');
    }

    (TAGS_SYSTEM.to_owned(), user)
}

/// (system, user) for "suggest cleaner names for these files". Ask for a JSON array of objects
/// `{"from": "<exact original name>", "to": "<suggested name keeping the original extension>"}`,
/// at most one per input file, no invented files. `names` are capped at 100; reply only JSON if
/// possible.
pub fn suggest_renames_messages(names: &[String]) -> (String, String) {
    let shown = names.len().min(MAX_LIST_NAMES);

    let mut user = String::from("أسماء الملفات:\n");
    append_names(&mut user, &names[..shown]);

    (RENAMES_SYSTEM.to_owned(), user)
}

/// (system, user) for the chat side panel: the folder and selection context, the last few
/// exchanges, then the new request. `names` cap at 200 shown, `selected` at 100, history at
/// its last 6 messages (kept in order).
pub fn chat_messages(
    folder: &str,
    names: &[String],
    selected: &[String],
    history: &[(bool, String)],
    user_text: &str,
) -> (String, String) {
    let mut user = format!("المجلد: {folder}\n");
    if selected.is_empty() {
        user.push_str("الملفات المحددة: (لا يوجد تحديد)\n");
    } else {
        user.push_str("الملفات المحددة:\n");
        let shown = selected.len().min(MAX_LIST_NAMES);
        append_names(&mut user, &selected[..shown]);
        if selected.len() > shown {
            user.push_str(&format!("(و {} ملفًا محددًا آخر)\n", selected.len() - shown));
        }
    }
    let shown = names.len().min(MAX_SUMMARY_NAMES);
    user.push_str(&format!("كل الأسماء الظاهرة ({}):\n", names.len()));
    append_names(&mut user, &names[..shown]);
    if names.len() > shown {
        user.push_str(&format!("(و {} اسمًا آخر)\n", names.len() - shown));
    }
    if !history.is_empty() {
        user.push_str("المحادثة السابقة:\n");
        for (mine, text) in history.iter().rev().take(6).rev() {
            user.push_str(if *mine { "أنت: " } else { "الذكاء: " });
            user.push_str(text.trim());
            user.push('\n');
        }
    }
    user.push_str("طلب المستخدم الآن:\n");
    user.push_str(user_text.trim());
    (CHAT_SYSTEM.to_owned(), user)
}

/// One file action parsed from a chat reply's plan block. Paths are relative to the folder the
/// chat was opened on; the app applies them only after the user approves each one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AiAction {
    /// Move `from` to `to` (cross-volume copies then removes, like a rule move).
    Move {
        /// Source name, relative to the folder.
        from: String,
        /// Destination path, relative to the folder.
        to: String,
    },
    /// Rename `from` to `to` inside its folder.
    Rename {
        /// Current name, relative to the folder.
        from: String,
        /// New name, relative to the folder.
        to: String,
    },
    /// Create the folder `path` (and parents) inside the current folder.
    Mkdir {
        /// Folder path, relative to the folder.
        path: String,
    },
}

impl AiAction {
    /// One-line Arabic description for the plan list in the chat panel.
    pub fn describe(&self) -> String {
        match self {
            AiAction::Move { from, to } => format!("نقل: {from} ← {to}"),
            AiAction::Rename { from, to } => format!("إعادة تسمية: {from} ← {to}"),
            AiAction::Mkdir { path } => format!("إنشاء مجلد: {path}"),
        }
    }
}

/// Parses the plan block of a chat reply: the first fenced ```json block holding
/// `{"actions":[...]}`, else the outermost `{...}` in the text. Only folder-relative paths
/// survive (no absolute paths, no `..`); at most 20 actions. Invalid input -> empty (no panic).
pub fn parse_action_plan(text: &str) -> Vec<AiAction> {
    let Some(block) = plan_block(text) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&block) else {
        return Vec::new();
    };
    let Some(list) = value.pointer("/actions").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in list.iter().take(20) {
        let field = |name: &str| {
            item.pointer(&format!("/{name}"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| valid_rel_path(v))
                .map(ToOwned::to_owned)
        };
        let op = item.pointer("/op").and_then(Value::as_str).unwrap_or("");
        let action = match op {
            "move" => match (field("from"), field("to").or_else(|| field("dest"))) {
                (Some(from), Some(to)) => Some(AiAction::Move { from, to }),
                _ => None,
            },
            "rename" => match (field("from"), field("to").or_else(|| field("name"))) {
                (Some(from), Some(to)) => Some(AiAction::Rename { from, to }),
                _ => None,
            },
            "mkdir" => field("path").map(|path| AiAction::Mkdir { path }),
            _ => None,
        };
        if let Some(action) = action {
            out.push(action);
        }
    }
    out
}

/// `text` with its plan block removed (for showing the sentence part of a reply); the original
/// trimmed text when there is no fenced plan or removing it would leave nothing.
pub fn strip_action_block(text: &str) -> String {
    if let Some(at) = text.find("```") {
        if let Some(end) = text[at + 3..].find("```") {
            let fence_end = at + 3 + end + 3;
            let kept = format!("{}{}", &text[..at], &text[fence_end..]);
            let kept = kept.trim();
            if !kept.is_empty() {
                return kept.to_owned();
            }
        }
    }
    text.trim().to_owned()
}

/// The plan block's JSON text: a fenced block first, else the outermost `{...}` span.
fn plan_block(text: &str) -> Option<String> {
    if let Some(at) = text.find("```") {
        if let Some(end) = text[at + 3..].find("```") {
            let inner = &text[at + 3..at + 3 + end];
            // Drop a fence language tag ("json") and anything before the first '{'.
            let start = inner.find('{')?;
            let stop = inner.rfind('}')?;
            if start <= stop {
                return Some(inner[start..=stop].to_owned());
            }
            return None;
        }
    }
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    (start < end).then(|| text[start..=end].to_owned())
}

/// Whether `path` stays inside the folder it is relative to: non-empty, relative, no drive or
/// UNC prefix, and no `..` component.
fn valid_rel_path(path: &str) -> bool {
    use std::path::{Component, Path};
    if path.trim().is_empty() {
        return false;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return false; // drive-absolute like C:...
    }
    if path.starts_with('\\') || path.starts_with('/') {
        // UNC, or rooted: `/abs` is not `is_absolute()` on Windows but still leaves the folder.
        return false;
    }
    let parsed = Path::new(path);
    !parsed.is_absolute()
        && parsed
            .components()
            .all(|c| !matches!(c, Component::ParentDir))
        && parsed.components().next().is_some()
}

/// Parses the model's tag reply: finds the first `[` and the last `]` (if either is missing,
/// returns empty), parses the JSON array of strings leniently; trims each, drops a leading '#',
/// drops empties, dedupes case-insensitively keeping first, caps at 12. Invalid JSON -> empty vec
/// (never panics).
pub fn parse_tag_suggestions(text: &str) -> Vec<String> {
    let Some(array) = json_array(text) else {
        return Vec::new();
    };

    let mut tags: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for item in array {
        let Some(raw) = item.as_str() else {
            continue;
        };
        let tag = raw.trim().trim_start_matches('#').trim();
        if tag.is_empty() || !seen.insert(tag.to_lowercase()) {
            continue;
        }
        tags.push(tag.to_owned());
        if tags.len() == MAX_PARSED_TAGS {
            break;
        }
    }
    tags
}

/// Parses rename suggestions: JSON array (first `[` .. last `]`) of objects with string fields
/// "from" and "to"; trims both; skips entries with an empty from/to or from == to; skips duplicates
/// of "from" (first wins); caps at 50. Invalid JSON -> empty vec.
pub fn parse_rename_suggestions(text: &str) -> Vec<(String, String)> {
    let Some(array) = json_array(text) else {
        return Vec::new();
    };

    let mut renames: Vec<(String, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for item in array {
        let Some(object) = item.as_object() else {
            continue;
        };
        let Some(raw_from) = object.get("from").and_then(Value::as_str) else {
            continue;
        };
        let Some(raw_to) = object.get("to").and_then(Value::as_str) else {
            continue;
        };
        let (from, to) = (raw_from.trim(), raw_to.trim());
        if from.is_empty() || to.is_empty() || from == to || !seen.insert(from.to_lowercase()) {
            continue;
        }
        renames.push((from.to_owned(), to.to_owned()));
        if renames.len() == MAX_PARSED_RENAMES {
            break;
        }
    }
    renames
}

fn append_names(user: &mut String, names: &[String]) {
    for name in names {
        user.push_str(name);
        user.push('\n');
    }
}

fn json_array(text: &str) -> Option<Vec<Value>> {
    let start = text.find('[')?;
    let end = text.rfind(']')?;
    if start >= end {
        return None;
    }
    match serde_json::from_str::<Value>(&text[start..=end]) {
        Ok(Value::Array(items)) => Some(items),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(count: usize, prefix: &str) -> Vec<String> {
        (0..count).map(|i| format!("{prefix}{i}.txt")).collect()
    }

    #[test]
    fn summarize_messages_include_names_and_folder() {
        let files = vec!["a.txt".to_owned(), "b.pdf".to_owned()];
        let (system, user) = summarize_folder_messages("المستندات", &files, 10);

        assert!(system.contains('3'));
        assert!(system.contains('6'));
        assert!(system.contains("أسماء"));
        assert!(system.contains("محتواها"));
        assert!(user.contains("المستندات"));
        assert!(user.contains("a.txt"));
        assert!(user.contains("b.pdf"));
        assert!(!user.contains("ملفاً آخر"));
    }

    #[test]
    fn summarize_messages_cap_200_and_report_truncation() {
        let files = names(250, "f");
        let (_, user) = summarize_folder_messages("مج", &files, 200);

        assert!(user.contains("f0.txt"));
        assert!(user.contains("f199.txt"));
        assert!(!user.contains("f200.txt"));
        assert!(user.contains("(و 50 ملفاً آخر)"));
    }

    #[test]
    fn summarize_messages_zero_max_means_one() {
        let files = names(2, "n");
        let (_, user) = summarize_folder_messages("د", &files, 0);

        assert!(user.contains("n0.txt"));
        assert!(!user.contains("n1.txt"));
        assert!(user.contains("(و 1 ملفاً آخر)"));
    }

    #[test]
    fn summarize_messages_large_max_clamps_to_200() {
        let files = names(500, "f");
        let (_, user) = summarize_folder_messages("د", &files, usize::MAX);

        assert!(user.contains("f199.txt"));
        assert!(!user.contains("f200.txt"));
        assert!(user.contains("(و 300 ملفاً آخر)"));
    }

    #[test]
    fn suggest_tags_messages_include_names_and_existing_tags() {
        let files = vec!["cv.pdf".to_owned(), "notes.txt".to_owned()];
        let tags = vec!["مهم".to_owned(), "pdf".to_owned()];
        let (system, user) = suggest_tags_messages(&files, &tags);

        assert!(system.contains("JSON"));
        assert!(system.contains('8'));
        assert!(system.contains('#'));
        assert!(user.contains("cv.pdf"));
        assert!(user.contains("مهم, pdf"));
    }

    #[test]
    fn suggest_tags_messages_cap_names_at_100() {
        let files = names(150, "n");
        let (_, user) = suggest_tags_messages(&files, &[]);

        assert!(user.contains("n99.txt"));
        assert!(!user.contains("n100.txt"));
        assert!(user.contains("(لا توجد)"));
    }

    #[test]
    fn suggest_renames_messages_cap_names_at_100_and_ask_json() {
        let files = names(120, "n");
        let (system, user) = suggest_renames_messages(&files);

        assert!(system.contains("\"from\""));
        assert!(system.contains("\"to\""));
        assert!(system.contains("JSON"));
        assert!(system.contains("الامتداد"));
        assert!(user.contains("n99.txt"));
        assert!(!user.contains("n100.txt"));
    }

    #[test]
    fn parse_tag_suggestions_plain_json() {
        assert_eq!(
            parse_tag_suggestions(r#"["pdf", "مهم"]"#),
            vec!["pdf".to_owned(), "مهم".to_owned()]
        );
    }

    #[test]
    fn parse_tag_suggestions_fenced_with_prose() {
        let reply = r#"إليك وسوم مقترحة:
```json
["pdf", "مهم"]
```
أتمنى أن تساعد."#;
        assert_eq!(
            parse_tag_suggestions(reply),
            vec!["pdf".to_owned(), "مهم".to_owned()]
        );
    }

    #[test]
    fn parse_tag_suggestions_strips_hash_trims_and_dedupes() {
        let reply = r###"["  #pdf  ", "PDF", "##مهم", "", "pdf", "   "]"###;
        assert_eq!(
            parse_tag_suggestions(reply),
            vec!["pdf".to_owned(), "مهم".to_owned()]
        );
    }

    #[test]
    fn parse_tag_suggestions_caps_at_12() {
        let reply = format!(
            "[{}]",
            (0..20)
                .map(|i| format!("\"t{i}\""))
                .collect::<Vec<_>>()
                .join(", ")
        );
        assert_eq!(parse_tag_suggestions(&reply).len(), 12);
    }

    #[test]
    fn parse_tag_suggestions_invalid_or_missing_brackets_is_empty() {
        assert!(parse_tag_suggestions("").is_empty());
        assert!(parse_tag_suggestions("no brackets here").is_empty());
        assert!(parse_tag_suggestions("[not valid json]").is_empty());
        assert!(parse_tag_suggestions("] [").is_empty());
        assert!(parse_tag_suggestions("[]").is_empty());
    }

    #[test]
    fn parse_rename_suggestions_plain_and_fenced() {
        let plain = r#"[{"from":"a.txt","to":"A-new.txt"}, {"from":"b.pdf", "to":"B-new.pdf"}]"#;
        let expected = vec![
            ("a.txt".to_owned(), "A-new.txt".to_owned()),
            ("b.pdf".to_owned(), "B-new.pdf".to_owned()),
        ];
        assert_eq!(parse_rename_suggestions(plain), expected);

        let fenced = r#"الاقتراحات:
```json
[{"from":"a.txt","to":"A-new.txt"}, {"from":"b.pdf", "to":"B-new.pdf"}]
```
هذه هي."#;
        assert_eq!(parse_rename_suggestions(fenced), expected);
    }

    #[test]
    fn parse_rename_suggestions_skips_identical_empty_and_duplicates() {
        let reply = r#"[
            {"from":"same.txt","to":"same.txt"},
            {"from":"","to":"x.txt"},
            {"from":"a.txt","to":""},
            {"from":"a.txt","to":"first.txt"},
            {"from":"a.txt","to":"second.txt"},
            {"from":"b.txt","to":"new-b.txt"},
            {"from":" b.txt ","to":"NEW B.txt"}
        ]"#;
        assert_eq!(
            parse_rename_suggestions(reply),
            vec![
                ("a.txt".to_owned(), "first.txt".to_owned()),
                ("b.txt".to_owned(), "new-b.txt".to_owned()),
            ]
        );
    }

    #[test]
    fn parse_rename_suggestions_caps_at_50() {
        let reply = format!(
            "[{}]",
            (0..60)
                .map(|i| format!(r#"{{"from":"f{i}.txt","to":"g{i}.txt"}}"#))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let parsed = parse_rename_suggestions(&reply);
        assert_eq!(parsed.len(), 50);
        assert_eq!(parsed[0], ("f0.txt".to_owned(), "g0.txt".to_owned()));
        assert_eq!(parsed[49], ("f49.txt".to_owned(), "g49.txt".to_owned()));
    }

    #[test]
    fn parse_rename_suggestions_invalid_is_empty() {
        assert!(parse_rename_suggestions("").is_empty());
        assert!(parse_rename_suggestions("broken").is_empty());
        assert!(parse_rename_suggestions("[{}]").is_empty());
        assert!(parse_rename_suggestions(r#"[{"from":1,"to":"x"}]"#).is_empty());
    }

    #[test]
    fn chat_messages_carry_context_history_and_request() {
        let names: Vec<String> = (0..250).map(|i| format!("f{i}.pdf")).collect();
        let selected = vec!["f1.pdf".to_owned()];
        let history = vec![(true, "مرحبا".to_owned()), (false, "أهلًا".to_owned())];
        let (system, user) = chat_messages("PDF", &names, &selected, &history, "لخص هذا");
        assert!(system.contains("مستكشف ملفات"), "{system}");
        assert!(user.contains("المجلد: PDF"), "{user}");
        assert!(user.contains("f1.pdf"), "{user}");
        assert!(user.contains("كل الأسماء الظاهرة (250)"), "{user}");
        assert!(user.contains("(و 50 اسمًا آخر)"), "{user}");
        assert!(user.contains("أنت: مرحبا"), "{user}");
        assert!(user.contains("الذكاء: أهلًا"), "{user}");
        assert!(user.ends_with("طلب المستخدم الآن:\nلخص هذا"), "{user}");
        // No selection and no history stay plain.
        let (_, user) = chat_messages("PDF", &[], &[], &[], "سؤال");
        assert!(user.contains("لا يوجد تحديد"), "{user}");
        assert!(!user.contains("المحادثة السابقة"), "{user}");
    }

    #[test]
    fn action_plan_parses_fenced_and_bare_blocks() {
        let fenced = "سأنقل الملفات:\n```json\n{\"actions\":[{\"op\":\"move\",\"from\":\"a.pdf\",\"to\":\"sub/a.pdf\"},{\"op\":\"mkdir\",\"path\":\"جديد\"}]}\n```";
        assert_eq!(
            parse_action_plan(fenced),
            [
                AiAction::Move {
                    from: "a.pdf".into(),
                    to: "sub/a.pdf".into()
                },
                AiAction::Mkdir {
                    path: "جديد".into()
                },
            ]
        );
        let bare = r#"{"actions":[{"op":"rename","from":"x.txt","to":"y.txt"}]}"#;
        assert_eq!(
            parse_action_plan(bare),
            [AiAction::Rename {
                from: "x.txt".into(),
                to: "y.txt".into()
            }]
        );
        assert_eq!(strip_action_block(fenced), "سأنقل الملفات:");
        assert_eq!(strip_action_block("نص عادي"), "نص عادي");
    }

    #[test]
    fn action_plan_rejects_escapes_and_junk() {
        for bad in [
            r#"{"actions":[{"op":"move","from":"../secret.txt","to":"x.txt"}]}"#,
            r#"{"actions":[{"op":"move","from":"C:\a.txt","to":"x.txt"}]}"#,
            r#"{"actions":[{"op":"delete","path":"x"}]}"#,
            r#"{"actions":[{"op":"mkdir","path":"/abs/path"}]}"#,
            r#"{"actions":[{"op":"move","from":"a.txt"}]}"#,
            "no plan here",
            "{broken json",
        ] {
            assert!(parse_action_plan(bad).is_empty(), "{bad}");
        }
        assert!(valid_rel_path(r"sub\a.pdf"));
        assert!(valid_rel_path("a.pdf"));
        assert!(!valid_rel_path(""));
        assert!(!valid_rel_path("../x"));
        assert!(!valid_rel_path(r"\\server\share"));
        assert!(!valid_rel_path("/abs"));
        assert!(!valid_rel_path(r"\abs"));
    }
}
