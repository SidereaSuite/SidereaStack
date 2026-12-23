//! Answers the requests of the help window from the built docs site (`docs/.vitepress/dist`). The site is served through a custom URL
//! scheme instead of `file://` because VitePress links its assets with absolute paths, which only resolve against a real origin. The
//! lookup does what a static host does for VitePress' clean URLs: `/` is `index.html`, `/guide/window` is `guide/window.html`, a folder is
//! its `index.html`.

use std::path::{Path, PathBuf};

use crate::l10n::tr;

/// What the web view gets for one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpResponse {
    pub status: u16,
    pub mime: &'static str,
    pub body: Vec<u8>,
}

const HTML: &str = "text/html; charset=utf-8";

/// The folder of the bundled site inside the resource folder of a built app (the target of `bundle.resources`).
pub const BUNDLED_FOLDER: &str = "help";

/// Where a development run finds the build of the docs, relative to the root of the repository.
const REPOSITORY_BUILD: &str = "docs/.vitepress/dist";

/// A folder is a built site when it holds the start page.
fn holds_site(folder: &Path) -> bool {
    folder.join("index.html").is_file()
}

/// The folder of the built site: the bundled one first (`resource_dir/help`), else the repository's own build, so a development run needs
/// no copy. `None` when neither holds a site: the window then says how to build it.
pub fn find_help_root(resource_dir: Option<&Path>, repository: &Path) -> Option<PathBuf> {
    resource_dir
        .map(|folder| folder.join(BUNDLED_FOLDER))
        .into_iter()
        .chain(std::iter::once(repository.join(REPOSITORY_BUILD)))
        .find(|folder| holds_site(folder))
}

fn mime_type(extension: &str) -> &'static str {
    match extension.to_ascii_lowercase().as_str() {
        "html" => HTML,
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "xml" => "application/xml",
        "txt" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    }
}

/// `%20` and the like turned back into characters; a malformed escape stays as it is.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = (bytes[index] == b'%' && index + 2 < bytes.len())
            .then(|| std::str::from_utf8(&bytes[index + 1..index + 3]).ok())
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                decoded.push(byte);
                index += 3;
            }
            None => {
                decoded.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// The parts of a request path below the site root; `None` when the path would leave it (a `..`, a backslash, a drive letter, a NUL).
fn relative_parts(url_path: &str) -> Option<Vec<String>> {
    // What a browser keeps to itself (the fragment) or does not matter here (a query) does not belong to the file name.
    let path = url_path.split(['#', '?']).next().unwrap_or_default();
    let decoded = percent_decode(path);
    let mut parts = Vec::new();
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            other if other.contains(['\\', ':', '\0']) => return None,
            other => parts.push(other.to_owned()),
        }
    }
    Some(parts)
}

fn read_file(path: &Path) -> Option<HelpResponse> {
    if !path.is_file() {
        return None;
    }
    let body = std::fs::read(path).ok()?;
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned())
        .unwrap_or_default();
    Some(HelpResponse {
        status: 200,
        mime: mime_type(&extension),
        body,
    })
}

/// Shown when the app was built without the docs (no Node or pnpm on the build machine). The dark colors of the Carbon design, so it does
/// not flash white in the dark window.
fn missing_help_page() -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title></head>\
         <body style=\"background:#14161a;color:#e6e8ec;font:18px system-ui,sans-serif;padding:40px\">\
         <h2>{title}</h2><p>{hint}</p></body></html>",
        title = tr("Help is not included in this build"),
        hint = tr("Build the documentation once with pnpm --dir docs install && pnpm --dir docs build, then build the app again.")
            .replace('&', "&amp;"),
    )
}

/// The answer to a request for `url_path` (the path of the URL, with its leading slash) from the site at `root`. Without a site every
/// address answers with the message that says how to build it; a path that is not in the site answers with its `404.html` and the 404
/// status.
pub fn respond(root: Option<&Path>, url_path: &str) -> HelpResponse {
    let Some(root) = root else {
        return HelpResponse {
            status: 200,
            mime: HTML,
            body: missing_help_page().into_bytes(),
        };
    };
    if let Some(parts) = relative_parts(url_path) {
        let base = parts
            .iter()
            .fold(root.to_path_buf(), |path, part| path.join(part));
        let candidates = if parts.is_empty() {
            vec![root.join("index.html")]
        } else {
            let mut page = base.clone().into_os_string();
            page.push(".html");
            vec![base.clone(), PathBuf::from(page), base.join("index.html")]
        };
        if let Some(response) = candidates.iter().find_map(|candidate| read_file(candidate)) {
            return response;
        }
    }
    match read_file(&root.join("404.html")) {
        Some(page) => HelpResponse {
            status: 404,
            ..page
        },
        None => HelpResponse {
            status: 404,
            mime: "text/plain; charset=utf-8",
            body: Vec::new(),
        },
    }
}

/// The page with the Red Light theme of the Carbon tokens switched on, for the app in Red Light: the docs take their colors from
/// `data-theme` on `<html>`. The script goes in right after `<head>`, so the first paint is red already.
pub fn with_red_light(html: &[u8]) -> Vec<u8> {
    const SCRIPT: &str = "<script>document.documentElement.dataset.theme = 'redlight'</script>";
    let text = String::from_utf8_lossy(html);
    match text.find("<head>") {
        Some(at) => {
            let after = at + "<head>".len();
            format!("{}{SCRIPT}{}", &text[..after], &text[after..]).into_bytes()
        }
        None => html.to_vec(),
    }
}
