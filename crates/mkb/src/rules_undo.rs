//! Undoing the last file move a rule made: the run log records where each moved file went
//! ([`RuleRun::target`]); this module finds that run and moves the file back to where it was.

use std::path::Path;

use crate::rules::RuleStore;

/// Index of the last run in `store.runs` that moved a file (status `"done"`, with a `target`)
/// and hasn't been undone yet.
pub fn last_move_index(store: &RuleStore) -> Option<usize> {
    store.runs.iter().rposition(|run| {
        run.status == "done"
            && run
                .target
                .as_deref()
                .is_some_and(|target| !target.trim().is_empty())
    })
}

/// Moves the file of the last logged move back to its original path and marks that run
/// `"undone"`. Returns the original path, or an Arabic message saying why nothing moved.
pub fn undo_last_move(store: &mut RuleStore) -> Result<String, String> {
    let Some(index) = last_move_index(store) else {
        return Err("لا يوجد نقل سابق يمكن التراجع عنه".to_owned());
    };
    let source = store.runs[index].path.clone();
    let target = store.runs[index].target.clone().unwrap_or_default();
    if Path::new(&source).exists() {
        return Err(format!("تعذّر التراجع: الملف موجود أصلًا في {source}"));
    }
    if !Path::new(&target).exists() {
        return Err(format!("تعذّر التراجع: الملف لم يعد موجودًا في {target}"));
    }
    if let Some(parent) = Path::new(&source).parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    if std::fs::rename(&target, &source).is_err() {
        // Another volume: copy then remove; a failed copy or remove leaves the target in place.
        let copied = std::fs::copy(&target, &source).is_ok();
        if !copied || std::fs::remove_file(&target).is_err() {
            let _ = std::fs::remove_file(&source);
            return Err("تعذّر التراجع عن النقل (الملف مقفل أو لا توجد صلاحية)".to_owned());
        }
    }
    "undone".clone_into(&mut store.runs[index].status);
    Ok(format!("أُرجع الملف إلى {source}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::rules::RuleRun;

    fn moved(from: &Path, to: &Path, at: u64) -> RuleRun {
        RuleRun {
            rule: "r".to_owned(),
            path: from.to_string_lossy().into_owned(),
            action: format!("نقل إلى {}", to.parent().unwrap_or(to).display()),
            status: "done".to_owned(),
            at,
            target: Some(to.to_string_lossy().into_owned()),
        }
    }

    #[test]
    fn undo_moves_the_last_file_back_and_marks_the_run() {
        let dir = tempfile::tempdir().unwrap();
        let from_dir = dir.path().join("in");
        let to_dir = dir.path().join("out");
        std::fs::create_dir_all(&from_dir).unwrap();
        std::fs::create_dir_all(&to_dir).unwrap();
        let from = from_dir.join("a.pdf");
        let to = to_dir.join("a.pdf");
        std::fs::write(&to, b"data").unwrap();

        let mut store = RuleStore::default();
        store.runs.push(moved(&from, &to, 1));
        assert_eq!(last_move_index(&store), Some(0));

        let message = undo_last_move(&mut store).unwrap();
        assert!(message.contains("a.pdf"), "{message}");
        assert_eq!(std::fs::read(&from).unwrap(), b"data");
        assert!(!to.exists());
        assert_eq!(store.runs[0].status, "undone");
        assert_eq!(last_move_index(&store), None);
        assert!(undo_last_move(&mut store).is_err());
    }

    #[test]
    fn undo_skips_to_the_previous_move() {
        let dir = tempfile::tempdir().unwrap();
        let from_dir = dir.path().join("in");
        let to_dir = dir.path().join("out");
        std::fs::create_dir_all(&from_dir).unwrap();
        std::fs::create_dir_all(&to_dir).unwrap();
        let first_from = from_dir.join("first.pdf");
        let first_to = to_dir.join("first.pdf");
        let second_from = from_dir.join("second.pdf");
        let second_to = to_dir.join("second.pdf");
        std::fs::write(&first_to, b"1").unwrap();
        std::fs::write(&second_to, b"2").unwrap();

        let mut store = RuleStore::default();
        store.runs.push(moved(&first_from, &first_to, 1));
        store.runs.push(moved(&second_from, &second_to, 2));
        undo_last_move(&mut store).unwrap();
        assert_eq!(last_move_index(&store), Some(0));
        undo_last_move(&mut store).unwrap();
        assert_eq!(std::fs::read(&first_from).unwrap(), b"1");
        assert_eq!(std::fs::read(&second_from).unwrap(), b"2");
    }

    #[test]
    fn undo_refuses_when_the_original_path_is_taken_or_the_file_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("a.pdf");
        let to = dir.path().join("moved.pdf");
        std::fs::write(&from, b"new file").unwrap();
        std::fs::write(&to, b"old").unwrap();
        let mut store = RuleStore::default();
        store.runs.push(moved(&from, &to, 1));
        assert!(undo_last_move(&mut store).is_err());
        assert_eq!(store.runs[0].status, "done");
        assert_eq!(std::fs::read(&from).unwrap(), b"new file");
        assert_eq!(std::fs::read(&to).unwrap(), b"old");

        std::fs::remove_file(&from).unwrap();
        std::fs::remove_file(&to).unwrap();
        assert!(undo_last_move(&mut store).is_err());
        assert_eq!(store.runs[0].status, "done");
    }

    #[test]
    fn non_move_and_old_runs_are_ignored() {
        let mut store = RuleStore::default();
        store.runs.push(RuleRun {
            rule: "t".to_owned(),
            path: "C:\\in\\x.pdf".to_owned(),
            action: "إشعار".to_owned(),
            status: "done".to_owned(),
            at: 1,
            target: None,
        });
        store.runs.push(RuleRun {
            rule: "m".to_owned(),
            path: "C:\\in\\y.pdf".to_owned(),
            action: "نقل".to_owned(),
            status: "failed".to_owned(),
            at: 2,
            target: Some("C:\\out\\y.pdf".to_owned()),
        });
        assert_eq!(last_move_index(&store), None);
    }

    #[test]
    fn old_logs_without_a_target_deserialize() {
        let run: RuleRun =
            serde_json::from_str(r#"{"rule":"r","path":"p","action":"a","status":"done","at":1}"#)
                .unwrap();
        assert_eq!(run.target, None);
        let encoded = serde_json::to_string(&run).unwrap();
        assert!(!encoded.contains("target"), "{encoded}");
    }
}
