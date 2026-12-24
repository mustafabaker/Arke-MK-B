//! MK-B: pure text helpers for the document-analysis panel and search.
//!
//! No UI, no I/O, no locale: the app wraps the results in its own translated strings. Everything
//! here runs in `cargo test -p arke-mkb` on both Linux and Windows before a release is built.

use std::ops::Range;

/// The recovered table from one `--summary` payload: header cells and body rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// Header cells (padded to the table's width).
    pub headers: Vec<String>,
    /// Body rows (each padded to the table's width).
    pub rows: Vec<Vec<String>>,
    /// 1-based page number, when DocNano reported it.
    pub page: Option<u64>,
}

/// The last `max` bytes of `text`, stopping on a UTF-8 character boundary.
pub fn tail_slice(text: &str, max: usize) -> &str {
    let text = text.trim();
    let mut start = text.len().saturating_sub(max);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// A prefix of `text` of at most `max` bytes on a UTF-8 character boundary, when truncation is
/// needed. `None` means `text` fits as it is.
pub fn cap_prefix(text: &str, max: usize) -> Option<&str> {
    if text.len() <= max {
        return None;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    Some(&text[..end])
}

/// One table cell as plain text: pipes escaped, newlines flattened.
pub fn table_cell(value: &serde_json::Value) -> String {
    let text = value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned);
    text.replace('|', "\\|")
        .replace(['\n', '\r'], " ")
        .trim()
        .to_owned()
}

/// Recovers the tables of a DocNano `--summary` payload, keeping cell order.
pub fn tables_from_summary(payload: &serde_json::Value) -> Vec<Table> {
    let Some(tables) = payload.get("tables").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for table in tables {
        let headers: Vec<String> = table
            .get("headers")
            .and_then(|v| v.as_array())
            .map_or_else(Vec::new, |cells| cells.iter().map(table_cell).collect());
        let rows: Vec<Vec<String>> =
            table
                .get("rows")
                .and_then(|v| v.as_array())
                .map_or_else(Vec::new, |rows| {
                    rows.iter()
                        .map(|row| {
                            row.as_array().map_or_else(Vec::new, |cells| {
                                cells.iter().map(table_cell).collect()
                            })
                        })
                        .collect()
                });
        if headers.is_empty() && rows.is_empty() {
            continue;
        }
        let width = headers
            .len()
            .max(rows.iter().map(Vec::len).max().unwrap_or(0));
        let mut headers = headers;
        headers.resize(width, String::new());
        let rows = rows
            .into_iter()
            .map(|mut row| {
                row.resize(width, String::new());
                row
            })
            .collect();
        let page = table
            .get("page")
            .and_then(serde_json::Value::as_u64)
            .filter(|page| *page > 0);
        out.push(Table {
            headers,
            rows,
            page,
        });
    }
    out
}

/// The `text` field of a DocNano `--summary` payload, or `None`.
pub fn summary_text(payload: &serde_json::Value) -> Option<&str> {
    payload.get("text").and_then(|v| v.as_str())
}

/// The width and height an image is scaled down to, keeping its aspect ratio, so the longest side
/// is at most `max_side`. Returns the original size when it already fits.
pub fn image_downscale_dimensions(width: u32, height: u32, max_side: u32) -> (u32, u32) {
    if width == 0 || height == 0 || max_side == 0 || (width <= max_side && height <= max_side) {
        return (width, height);
    }
    let scale = max_side as f32 / width.max(height) as f32;
    (
        (width as f32 * scale).round().max(1.0) as u32,
        (height as f32 * scale).round().max(1.0) as u32,
    )
}

/// Validates a DocNano `--pages` range such as `1-3` or `1,4,7`. Empty means all pages.
/// Rejects zero, reversed ranges, junk and absurd numbers before they reach the CLI.
pub fn valid_page_range(spec: &str) -> bool {
    let spec = spec.trim();
    if spec.is_empty() {
        return true;
    }
    spec.split(',').all(|part| {
        let part = part.trim();
        let mut bounds = part.split('-');
        let Ok(first) = bounds.next().unwrap_or("").trim().parse::<u32>() else {
            return false;
        };
        if first == 0 {
            return false;
        }
        match bounds.next() {
            None => true,
            Some(last) => {
                if bounds.next().is_some() {
                    return false;
                }
                let Ok(last) = last.trim().parse::<u32>() else {
                    return false;
                };
                last >= first
            }
        }
    })
}

/// Every occurrence of `query` in `text`, case-insensitively when lowercasing keeps byte lengths
/// (true for Arabic and ASCII); exact otherwise so the offsets stay valid.
pub fn match_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    let needle = query.to_lowercase();
    let (haystack, needle) = if lower.len() == text.len() {
        (lower.as_str(), needle.as_str())
    } else {
        (text, query)
    };
    haystack
        .match_indices(needle)
        .map(|(start, hit)| start..start + hit.len())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cap_and_tail_respect_utf8_boundaries() {
        let arabic = "مرحبا بالعالم";
        assert_eq!(cap_prefix(arabic, 100), None);
        let cut = cap_prefix(arabic, 10).unwrap();
        assert!(arabic.starts_with(cut));
        assert!(cut.len() <= 10);
        assert_eq!(cap_prefix(arabic, 1), Some(""));
        assert_eq!(tail_slice("  abc  ", 3), "abc");

        // U+FFFD is three UTF-8 bytes, the character that broke cp1252 on Windows.
        let broken = "a\u{fffd}b";
        assert_eq!(cap_prefix(broken, 4), Some("a\u{fffd}"));
        assert_eq!(tail_slice(broken, 2), "b");
    }

    #[test]
    fn search_finds_arabic_and_ascii() {
        assert_eq!(match_ranges("hello HELLO", "hello"), vec![0..5, 6..11]);
        assert_eq!(
            match_ranges("سجلات السجل", "السجل"),
            vec!["سجلات ".len().."سجلات السجل".len()]
        );
        assert!(match_ranges("نص", "   ").is_empty());
        assert!(match_ranges("نص", "لا يوجد").is_empty());
        // Overlapping matches are skipped (match_indices is non-overlapping).
        assert_eq!(match_ranges("aaa", "aa"), vec![0..2]);
    }

    #[test]
    fn tables_keep_cell_order_and_pad_rows() {
        let payload = json!({
            "text": "...",
            "tables": [
                {
                    "page": 3,
                    "headers": ["Layer", "Complexity"],
                    "rows": [
                        ["Self-Attention", "O(n|2)"],
                        ["Recurrent"]
                    ]
                },
                { "headers": [], "rows": [] }
            ]
        });
        assert_eq!(summary_text(&payload), Some("..."));
        let tables = tables_from_summary(&payload);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].page, Some(3));
        assert_eq!(tables[0].headers, vec!["Layer", "Complexity"]);
        assert_eq!(tables[0].rows[0], vec!["Self-Attention", "O(n\\|2)"]);
        assert_eq!(tables[0].rows[1], vec!["Recurrent", ""]);
    }

    #[test]
    fn summary_without_tables_is_handled() {
        assert!(tables_from_summary(&json!({"text": "plain"})).is_empty());
        assert_eq!(summary_text(&json!({"text": "plain"})), Some("plain"));
        assert_eq!(table_cell(&json!(null)), "null");
    }
    #[test]
    fn image_downscale_keeps_aspect_ratio() {
        assert_eq!(image_downscale_dimensions(4000, 3000, 1600), (1600, 1200));
        assert_eq!(image_downscale_dimensions(800, 600, 1600), (800, 600));
        assert_eq!(image_downscale_dimensions(100, 100_000, 1000), (1, 1000));
        assert_eq!(image_downscale_dimensions(0, 0, 1600), (0, 0));
    }
    #[test]
    fn page_range_accepts_ranges_and_rejects_junk() {
        for good in ["", "   ", "1", "1-3", "1,4,7", "2-2", " 1 - 3 , 5 "] {
            assert!(valid_page_range(good), "{good}");
        }
        for bad in [
            "0",
            "1-0",
            "3-1",
            "abc",
            "-1",
            "1,,2",
            "1,",
            ",1",
            "999999999999",
            "1;2",
        ] {
            assert!(!valid_page_range(bad), "{bad}");
        }
    }
}
