//! Formatting a folder listing as plain text for pasting elsewhere: the file names alone (one
//! per line), without extensions, or a tab-separated table that lands in spreadsheet columns.

/// One row of a copied listing. `modified` is already formatted by the caller (the app's own
/// date style); empty when the time is unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameRow {
    /// File or folder name, as listed.
    pub name: String,
    /// Whether this is a folder.
    pub is_dir: bool,
    /// Whether this is a link (symlink or junction).
    pub is_link: bool,
    /// Size in bytes; 0 for folders and links.
    pub size: u64,
    /// Modified time, formatted by the caller; empty when unknown.
    pub modified: String,
    /// Full path, as shown to the user.
    pub path: String,
}

/// The file names, one per line, in the order given.
pub fn names_text(rows: &[NameRow]) -> String {
    rows.iter()
        .map(|row| row.name.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The file names without their extension, one per line. Folders and links keep their whole
/// name; a leading-dot name (`.hidden`) has no extension and also keeps its name.
pub fn names_without_extension(rows: &[NameRow]) -> String {
    rows.iter()
        .map(|row| {
            if row.is_dir || row.is_link {
                row.name.as_str()
            } else {
                stem(&row.name)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The listing as a tab-separated table with a header row: `Name`, `Size`, `Type`, `Modified`,
/// `Path`. Pasting it into Excel (or any spreadsheet) puts each field in its own column.
/// Tabs and line breaks inside a field become spaces.
pub fn table_tsv(rows: &[NameRow]) -> String {
    let mut out = String::from("Name\tSize\tType\tModified\tPath");
    for row in rows {
        out.push('\n');
        out.push_str(&clean(&row.name));
        out.push('\t');
        out.push_str(&row.size.to_string());
        out.push('\t');
        out.push_str(&type_label(row));
        out.push('\t');
        out.push_str(&clean(&row.modified));
        out.push('\t');
        out.push_str(&clean(&row.path));
    }
    out
}

/// What a row is, for the `Type` column: `Folder`, `Link`, the file extension (lowercase, no
/// dot), or `File` when the name has none.
pub fn type_label(row: &NameRow) -> String {
    if row.is_dir {
        return "Folder".to_owned();
    }
    if row.is_link {
        return "Link".to_owned();
    }
    match row.name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < row.name.len() => {
            row.name[dot + 1..].to_ascii_lowercase()
        }
        _ => "File".to_owned(),
    }
}

/// `name` without its last extension (`a.tar.gz` -> `a.tar`); the whole name when there is no
/// extension, the dot leads it (`.hidden`), or it ends the name (`a.`).
fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => &name[..dot],
        _ => name,
    }
}

/// A field with tabs and line breaks replaced by spaces, so one row stays one line.
fn clean(field: &str) -> String {
    field
        .chars()
        .map(|c| {
            if c == '\t' || c == '\r' || c == '\n' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str) -> NameRow {
        NameRow {
            name: name.to_owned(),
            is_dir: false,
            is_link: false,
            size: 0,
            modified: String::new(),
            path: name.to_owned(),
        }
    }

    #[test]
    fn names_keep_the_given_order() {
        let rows = vec![row("b.txt"), row("a.pdf"), row("ملف.txt")];
        assert_eq!(names_text(&rows), "b.txt\na.pdf\nملف.txt");
        assert_eq!(names_text(&[]), "");
    }

    #[test]
    fn without_extension_keeps_folders_links_and_dotfiles() {
        let mut folder = row("dir.v2");
        folder.is_dir = true;
        let mut link = row("link.lnk");
        link.is_link = true;
        let rows = vec![
            row("a.tar.gz"),
            row("b.pdf"),
            row(".hidden"),
            row("noext"),
            row("trailing."),
            folder,
            link,
        ];
        assert_eq!(
            names_without_extension(&rows),
            "a.tar\nb\n.hidden\nnoext\ntrailing.\ndir.v2\nlink.lnk"
        );
    }

    #[test]
    fn table_has_a_header_and_one_line_per_row() {
        let mut file = row("a\tb.pdf");
        file.size = 1536;
        file.modified = "2026-12-21 09:43".to_owned();
        file.path = "C:\\in\\a b.pdf".to_owned();
        let mut folder = row("docs");
        folder.is_dir = true;
        folder.path = "C:\\in\\docs".to_owned();
        let text = table_tsv(&[file, folder]);
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("Name\tSize\tType\tModified\tPath"));
        assert_eq!(
            lines.next(),
            Some("a b.pdf\t1536\tpdf\t2026-12-21 09:43\tC:\\in\\a b.pdf")
        );
        assert_eq!(lines.next(), Some("docs\t0\tFolder\t\tC:\\in\\docs"));
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn table_of_nothing_is_the_header_only() {
        assert_eq!(table_tsv(&[]), "Name\tSize\tType\tModified\tPath");
    }

    #[test]
    fn type_labels_cover_folders_links_and_extensions() {
        let mut folder = row("d");
        folder.is_dir = true;
        let mut link = row("l.pdf");
        link.is_link = true;
        assert_eq!(type_label(&folder), "Folder");
        assert_eq!(type_label(&link), "Link");
        assert_eq!(type_label(&row("Photo.JPEG")), "jpeg");
        assert_eq!(type_label(&row("README")), "File");
        assert_eq!(type_label(&row(".gitignore")), "File");
    }

    #[test]
    fn clean_replaces_tabs_and_newlines() {
        assert_eq!(clean("a\tb\nc\rd"), "a b c d");
        assert_eq!(clean("plain"), "plain");
    }
}
