//! The help window (SIDEREA-258): the addresses of the help site on each system, which addresses the window may navigate to, which
//! links leave for the browser, and the Red Light theme of the pages. The window itself is never opened here.

use stack_app_lib::frames::reveal::Platform;
use stack_app_lib::help::files::with_red_light;
use stack_app_lib::help::window::{browser_command, is_help_url, page_url};
use tauri::Url;

fn url(text: &str) -> Url {
    Url::parse(text).unwrap()
}

#[test]
fn the_pages_have_the_address_the_web_view_of_each_system_uses_for_a_custom_scheme() {
    assert_eq!(
        page_url("guide/window#the-frames-step", Platform::Mac),
        "siderea-help://localhost/guide/window#the-frames-step"
    );
    assert_eq!(
        page_url("de/", Platform::Linux),
        "siderea-help://localhost/de/"
    );
    assert_eq!(
        page_url("", Platform::Windows),
        "http://siderea-help.localhost/"
    );
    assert_eq!(
        page_url("modules/crop", Platform::Windows),
        "http://siderea-help.localhost/modules/crop"
    );
}

#[test]
fn the_address_of_a_page_keeps_its_anchor_as_a_fragment() {
    let parsed = url(&page_url(
        "de/guide/window#der-schritt-export",
        Platform::Mac,
    ));
    assert_eq!(parsed.path(), "/de/guide/window");
    assert_eq!(parsed.fragment(), Some("der-schritt-export"));
}

#[test]
fn only_the_help_site_is_navigated_to_inside_the_window() {
    assert!(is_help_url(&url("siderea-help://localhost/guide/window")));
    assert!(is_help_url(&url(
        "http://siderea-help.localhost/guide/window"
    )));
    assert!(!is_help_url(&url("https://docs.siderea.de/guide/window")));
    assert!(!is_help_url(&url("http://localhost/guide/window")));
    assert!(!is_help_url(&url("siderea-help://elsewhere/guide/window")));
    assert!(!is_help_url(&url("file:///etc/passwd")));
    assert!(!is_help_url(&url("tauri://localhost/index.html")));
}

#[test]
fn a_link_out_of_the_docs_opens_the_default_browser_on_every_system() {
    let link = url("https://github.com/SidereaSuite/SidereaStack?a=1&b=2");
    assert_eq!(
        browser_command(Platform::Mac, &link),
        Some(("open", vec![link.as_str().to_owned()]))
    );
    assert_eq!(
        browser_command(Platform::Linux, &link),
        Some(("xdg-open", vec![link.as_str().to_owned()]))
    );
    assert_eq!(
        browser_command(Platform::Windows, &link),
        Some((
            "rundll32",
            vec![
                "url.dll,FileProtocolHandler".to_owned(),
                link.as_str().to_owned()
            ]
        ))
    );
    assert!(browser_command(Platform::Mac, &url("mailto:support@siderea.de")).is_some());
}

#[test]
fn a_link_can_never_start_a_file_or_a_program() {
    for text in [
        "file:///Applications/Calculator.app",
        "javascript:alert(1)",
        "ftp://example.org/x",
        "tauri://localhost/",
    ] {
        for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
            assert_eq!(browser_command(platform, &url(text)), None, "{text}");
        }
    }
}

#[test]
fn red_light_sets_the_theme_before_the_first_paint() {
    let page = b"<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>x</title></head><body></body></html>";
    let themed = String::from_utf8(with_red_light(page)).unwrap();
    let script = "<script>document.documentElement.dataset.theme = 'redlight'</script>";
    assert!(
        themed.contains(&format!("<head>{script}<meta charset")),
        "{themed}"
    );
    assert_eq!(themed.matches(script).count(), 1);
}

#[test]
fn a_page_without_a_head_is_left_alone() {
    assert_eq!(with_red_light(b"plain"), b"plain");
}
