//! Rules: when a file lands in a folder and matches the conditions, run an action. Kept in
//! `rules.json`; nothing here touches the disk.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// What happens to a file that matches a [`Rule`].
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum RuleAction {
    /// Move the file into the named folder.
    MoveTo(String),
    /// Tag the file with the named tag.
    Tag(String),
    /// Notify the user; the file itself is left alone.
    Notify,
}

/// One condition a file name and size must satisfy for a [`Rule`] to apply.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum RuleCondition {
    /// The file extension (without a dot, e.g. `"pdf"`; a leading dot is tolerated).
    Extension(String),
    /// The file name contains this text.
    NameContains(String),
    /// The file size is at least this many bytes.
    SizeMin(u64),
    /// The file size is at most this many bytes.
    SizeMax(u64),
}

/// A folder rule: files landing in `folder` that satisfy every condition get `action`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rule {
    /// Unique (case-insensitively) name of the rule.
    pub name: String,
    /// Folder the rule watches, e.g. `C:\Downloads`.
    pub folder: String,
    /// Conditions that must all hold; a rule with none never matches.
    pub conditions: Vec<RuleCondition>,
    /// What to do with a matching file.
    pub action: RuleAction,
    /// Disabled rules are kept but never match.
    pub enabled: bool,
}

/// Normalizes a folder path for comparison: `/` becomes `\`, trailing separators are
/// dropped and everything is lowercased, the way Windows compares paths.
fn folder_key(s: &str) -> String {
    s.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Normalizes a rule name for comparison: trimmed and lowercased.
fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

impl Rule {
    /// Whether `file_name` (of `size` bytes) satisfies every condition. A rule with no
    /// conditions never matches. Extension and name checks ignore case, and the extension
    /// condition may be written with or without a leading dot.
    pub fn matches(&self, file_name: &str, size: u64) -> bool {
        if self.conditions.is_empty() {
            return false;
        }
        self.conditions.iter().all(|condition| match condition {
            RuleCondition::Extension(ext) => {
                let wanted = ext.strip_prefix('.').unwrap_or(ext).to_lowercase();
                match file_name.rfind('.') {
                    Some(dot) => file_name[dot + 1..].to_lowercase() == wanted,
                    None => false,
                }
            }
            RuleCondition::NameContains(part) => {
                file_name.to_lowercase().contains(&part.to_lowercase())
            }
            RuleCondition::SizeMin(min) => size >= *min,
            RuleCondition::SizeMax(max) => size <= *max,
        })
    }

    /// Whether `folder_path` is the folder this rule watches, compared the way Windows
    /// does: case-insensitively, `/` and `\` the same, trailing separators ignored.
    pub fn folder_matches(&self, folder_path: &str) -> bool {
        folder_key(&self.folder) == folder_key(folder_path)
    }

    /// Short human-readable label for the rule's action, e.g. for the run log.
    pub fn action_label(&self) -> String {
        match &self.action {
            RuleAction::MoveTo(dest) => format!("نقل إلى {dest}"),
            RuleAction::Tag(tag) => format!("وسم {tag}"),
            RuleAction::Notify => "إشعار".to_string(),
        }
    }
}

/// One recorded run of a rule against one file.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuleRun {
    /// Name of the rule that ran.
    pub rule: String,
    /// Path of the file the rule applied to.
    pub path: String,
    /// The rule's [`Rule::action_label`] at the time it ran.
    pub action: String,
    /// Outcome, e.g. `"done"`, `"failed"`, `"skipped"` or `"undone"`.
    pub status: String,
    /// When the run happened, in unix seconds.
    pub at: u64,
    /// Where a `MoveTo` rule put the file (the target the undo moves back from); `None` for
    /// other actions and for old logs that didn't record it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// All rules plus the recent run log, kept in `rules.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RuleStore {
    /// The user agreed to automatic rules (`"confirmed": true` in `rules.json`); without it
    /// nothing runs.
    #[serde(default)]
    pub confirmed: bool,
    /// The configured rules, in the order they were added.
    pub rules: Vec<Rule>,
    /// Recent runs, oldest first; capped at [`RuleStore::MAX_RUNS`] entries.
    pub runs: Vec<RuleRun>,
}

impl RuleStore {
    /// Name of the JSON file rules are kept in.
    pub const FILE_NAME: &'static str = "rules.json";
    /// Maximum number of runs kept in the log; older ones are dropped.
    pub const MAX_RUNS: usize = 200;

    /// Loads the store from [`crate::data_dir`]; a missing or corrupt file reads as empty.
    pub fn load() -> Self {
        Self::load_from(&crate::data_dir().join(Self::FILE_NAME))
    }

    /// Loads the store from `path`; a missing or corrupt file reads as empty.
    pub fn load_from(path: &Path) -> Self {
        crate::load_json(path)
    }

    /// Saves the store to [`crate::data_dir`].
    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&crate::data_dir().join(Self::FILE_NAME))
    }

    /// Saves the store to `path`.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        crate::save_json(path, self)
    }

    /// Adds `rule` and returns `true`. Returns `false` (and adds nothing) when the name or
    /// folder is blank, the rule has no conditions, or a rule with the same name
    /// (case-insensitive) already exists.
    pub fn add(&mut self, rule: Rule) -> bool {
        if rule.name.trim().is_empty()
            || rule.folder.trim().is_empty()
            || rule.conditions.is_empty()
            || self
                .rules
                .iter()
                .any(|r| name_key(&r.name) == name_key(&rule.name))
        {
            return false;
        }
        self.rules.push(rule);
        true
    }

    /// Removes the rule named `name` (case-insensitive); `true` if one was removed.
    pub fn remove(&mut self, name: &str) -> bool {
        let key = name_key(name);
        let Some(pos) = self.rules.iter().position(|r| name_key(&r.name) == key) else {
            return false;
        };
        self.rules.remove(pos);
        true
    }

    /// Flips the `enabled` flag of the rule named `name` (case-insensitive);
    /// `false` if there is no such rule.
    pub fn toggle(&mut self, name: &str) -> bool {
        let key = name_key(name);
        let Some(rule) = self.rules.iter_mut().find(|r| name_key(&r.name) == key) else {
            return false;
        };
        rule.enabled = !rule.enabled;
        true
    }

    /// The rule named `name` (case-insensitive), if there is one.
    pub fn get(&self, name: &str) -> Option<&Rule> {
        let key = name_key(name);
        self.rules.iter().find(|r| name_key(&r.name) == key)
    }

    /// Enabled rules whose folder matches `folder_path` and whose conditions match
    /// `file_name` and `size`.
    pub fn matching(&self, folder_path: &str, file_name: &str, size: u64) -> Vec<&Rule> {
        self.rules
            .iter()
            .filter(|rule| {
                rule.enabled && rule.folder_matches(folder_path) && rule.matches(file_name, size)
            })
            .collect()
    }

    /// Records a run, dropping the oldest runs so at most [`RuleStore::MAX_RUNS`] are kept.
    pub fn log_run(&mut self, run: RuleRun) {
        self.runs.push(run);
        let excess = self.runs.len().saturating_sub(Self::MAX_RUNS);
        if excess > 0 {
            self.runs.drain(..excess);
        }
    }

    /// Empties the run log.
    pub fn clear_runs(&mut self) {
        self.runs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(name: &str, folder: &str, conditions: Vec<RuleCondition>, action: RuleAction) -> Rule {
        Rule {
            name: name.to_string(),
            folder: folder.to_string(),
            conditions,
            action,
            enabled: true,
        }
    }

    fn run(at: u64) -> RuleRun {
        RuleRun {
            rule: format!("r{at}"),
            path: format!("C:\\in\\f{at}.pdf"),
            action: "إشعار".to_string(),
            status: "done".to_string(),
            at,
            target: None,
        }
    }

    #[test]
    fn conditions_check_extension_name_and_size() {
        let r = rule(
            "invoices",
            "C:\\Downloads",
            vec![
                RuleCondition::Extension("pdf".to_string()),
                RuleCondition::NameContains("REPORT".to_string()),
                RuleCondition::SizeMin(100),
                RuleCondition::SizeMax(1000),
            ],
            RuleAction::Notify,
        );
        assert!(r.matches("my Report final.PDF", 100));
        assert!(r.matches("report.pdf", 1000));
        assert!(!r.matches("report.pdf", 99));
        assert!(!r.matches("report.pdf", 1001));
        assert!(!r.matches("summary.pdf", 500));
        assert!(!r.matches("report.txt", 500));
        assert!(!r.matches("report", 500));

        // A leading dot on the condition extension is optional, and case does not matter.
        let dotted = rule(
            "dotted",
            "C:\\Downloads",
            vec![RuleCondition::Extension(".Pdf".to_string())],
            RuleAction::Notify,
        );
        assert!(dotted.matches("a.pDf", 0));

        // No conditions: never matches.
        let bare = rule("bare", "C:\\Downloads", vec![], RuleAction::Notify);
        assert!(!bare.matches("anything.pdf", 500));
    }

    #[test]
    fn folder_matching_ignores_case_slashes_and_trailing_separators() {
        let r = rule(
            "invoices",
            "C:\\Downloads\\Invoices",
            vec![RuleCondition::Extension("pdf".to_string())],
            RuleAction::Notify,
        );
        assert!(r.folder_matches("c:/downloads/invoices/"));
        assert!(r.folder_matches("C:\\Downloads\\Invoices\\"));
        assert!(r.folder_matches("C:/Downloads/Invoices"));
        assert!(!r.folder_matches("C:\\Downloads\\Other"));
        assert!(!r.folder_matches("C:\\Downloads\\Invoices\\Sub"));

        // Trailing separator on the rule's own side is ignored too.
        let trailing = rule("t", "D:\\Inbox\\", vec![], RuleAction::Notify);
        assert!(trailing.folder_matches("d:/inbox"));
    }

    #[test]
    fn action_labels_are_arabic() {
        let moved = rule(
            "m",
            "C:\\in",
            vec![],
            RuleAction::MoveTo("C:\\Done".to_string()),
        );
        assert_eq!(moved.action_label(), "نقل إلى C:\\Done");
        let tagged = rule("t", "C:\\in", vec![], RuleAction::Tag("urgent".to_string()));
        assert_eq!(tagged.action_label(), "وسم urgent");
        let noted = rule("n", "C:\\in", vec![], RuleAction::Notify);
        assert_eq!(noted.action_label(), "إشعار");
    }

    #[test]
    fn add_rejects_blank_duplicate_and_conditionless_rules() {
        let mut store = RuleStore::default();
        let pdf = vec![RuleCondition::Extension("pdf".to_string())];

        assert!(!store.add(rule("  ", "C:\\in", pdf.clone(), RuleAction::Notify)));
        assert!(!store.add(rule("x", " ", pdf.clone(), RuleAction::Notify)));
        assert!(!store.add(rule("x", "C:\\in", vec![], RuleAction::Notify)));
        assert!(store.rules.is_empty());

        assert!(store.add(rule("My Rule", "C:\\in", pdf.clone(), RuleAction::Notify)));
        assert!(!store.add(rule("my rule", "C:\\other", pdf, RuleAction::Notify)));
        assert_eq!(store.rules.len(), 1);
    }

    #[test]
    fn toggle_remove_and_get_by_name() {
        let mut store = RuleStore::default();
        assert!(store.add(rule(
            "Invoices",
            "C:\\in",
            vec![RuleCondition::Extension("pdf".to_string())],
            RuleAction::Notify,
        )));

        assert_eq!(
            store.get("invoices").map(|r| r.name.as_str()),
            Some("Invoices")
        );
        assert!(store.get("missing").is_none());
        assert!(store.get("invoices").is_some_and(|r| r.enabled));

        assert!(store.toggle("INVOICES"));
        assert!(store.get("Invoices").is_some_and(|r| !r.enabled));
        assert!(!store.toggle("missing"));

        assert!(store.remove("invoices"));
        assert!(store.get("invoices").is_none());
        assert!(!store.remove("invoices"));
    }

    #[test]
    fn matching_returns_only_enabled_rules_that_fit() {
        let mut store = RuleStore::default();
        let pdf = vec![RuleCondition::Extension("pdf".to_string())];
        assert!(store.add(rule("fit", "C:\\in", pdf.clone(), RuleAction::Notify)));
        assert!(store.add(rule("disabled", "C:\\in", pdf.clone(), RuleAction::Notify)));
        assert!(store.toggle("disabled"));
        assert!(store.add(rule(
            "txt",
            "C:\\in",
            vec![RuleCondition::Extension("txt".to_string())],
            RuleAction::Notify,
        )));
        assert!(store.add(rule("elsewhere", "D:\\other", pdf, RuleAction::Notify)));

        let hits: Vec<&str> = store
            .matching("c:/IN/", "a.pdf", 10)
            .iter()
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(hits, vec!["fit"]);
        assert!(store.matching("C:\\in", "a.png", 10).is_empty());
    }

    #[test]
    fn log_run_caps_at_200_and_clear_runs_empties() {
        let mut store = RuleStore::default();
        for at in 0..205 {
            store.log_run(run(at));
        }
        assert_eq!(store.runs.len(), RuleStore::MAX_RUNS);
        assert_eq!(store.runs.first().map(|r| r.at), Some(5));
        assert_eq!(store.runs.last().map(|r| r.at), Some(204));

        store.clear_runs();
        assert!(store.runs.is_empty());
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(RuleStore::FILE_NAME);

        let mut store = RuleStore::default();
        assert!(!store.confirmed);
        store.confirmed = true;
        assert!(store.add(rule(
            "invoices",
            "C:\\Downloads",
            vec![
                RuleCondition::Extension("pdf".to_string()),
                RuleCondition::SizeMin(10),
            ],
            RuleAction::MoveTo("C:\\Done".to_string()),
        )));
        store.log_run(run(42));
        store.save_to(&path).unwrap();

        let loaded = RuleStore::load_from(&path);
        assert!(loaded.confirmed);
        assert_eq!(loaded.rules, store.rules);
        assert_eq!(loaded.runs, store.runs);

        // A missing file loads as an empty store.
        let missing = RuleStore::load_from(&dir.path().join("nope.json"));
        assert!(missing.rules.is_empty() && missing.runs.is_empty());
    }

    #[test]
    fn confirmed_is_off_unless_the_file_says_so() {
        let old: RuleStore = serde_json::from_str(r#"{"rules":[],"runs":[]}"#).unwrap();
        assert!(!old.confirmed);
        let json = serde_json::to_string(&RuleStore {
            confirmed: true,
            ..RuleStore::default()
        })
        .unwrap();
        assert!(json.contains("\"confirmed\":true"), "{json}");
        let back: RuleStore = serde_json::from_str(&json).unwrap();
        assert!(back.confirmed);
    }
}
