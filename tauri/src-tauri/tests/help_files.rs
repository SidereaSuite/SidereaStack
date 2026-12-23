//! The files behind the help window (SIDEREA-258): how a request of the web view becomes a file of the built docs site, the way a static
//! host serves VitePress' clean URLs. The sites are tiny fixtures in a temporary folder, never the real build.

use std::path::{Path, PathBuf};

use stack_app_lib::help::files::{find_help_root, respond};

struct Site(PathBuf);

impl Site {
    fn new(name: &str) -> Site {
        let root = std::env::temp_dir().join(format!("siderea-help-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Site(root)
    }

    fn file(&self, relative: &str, content: &str) -> &Site {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
        self
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A site with the shape of the VitePress build: pages as `<name>.html`, folders with an `index.html`, a German tree, assets.
fn built_site(name: &str) -> Site {
    let site = Site::new(name);
    site.file("index.html", "<html>home</html>")
        .file("404.html", "<html>not found</html>")
        .file("guide/window.html", "<html>window</html>")
        .file("modules/index.html", "<html>modules</html>")
        .file("modules/crop.html", "<html>crop</html>")
        .file("de/index.html", "<html>start</html>")
        .file("de/guide/window.html", "<html>fenster</html>")
        .file("assets/app.abc.js", "console.log(1)")
        .file("assets/style.css", "a{}")
        .file("assets/font.woff2", "font")
        .file("images/window.png", "png")
        .file("hashmap.json", "{}");
    site
}

fn text(response: &stack_app_lib::help::files::HelpResponse) -> String {
    String::from_utf8(response.body.clone()).unwrap()
}

#[test]
fn the_root_is_the_index_page() {
    let site = built_site("root");
    let response = respond(Some(site.path()), "/");
    assert_eq!(response.status, 200);
    assert_eq!(response.mime, "text/html; charset=utf-8");
    assert_eq!(text(&response), "<html>home</html>");
}

#[test]
fn a_clean_url_finds_its_html_file() {
    let site = built_site("clean");
    assert_eq!(
        text(&respond(Some(site.path()), "/guide/window")),
        "<html>window</html>"
    );
    assert_eq!(
        text(&respond(Some(site.path()), "/de/guide/window")),
        "<html>fenster</html>"
    );
}

#[test]
fn a_folder_answers_with_its_index_page_with_or_without_the_slash() {
    let site = built_site("folder");
    assert_eq!(
        text(&respond(Some(site.path()), "/modules/")),
        "<html>modules</html>"
    );
    assert_eq!(
        text(&respond(Some(site.path()), "/modules")),
        "<html>modules</html>"
    );
    assert_eq!(
        text(&respond(Some(site.path()), "/de/")),
        "<html>start</html>"
    );
    assert_eq!(
        text(&respond(Some(site.path()), "/de")),
        "<html>start</html>"
    );
}

#[test]
fn an_exact_file_name_works_too_and_a_fragment_never_reaches_the_files() {
    let site = built_site("exact");
    assert_eq!(
        text(&respond(Some(site.path()), "/guide/window.html")),
        "<html>window</html>"
    );
    // The web view keeps `#anchor` to itself; a request path cannot carry it, but a caller that passes one gets the page.
    assert_eq!(
        text(&respond(Some(site.path()), "/guide/window#the-frames-step")),
        "<html>window</html>"
    );
}

#[test]
fn assets_have_their_content_types() {
    let site = built_site("mime");
    let mime = |path: &str| respond(Some(site.path()), path).mime;
    assert_eq!(mime("/assets/app.abc.js"), "text/javascript; charset=utf-8");
    assert_eq!(mime("/assets/style.css"), "text/css; charset=utf-8");
    assert_eq!(mime("/assets/font.woff2"), "font/woff2");
    assert_eq!(mime("/images/window.png"), "image/png");
    assert_eq!(mime("/hashmap.json"), "application/json");
}

#[test]
fn a_missing_page_answers_with_the_404_page_and_the_404_status() {
    let site = built_site("missing");
    let response = respond(Some(site.path()), "/guide/nothing-here");
    assert_eq!(response.status, 404);
    assert_eq!(response.mime, "text/html; charset=utf-8");
    assert_eq!(text(&response), "<html>not found</html>");
}

#[test]
fn a_missing_page_without_a_404_page_is_a_plain_404() {
    let site = Site::new("no404");
    site.file("index.html", "<html>home</html>");
    let response = respond(Some(site.path()), "/nothing");
    assert_eq!(response.status, 404);
    assert!(response.body.is_empty());
}

#[test]
fn a_path_cannot_leave_the_site() {
    let site = built_site("escape");
    let secret = site
        .path()
        .parent()
        .unwrap()
        .join(format!("siderea-help-secret-{}.txt", std::process::id()));
    std::fs::write(&secret, "secret").unwrap();
    let name = secret.file_name().unwrap().to_string_lossy().into_owned();
    for path in [
        format!("/../{name}"),
        format!("/guide/../../{name}"),
        format!("/%2e%2e/{name}"),
        format!("/..%2f{name}"),
    ] {
        let response = respond(Some(site.path()), &path);
        assert_eq!(response.status, 404, "{path}");
        assert!(!text(&response).contains("secret"), "{path}");
    }
    let _ = std::fs::remove_file(secret);
}

#[test]
fn an_escaped_character_in_the_path_is_decoded() {
    let site = built_site("escaped");
    site.file("guide/with space.html", "<html>spaced</html>");
    assert_eq!(
        text(&respond(Some(site.path()), "/guide/with%20space")),
        "<html>spaced</html>"
    );
}

#[test]
fn a_build_without_the_docs_explains_what_to_do() {
    let response = respond(None, "/");
    assert_eq!(response.status, 200);
    assert_eq!(response.mime, "text/html; charset=utf-8");
    let page = text(&response);
    assert!(
        page.contains("Help is not included in this build"),
        "{page}"
    );
    assert!(page.contains("pnpm --dir docs build"), "{page}");
    // Every address says the same, so a link inside the message cannot lead to a blank page.
    assert_eq!(text(&respond(None, "/guide/window")), page);
}

#[test]
fn the_bundled_site_wins_over_the_repository_build() {
    let root = Site::new("find");
    root.file("resources/help/index.html", "bundled")
        .file("checkout/docs/.vitepress/dist/index.html", "repository");
    let found = find_help_root(
        Some(&root.path().join("resources")),
        &root.path().join("checkout"),
    );
    assert_eq!(found, Some(root.path().join("resources/help")));
}

#[test]
fn a_development_run_reads_the_repository_build() {
    let root = Site::new("find-dev");
    root.file("checkout/docs/.vitepress/dist/index.html", "repository");
    // The resource folder of a development run holds no help folder.
    std::fs::create_dir_all(root.path().join("resources")).unwrap();
    let found = find_help_root(
        Some(&root.path().join("resources")),
        &root.path().join("checkout"),
    );
    assert_eq!(
        found,
        Some(root.path().join("checkout/docs/.vitepress/dist"))
    );
}

#[test]
fn an_empty_folder_is_no_site() {
    let root = Site::new("find-none");
    std::fs::create_dir_all(root.path().join("resources/help")).unwrap();
    std::fs::create_dir_all(root.path().join("checkout/docs/.vitepress/dist")).unwrap();
    assert_eq!(
        find_help_root(
            Some(&root.path().join("resources")),
            &root.path().join("checkout")
        ),
        None
    );
}
