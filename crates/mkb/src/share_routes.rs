//! Routing for the built-in local HTTP share (port 53318): pure helpers saying what each request answers, the HTML index page and the download headers. The server itself (sockets) lives in the app.

/// One entry in the shared folder: a file, or a directory shown without a download link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareEntry {
    /// File name only (no path).
    pub name: String,
    /// Whether this entry is a directory.
    pub is_dir: bool,
    /// Size in bytes (not shown for directories).
    pub size: u64,
}

/// What a single request to the local HTTP share should be answered with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// GET / : the HTML list of shared files.
    List,
    /// GET /f/<name> : the bytes of this shared file. `name` is percent-decoded.
    Download(String),
    /// Anything that could escape the shared folder ("..", backslash, leading slash, NUL, names that are empty after decoding) or a non-GET/HEAD method.
    Forbidden,
    /// Unknown path or bad percent-encoding.
    NotFound,
}

/// Decides what a request answers, from its method and request-target.
///
/// Only the exact methods `"GET"` and `"HEAD"` are accepted; anything else is
/// [`Route::Forbidden`]. The part of `target` from the first `'?'` onward is
/// ignored. `"/"` is [`Route::List`]; `"/f/<name>"` is [`Route::Download`]
/// with the percent-decoded name, unless that name could escape the shared
/// folder (see the crate docs on decoding below), in which case it is
/// [`Route::Forbidden`]. Everything else is [`Route::NotFound`].
pub fn route(method: &str, target: &str) -> Route {
    if method != "GET" && method != "HEAD" {
        return Route::Forbidden;
    }
    let path = target.split('?').next().unwrap_or(target);
    if path == "/" {
        return Route::List;
    }
    let Some(rest) = path.strip_prefix("/f/") else {
        return Route::NotFound;
    };
    if rest.is_empty() {
        return Route::NotFound;
    }
    let Some(name) = percent_decode(rest) else {
        return Route::NotFound;
    };
    if name.is_empty() {
        return Route::NotFound;
    }
    if is_forbidden_name(&name) {
        return Route::Forbidden;
    }
    Route::Download(name)
}

/// Whether a decoded file name could escape the shared folder. Hidden files
/// are allowed; only `"."` and `".."` as the whole name are forbidden, along
/// with any name containing `'/'`, `'\\'`, `':'` or a NUL character.
fn is_forbidden_name(name: &str) -> bool {
    name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.contains('\0')
}

/// The URL path under which the file `name` is served: `"/f/"` followed by
/// the percent-encoded name.
pub fn file_url(name: &str) -> String {
    format!("/f/{}", crate::share::percent_encode(name))
}

/// Percent-decodes `s`: each `%XX` (two hex digits, either case) becomes the
/// byte it names, and every other byte passes through unchanged (so `'+'`
/// stays `'+'`, it is not a space). Returns `None` for an invalid `%`
/// sequence or when the decoded bytes are not valid UTF-8.
pub fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0_usize;
    while let Some(&byte) = bytes.get(i) {
        if byte == b'%' {
            let hi = hex_value(*bytes.get(i + 1)?)?;
            let lo = hex_value(*bytes.get(i + 2)?)?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Value of one hex digit byte, or `None` when it is not a hex digit.
fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Escapes the five HTML-special characters in `s`:
/// `&` → `&amp;`, `<` → `&lt;`, `>` → `&gt;`, `"` → `&quot;`, `'` → `&#39;`.
pub fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Human-friendly size: `"N B"` below 1024 bytes, otherwise KB/MB/GB with
/// one decimal on a 1024 base (for example 1536 → `"1.5 KB"`).
fn human_size(size: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * KB;
    const GB: u64 = MB * KB;
    if size < KB {
        format!("{size} B")
    } else if size < MB {
        format!("{:.1} KB", size as f64 / KB as f64)
    } else if size < GB {
        format!("{:.1} MB", size as f64 / MB as f64)
    } else {
        format!("{:.1} GB", size as f64 / GB as f64)
    }
}

/// A complete minimal HTML5 index page (UTF-8, `lang="ar" dir="rtl"`) listing
/// `entries` in the given order under the escaped `title`. Files are links to
/// [`file_url`] followed by their human-friendly size; directories are plain
/// text names followed by `"/"`, with no link and no size. An empty list
/// shows the paragraph `لا توجد ملفات` instead of the list.
pub fn html_index(entries: &[ShareEntry], title: &str) -> String {
    let title = html_escape(title);
    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"ar\" dir=\"rtl\">\n<head>\n<meta charset=\"utf-8\">\n<title>");
    out.push_str(&title);
    out.push_str("</title>\n</head>\n<body>\n<h1>");
    out.push_str(&title);
    out.push_str("</h1>\n");
    if entries.is_empty() {
        out.push_str("<p>لا توجد ملفات</p>\n");
    } else {
        out.push_str("<ul>\n");
        for entry in entries {
            if entry.is_dir {
                out.push_str("<li>");
                out.push_str(&html_escape(&entry.name));
                out.push_str("/</li>\n");
            } else {
                out.push_str("<li><a href=\"");
                out.push_str(&file_url(&entry.name));
                out.push_str("\">");
                out.push_str(&html_escape(&entry.name));
                out.push_str("</a> ");
                out.push_str(&human_size(entry.size));
                out.push_str("</li>\n");
            }
        }
        out.push_str("</ul>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// The `Content-Disposition` header value for downloading `name`:
/// `attachment; filename="<ascii fallback>"; filename*=UTF-8''<encoded>`.
///
/// The ASCII fallback replaces every character outside `0x20..=0x7e`, plus
/// `'"'` and `'\\'`, with `'_'`. The RFC 5987 `filename*` value percent-encodes
/// the name (space → `%20`); it uses [`crate::share::percent_encode`], which
/// already encodes `'`, `(`, `)` and `*` along with every other non-unreserved
/// byte, so the strict encoding comes out the same.
pub fn content_disposition(name: &str) -> String {
    let fallback: String = name
        .chars()
        .map(|ch| {
            if ('\u{20}'..='\u{7e}').contains(&ch) && ch != '"' && ch != '\\' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    format!(
        "attachment; filename=\"{fallback}\"; filename*=UTF-8''{}",
        crate::share::percent_encode(name)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, is_dir: bool, size: u64) -> ShareEntry {
        ShareEntry {
            name: name.to_string(),
            is_dir,
            size,
        }
    }

    #[test]
    fn route_get_root_is_list() {
        assert_eq!(route("GET", "/"), Route::List);
    }

    #[test]
    fn route_head_root_is_list() {
        assert_eq!(route("HEAD", "/"), Route::List);
    }

    #[test]
    fn route_download_percent_decodes_the_name() {
        assert_eq!(
            route("GET", "/f/a%20b.pdf"),
            Route::Download("a b.pdf".to_string())
        );
        assert_eq!(
            route("HEAD", "/f/a%20b.pdf"),
            Route::Download("a b.pdf".to_string())
        );
    }

    #[test]
    fn route_plus_stays_plus() {
        assert_eq!(
            route("GET", "/f/a+b.txt"),
            Route::Download("a+b.txt".to_string())
        );
        assert_eq!(percent_decode("a+b"), Some("a+b".to_string()));
    }

    #[test]
    fn route_ignores_the_query() {
        assert_eq!(route("GET", "/?x=1"), Route::List);
        assert_eq!(
            route("GET", "/f/a.txt?x=1&y=2"),
            Route::Download("a.txt".to_string())
        );
    }

    #[test]
    fn route_traversal_is_forbidden() {
        assert_eq!(route("GET", "/f/..%2Fsecret"), Route::Forbidden);
        assert_eq!(route("GET", "/f/.."), Route::Forbidden);
        assert_eq!(route("GET", "/f/%2e%2e"), Route::Forbidden);
        assert_eq!(route("GET", "/f/."), Route::Forbidden);
        assert_eq!(route("GET", "/f/a%5Cb.txt"), Route::Forbidden);
        assert_eq!(route("GET", "/f/a\\b.txt"), Route::Forbidden);
        assert_eq!(route("GET", "/f/C%3Asecret.txt"), Route::Forbidden);
        assert_eq!(route("GET", "/f/a%00b.txt"), Route::Forbidden);
        assert_eq!(route("GET", "/f//etc/passwd"), Route::Forbidden);
    }

    #[test]
    fn route_hidden_files_are_allowed() {
        assert_eq!(
            route("GET", "/f/.hidden"),
            Route::Download(".hidden".to_string())
        );
    }

    #[test]
    fn route_non_get_head_methods_are_forbidden() {
        assert_eq!(route("POST", "/"), Route::Forbidden);
        assert_eq!(route("POST", "/f/a.txt"), Route::Forbidden);
        assert_eq!(route("get", "/"), Route::Forbidden);
        assert_eq!(route("DELETE", "/f/a.txt"), Route::Forbidden);
    }

    #[test]
    fn route_unknown_path_is_not_found() {
        assert_eq!(route("GET", "/nope"), Route::NotFound);
        assert_eq!(route("GET", "/f"), Route::NotFound);
        assert_eq!(route("GET", "/f/"), Route::NotFound);
        assert_eq!(route("GET", ""), Route::NotFound);
        assert_eq!(route("GET", "/F/a.txt"), Route::NotFound);
    }

    #[test]
    fn route_bad_percent_encoding_is_not_found() {
        assert_eq!(route("GET", "/f/%zz"), Route::NotFound);
        assert_eq!(route("GET", "/f/%2"), Route::NotFound);
        assert_eq!(route("GET", "/f/%"), Route::NotFound);
        assert_eq!(route("GET", "/f/%FF.txt"), Route::NotFound);
    }

    #[test]
    fn file_url_encodes_spaces_and_arabic() {
        assert_eq!(file_url("a b.txt"), "/f/a%20b.txt");
        assert_eq!(file_url("a+b.txt"), "/f/a%2Bb.txt");
        assert_eq!(file_url("ملف.txt"), "/f/%D9%85%D9%84%D9%81.txt");
    }

    #[test]
    fn percent_decode_roundtrips_arabic() {
        let name = "ملف.txt";
        let encoded = crate::share::percent_encode(name);
        assert_eq!(percent_decode(&encoded), Some(name.to_string()));
        assert_eq!(
            percent_decode("%d9%85%D9%84%D9%81.txt"),
            Some(name.to_string())
        );
        assert_eq!(percent_decode("%zz"), None);
        assert_eq!(percent_decode("%FF"), None);
        assert_eq!(percent_decode("plain.txt"), Some("plain.txt".to_string()));
    }

    #[test]
    fn html_escape_covers_all_five() {
        assert_eq!(html_escape("&<>\"'"), "&amp;&lt;&gt;&quot;&#39;");
        assert_eq!(html_escape("plain text"), "plain text");
    }

    #[test]
    fn html_index_has_rtl_links_sizes_and_dir_without_link() {
        let entries = vec![
            entry("a b.pdf", false, 1536),
            entry("notes.txt", false, 512),
            entry("photos", true, 0),
        ];
        let page = html_index(&entries, "My <Share>");
        assert!(page.starts_with("<!DOCTYPE html>"), "{page}");
        assert!(page.contains("lang=\"ar\" dir=\"rtl\""), "{page}");
        assert!(page.contains("<title>My &lt;Share&gt;</title>"), "{page}");
        assert!(page.contains("<h1>My &lt;Share&gt;</h1>"), "{page}");
        assert!(
            page.contains("<li><a href=\"/f/a%20b.pdf\">a b.pdf</a> 1.5 KB</li>"),
            "{page}"
        );
        assert!(
            page.contains("<li><a href=\"/f/notes.txt\">notes.txt</a> 512 B</li>"),
            "{page}"
        );
        assert!(page.contains("<li>photos/</li>"), "{page}");
        assert!(!page.contains("href=\"/f/photos\""), "{page}");
        // Entries keep the given order.
        let a_pos = page.find("a%20b.pdf").unwrap_or(usize::MAX);
        let photos_pos = page.find("photos/").unwrap_or(usize::MAX);
        assert!(a_pos < photos_pos, "{page}");
    }

    #[test]
    fn html_index_empty_shows_arabic_message() {
        let page = html_index(&[], "Empty");
        assert!(page.contains("dir=\"rtl\""), "{page}");
        assert!(page.contains("<p>لا توجد ملفات</p>"), "{page}");
        assert!(!page.contains("<li>"), "{page}");
    }

    #[test]
    fn html_index_size_units() {
        let entries = vec![
            entry("a.bin", false, 1024),
            entry("b.bin", false, 1024 * 1024),
            entry("c.bin", false, 1024 * 1024 * 1024),
        ];
        let page = html_index(&entries, "Sizes");
        assert!(page.contains("1.0 KB"), "{page}");
        assert!(page.contains("1.0 MB"), "{page}");
        assert!(page.contains("1.0 GB"), "{page}");
    }

    #[test]
    fn content_disposition_ascii_fallback_and_filename_star() {
        assert_eq!(
            content_disposition("ملف.pdf"),
            "attachment; filename=\"___.pdf\"; filename*=UTF-8''%D9%85%D9%84%D9%81.pdf"
        );
        assert_eq!(
            content_disposition("my file's (copy)*.pdf"),
            "attachment; filename=\"my file's (copy)*.pdf\"; \
             filename*=UTF-8''my%20file%27s%20%28copy%29%2A.pdf"
        );
        // '"' and '\\' never reach the quoted fallback.
        assert_eq!(
            content_disposition("a\"b\\c.txt"),
            "attachment; filename=\"a_b_c.txt\"; filename*=UTF-8''a%22b%5Cc.txt"
        );
        assert_eq!(
            content_disposition("plain.txt"),
            "attachment; filename=\"plain.txt\"; filename*=UTF-8''plain.txt"
        );
    }
}
