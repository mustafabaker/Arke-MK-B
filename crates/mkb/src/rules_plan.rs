//! Rules planning: what each enabled rule would do to the files of a folder, worked out without
//! touching the disk. The app's watcher only carries out the plan.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::rules::{RuleAction, RuleStore};

/// One action a rule would take on a file, as worked out by [`plan`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedAction {
    /// Name of the rule that matched.
    pub rule: String,
    /// Full path of the file the rule matched (folder + file name).
    pub source: PathBuf,
    /// What the rule does.
    pub action: RuleAction,
    /// For MoveTo: the destination file path (see [`destination`]); None for Tag/Notify.
    pub target: Option<PathBuf>,
}

/// The key a path is compared by: `/` read as `\`, trailing separators dropped, lowercased.
fn key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// `dest_folder` + `file_name`, made unique among `taken` (lower-cased full paths already in use,
/// or about to be): when the path is taken, insert " (2)", " (3)", ... before the extension:
/// "a.pdf" -> "a (2).pdf", "notes" -> "notes (2)". Returns the chosen path (dest_folder kept as
/// given).
pub fn destination(dest_folder: &Path, file_name: &str, taken: &BTreeSet<String>) -> PathBuf {
    let plain = dest_folder.join(file_name);
    if !taken.contains(&key(&plain)) {
        return plain;
    }

    let path = Path::new(file_name);
    let stem = path.file_stem().map_or_else(
        || file_name.to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().into_owned());

    let mut number: u64 = 2;
    loop {
        let renamed = match extension.as_deref() {
            Some(ext) => format!("{stem} ({number}).{ext}"),
            None => format!("{stem} ({number})"),
        };
        let candidate = dest_folder.join(renamed);
        if !taken.contains(&key(&candidate)) {
            return candidate;
        }
        number += 1;
    }
}

/// Plans actions for `entries` (file name, size in bytes) found directly in `folder`:
/// - only enabled rules that match the folder and the entry (use [`RuleStore::matching`]),
/// - the FIRST matching rule (in store order) for an entry wins; one action per entry at most,
/// - entries whose full path (`folder.join(name)`) is in `handled` are skipped,
/// - entries that are name-empty, are skipped,
/// - Tag actions are only planned when the tag is non-empty (trimmed); MoveTo only when the
///   destination folder is non-empty after trim.
/// - For MoveTo, the destination path is computed with [`destination`] against all destinations
///   already chosen in this plan plus `existing` (full paths already on disk, any case). Insert
///   every chosen source path (and destination) into a mutable working set as you go so two
///   entries never pick the same destination.
///
/// The result keeps the order of `entries`.
pub fn plan(
    store: &RuleStore,
    folder: &Path,
    entries: &[(String, u64)],
    handled: &BTreeSet<PathBuf>,
    existing: &BTreeSet<String>,
) -> Vec<PlannedAction> {
    if !store.confirmed {
        return Vec::new();
    }
    let blocked: BTreeSet<String> = handled
        .iter()
        .map(|path| key(path))
        .chain(existing.iter().map(|path| key(Path::new(path))))
        .collect();
    let mut working = blocked.clone();
    let folder_text = folder.to_string_lossy();
    let mut planned = Vec::new();

    for (file_name, size) in entries {
        if file_name.trim().is_empty() {
            continue;
        }
        let source = folder.join(file_name);
        if blocked.contains(&key(&source)) {
            continue;
        }
        let Some(rule) = store
            .matching(&folder_text, file_name, *size)
            .first()
            .copied()
        else {
            continue;
        };

        match &rule.action {
            RuleAction::MoveTo(dest) => {
                let dest = dest.trim();
                if dest.is_empty() {
                    continue;
                }
                working.insert(key(&source));
                let target = destination(Path::new(dest), file_name, &working);
                working.insert(key(&target));
                planned.push(PlannedAction {
                    rule: rule.name.clone(),
                    source,
                    action: rule.action.clone(),
                    target: Some(target),
                });
            }
            RuleAction::Tag(tag) => {
                if tag.trim().is_empty() {
                    continue;
                }
                working.insert(key(&source));
                planned.push(PlannedAction {
                    rule: rule.name.clone(),
                    source,
                    action: rule.action.clone(),
                    target: None,
                });
            }
            RuleAction::Notify => {
                working.insert(key(&source));
                planned.push(PlannedAction {
                    rule: rule.name.clone(),
                    source,
                    action: rule.action.clone(),
                    target: None,
                });
            }
        }
    }

    planned
}

/// All distinct tags that rules in `store` would add to files landing in `folder` for an entry
/// named `file_name` of `size` (enabled rules only, in store order, trimmed, empty skipped).
pub fn tags_for(store: &RuleStore, folder: &Path, file_name: &str, size: u64) -> Vec<String> {
    let folder_text = folder.to_string_lossy();
    let mut tags = Vec::new();
    for rule in store.matching(&folder_text, file_name, size) {
        if let RuleAction::Tag(raw) = &rule.action {
            let tag = raw.trim();
            if !tag.is_empty() && !tags.iter().any(|known| known == tag) {
                tags.push(tag.to_string());
            }
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Rule, RuleCondition};

    fn pdf_rule(name: &str, folder: &str, action: RuleAction) -> Rule {
        Rule {
            name: name.to_string(),
            folder: folder.to_string(),
            conditions: vec![RuleCondition::Extension("pdf".to_string())],
            action,
            enabled: true,
        }
    }

    fn store_of(rules: Vec<Rule>) -> RuleStore {
        RuleStore {
            confirmed: true,
            rules,
            runs: Vec::new(),
        }
    }

    fn entries(list: &[(&str, u64)]) -> Vec<(String, u64)> {
        list.iter()
            .map(|(name, size)| ((*name).to_string(), *size))
            .collect()
    }

    #[test]
    fn destination_returns_free_name_as_is_and_keeps_folder() {
        let taken = BTreeSet::new();
        assert_eq!(
            destination(Path::new(r"C:\Done"), "a.pdf", &taken),
            Path::new(r"C:\Done").join("a.pdf")
        );
        assert_eq!(
            destination(Path::new(r"relative\out"), "notes", &taken),
            Path::new(r"relative\out").join("notes")
        );
        assert_eq!(
            destination(Path::new(r"D:\Archive\2026"), "photo.jpg", &taken),
            Path::new(r"D:\Archive\2026").join("photo.jpg")
        );
    }

    #[test]
    fn destination_numbers_taken_names_before_the_extension() {
        let done = Path::new(r"C:\Done");
        let mut taken = BTreeSet::new();

        taken.insert(key(Path::new(r"C:\Done\a.pdf")));
        assert_eq!(
            destination(done, "a.pdf", &taken),
            Path::new(r"C:\Done").join("a (2).pdf")
        );

        // Case and slash differences still count as taken.
        taken.insert(key(Path::new(r"c:/done/a (2).PDF")));
        assert_eq!(
            destination(done, "a.pdf", &taken),
            Path::new(r"C:\Done").join("a (3).pdf")
        );

        // No extension: the number goes at the end.
        taken.insert(key(Path::new(r"C:\Done\notes")));
        assert_eq!(
            destination(done, "notes", &taken),
            Path::new(r"C:\Done").join("notes (2)")
        );

        // Only the last dot starts the extension.
        taken.insert(key(Path::new(r"C:\Done\data.tar.gz")));
        assert_eq!(
            destination(done, "data.tar.gz", &taken),
            Path::new(r"C:\Done").join("data.tar (2).gz")
        );
    }

    #[test]
    fn plan_ignores_disabled_rules_and_other_folders() {
        let mut disabled = pdf_rule("off", r"C:\Downloads", RuleAction::Notify);
        disabled.enabled = false;
        let store = store_of(vec![
            disabled,
            pdf_rule("elsewhere", r"D:\Downloads", RuleAction::Notify),
        ]);

        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 10)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert!(planned.is_empty());
    }

    #[test]
    fn plan_first_matching_rule_in_store_order_wins() {
        let store = store_of(vec![
            pdf_rule("first", r"C:\Downloads", RuleAction::Tag("one".to_string())),
            pdf_rule("second", r"C:\Downloads", RuleAction::Notify),
        ]);

        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 10)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert_eq!(
            planned,
            vec![PlannedAction {
                rule: "first".to_string(),
                source: Path::new(r"C:\Downloads").join("a.pdf"),
                action: RuleAction::Tag("one".to_string()),
                target: None,
            }]
        );
    }

    #[test]
    fn plan_skips_handled_paths_and_empty_names() {
        let store = store_of(vec![pdf_rule(
            "notify",
            r"C:\Downloads",
            RuleAction::Notify,
        )]);

        let mut handled = BTreeSet::new();
        handled.insert(PathBuf::from(r"c:/downloads/A.PDF"));

        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 1), ("", 1), ("   ", 1), ("b.pdf", 2)]),
            &handled,
            &BTreeSet::new(),
        );
        assert_eq!(
            planned,
            vec![PlannedAction {
                rule: "notify".to_string(),
                source: Path::new(r"C:\Downloads").join("b.pdf"),
                action: RuleAction::Notify,
                target: None,
            }]
        );
    }

    #[test]
    fn plan_skips_sources_already_on_disk() {
        let store = store_of(vec![pdf_rule(
            "notify",
            r"C:\Downloads",
            RuleAction::Notify,
        )]);
        let mut existing = BTreeSet::new();
        existing.insert(r"c:/downloads/A.pdf".to_string());

        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 1)]),
            &BTreeSet::new(),
            &existing,
        );
        assert!(planned.is_empty());
    }

    #[test]
    fn plan_moveto_picks_unique_destinations_for_same_named_entries() {
        let store = store_of(vec![pdf_rule(
            "move",
            r"C:\Downloads",
            RuleAction::MoveTo(r"C:\Done".to_string()),
        )]);

        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 1), ("a.pdf", 2)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert_eq!(
            planned,
            vec![
                PlannedAction {
                    rule: "move".to_string(),
                    source: Path::new(r"C:\Downloads").join("a.pdf"),
                    action: RuleAction::MoveTo(r"C:\Done".to_string()),
                    target: Some(Path::new(r"C:\Done").join("a.pdf")),
                },
                PlannedAction {
                    rule: "move".to_string(),
                    source: Path::new(r"C:\Downloads").join("a.pdf"),
                    action: RuleAction::MoveTo(r"C:\Done".to_string()),
                    target: Some(Path::new(r"C:\Done").join("a (2).pdf")),
                },
            ]
        );
    }

    #[test]
    fn plan_moveto_avoids_destinations_already_on_disk() {
        let mut existing = BTreeSet::new();
        existing.insert(r"C:\Done\A.PDF".to_string());
        let store = store_of(vec![pdf_rule(
            "move",
            r"C:\Downloads",
            RuleAction::MoveTo(r"  C:\Done  ".to_string()),
        )]);

        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 1), ("b.pdf", 1)]),
            &BTreeSet::new(),
            &existing,
        );
        assert_eq!(
            planned.iter().map(|p| p.target.clone()).collect::<Vec<_>>(),
            vec![
                Some(Path::new(r"C:\Done").join("a (2).pdf")),
                Some(Path::new(r"C:\Done").join("b.pdf")),
            ]
        );
    }

    #[test]
    fn plan_moveto_with_blank_destination_is_skipped_without_fallback() {
        let store = store_of(vec![
            pdf_rule(
                "blank-move",
                r"C:\Downloads",
                RuleAction::MoveTo("   ".to_string()),
            ),
            pdf_rule("later", r"C:\Downloads", RuleAction::Notify),
        ]);

        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 1)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert!(planned.is_empty());
    }

    #[test]
    fn plan_tag_with_empty_tag_is_skipped_and_valid_tag_has_no_target() {
        let blank = store_of(vec![
            pdf_rule(
                "blank-tag",
                r"C:\Downloads",
                RuleAction::Tag(" \t ".to_string()),
            ),
            pdf_rule("later", r"C:\Downloads", RuleAction::Notify),
        ]);
        let planned = plan(
            &blank,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 1)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert!(planned.is_empty());

        let tagged = store_of(vec![pdf_rule(
            "urgent",
            r"C:\Downloads",
            RuleAction::Tag("urgent".to_string()),
        )]);
        let planned = plan(
            &tagged,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 1)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert_eq!(
            planned,
            vec![PlannedAction {
                rule: "urgent".to_string(),
                source: Path::new(r"C:\Downloads").join("a.pdf"),
                action: RuleAction::Tag("urgent".to_string()),
                target: None,
            }]
        );
    }

    #[test]
    fn plan_notify_is_planned_with_no_target() {
        let store = store_of(vec![pdf_rule("ping", r"C:\Downloads", RuleAction::Notify)]);
        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("a.pdf", 1)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert_eq!(planned.len(), 1);
        assert_eq!(planned[0].rule, "ping");
        assert_eq!(planned[0].action, RuleAction::Notify);
        assert_eq!(planned[0].target, None);
        assert_eq!(planned[0].source, Path::new(r"C:\Downloads").join("a.pdf"));
    }

    #[test]
    fn plan_does_nothing_until_confirmed() {
        let mut store = store_of(vec![pdf_rule("ping", r"C:\Downloads", RuleAction::Notify)]);
        store.confirmed = false;
        let folder = Path::new(r"C:\Downloads");
        let planned = plan(
            &store,
            folder,
            &entries(&[("a.pdf", 1)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert!(planned.is_empty(), "{planned:?}");
        store.confirmed = true;
        let planned = plan(
            &store,
            folder,
            &entries(&[("a.pdf", 1)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        assert_eq!(planned.len(), 1);
    }

    #[test]
    fn plan_preserves_the_order_of_entries() {
        let store = store_of(vec![
            Rule {
                name: "pdf-move".to_string(),
                folder: r"C:\Downloads".to_string(),
                conditions: vec![RuleCondition::Extension("pdf".to_string())],
                action: RuleAction::MoveTo(r"C:\Done".to_string()),
                enabled: true,
            },
            Rule {
                name: "txt-tag".to_string(),
                folder: r"C:\Downloads".to_string(),
                conditions: vec![RuleCondition::Extension("txt".to_string())],
                action: RuleAction::Tag("text".to_string()),
                enabled: true,
            },
            Rule {
                name: "log-notify".to_string(),
                folder: r"C:\Downloads".to_string(),
                conditions: vec![RuleCondition::Extension("log".to_string())],
                action: RuleAction::Notify,
                enabled: true,
            },
        ]);

        let planned = plan(
            &store,
            Path::new(r"C:\Downloads"),
            &entries(&[("c.pdf", 1), ("a.txt", 2), ("b.log", 3), ("d.png", 4)]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        );
        let names: Vec<&str> = planned
            .iter()
            .map(|p| {
                p.source
                    .file_name()
                    .unwrap_or_default()
                    .to_str()
                    .unwrap_or_default()
            })
            .collect();
        assert_eq!(names, vec!["c.pdf", "a.txt", "b.log"]);
        assert_eq!(
            planned.iter().map(|p| p.rule.as_str()).collect::<Vec<_>>(),
            vec!["pdf-move", "txt-tag", "log-notify"]
        );
        assert_eq!(planned[0].target, Some(Path::new(r"C:\Done").join("c.pdf")));
        assert_eq!(planned[1].target, None);
        assert_eq!(planned[2].target, None);
    }

    #[test]
    fn tags_for_collects_distinct_trimmed_tags_in_store_order() {
        let mut off = pdf_rule(
            "hidden",
            r"C:\Downloads",
            RuleAction::Tag("hidden".to_string()),
        );
        off.enabled = false;
        let store = store_of(vec![
            pdf_rule(
                "first",
                r"C:\Downloads",
                RuleAction::Tag("  urgent  ".to_string()),
            ),
            pdf_rule(
                "duplicate",
                r"C:\Downloads",
                RuleAction::Tag("urgent".to_string()),
            ),
            pdf_rule("blank", r"C:\Downloads", RuleAction::Tag("   ".to_string())),
            pdf_rule("notice", r"C:\Downloads", RuleAction::Notify),
            off,
            pdf_rule(
                "elsewhere",
                r"D:\Downloads",
                RuleAction::Tag("other".to_string()),
            ),
            Rule {
                name: "text".to_string(),
                folder: r"C:\Downloads".to_string(),
                conditions: vec![RuleCondition::Extension("txt".to_string())],
                action: RuleAction::Tag("text".to_string()),
                enabled: true,
            },
            pdf_rule(
                "second",
                r"C:\Downloads",
                RuleAction::Tag("later".to_string()),
            ),
        ]);

        assert_eq!(
            tags_for(&store, Path::new(r"C:\Downloads"), "a.pdf", 10),
            vec!["urgent".to_string(), "later".to_string()]
        );
        assert_eq!(
            tags_for(&store, Path::new(r"c:/downloads/"), "a.pdf", 10),
            vec!["urgent".to_string(), "later".to_string()]
        );
        assert!(tags_for(&store, Path::new(r"C:\Downloads"), "a.png", 10).is_empty());
        assert_eq!(
            tags_for(&store, Path::new(r"C:\Downloads"), "a.txt", 10),
            vec!["text".to_string()]
        );
    }
}
