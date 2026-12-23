//! The Tauri side of the help: the custom URL scheme that serves the built docs, the help window and the command that opens it on a
//! topic. The window is a web view on `siderea-help://localhost/<page>` (Windows: `http://siderea-help.localhost/<page>`), so the site's
//! absolute asset paths and clean URLs work offline, and it has no capability of its own: the docs page cannot call a command.

use std::borrow::Cow;
use std::process::Command;
use std::sync::Arc;

use tauri::http::{Request, Response};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};

use super::files::{find_help_root, respond, with_red_light};
use super::pages::{Topic, page};
use crate::app_state::AppState;
use crate::catalogs::repository_root;
use crate::frames::reveal::Platform;
use crate::l10n::tr;
use crate::settings::Appearance;
use crate::{CommandError, CommandResult};

/// The label of the help window.
pub const HELP_WINDOW: &str = "help";

/// The URL scheme the help site is served through.
pub const SCHEME: &str = "siderea-help";

/// The address of `page` (a path as `pages::page` gives it, `#anchor` included): the Mac and Linux web views use the scheme itself, the
/// Windows one wraps every custom scheme in `http://<scheme>.localhost`.
pub fn page_url(page: &str, platform: Platform) -> String {
    match platform {
        Platform::Windows => format!("http://{SCHEME}.localhost/{page}"),
        Platform::Mac | Platform::Linux => format!("{SCHEME}://localhost/{page}"),
    }
}

/// Whether `url` is an address of the help site, the only kind the help window navigates to by itself.
pub fn is_help_url(url: &Url) -> bool {
    match url.scheme() {
        SCHEME => url.host_str() == Some("localhost"),
        "http" => url.host_str() == Some(&format!("{SCHEME}.localhost")),
        _ => false,
    }
}

/// The program that opens `url` in the default browser, for the links that leave the docs; `None` for anything but a web or mail address,
/// so a link can never start a file or a program.
pub fn browser_command(platform: Platform, url: &Url) -> Option<(&'static str, Vec<String>)> {
    if !matches!(url.scheme(), "http" | "https" | "mailto") {
        return None;
    }
    let address = url.as_str().to_owned();
    Some(match platform {
        Platform::Mac => ("open", vec![address]),
        // `rundll32` takes the address as one argument, so `&` in it is not a shell character.
        Platform::Windows => (
            "rundll32",
            vec!["url.dll,FileProtocolHandler".into(), address],
        ),
        Platform::Linux => ("xdg-open", vec![address]),
    })
}

fn open_in_browser(url: &Url) {
    if let Some((program, arguments)) = browser_command(Platform::CURRENT, url) {
        let _ = Command::new(program).args(arguments).spawn();
    }
}

/// The answer to one request of the help window.
pub fn handle_request(app: &AppHandle, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let resources = app.path().resource_dir().ok();
    let root = find_help_root(resources.as_deref(), &repository_root());
    let answer = respond(root.as_deref(), request.uri().path());
    let red_light = answer.mime.starts_with("text/html")
        && app
            .try_state::<Arc<AppState>>()
            .is_some_and(|state| state.settings().appearance == Appearance::RedLight);
    let body = if red_light {
        with_red_light(&answer.body)
    } else {
        answer.body
    };
    Response::builder()
        .status(answer.status)
        .header("Content-Type", answer.mime)
        .body(Cow::Owned(body))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(&[][..])))
}

/// The title of the help window in the language of the app.
pub fn update_title(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(HELP_WINDOW) {
        let _ = window.set_title(&tr("Siderea Stack Help"));
    }
}

/// Shows `page` in the help window: opens the window, or brings the open one forward and sends it to the page.
pub(crate) fn show_page(app: &AppHandle, page: &str) -> CommandResult<()> {
    let url = Url::parse(&page_url(page, Platform::CURRENT))
        .map_err(|error| CommandError(error.to_string()))?;
    if let Some(window) = app.get_webview_window(HELP_WINDOW) {
        window.navigate(url)?;
        if !crate::background_mode() {
            window.set_focus()?;
        }
        return Ok(());
    }
    let mut builder = WebviewWindowBuilder::new(app, HELP_WINDOW, WebviewUrl::External(url))
        .title(tr("Siderea Stack Help"))
        .inner_size(900.0, 700.0)
        .min_inner_size(640.0, 480.0)
        // The docs are a page of the site, not of the app: a link that leaves them (the website, GitHub) opens in the browser.
        .on_navigation(|url| {
            let inside = is_help_url(url);
            if !inside {
                open_in_browser(url);
            }
            inside
        })
        .on_new_window(|url, _| {
            open_in_browser(&url);
            NewWindowResponse::Deny
        })
        .browser_accelerator_keys(cfg!(debug_assertions));
    if crate::background_mode() {
        builder = builder.focused(false).always_on_bottom(true);
    }
    builder.build()?;
    Ok(())
}

/// Opens the help window on the page of `topic` in the language of the app. Every help button and the Help menu call it.
#[tauri::command]
pub(crate) fn help_open(app: AppHandle, topic: Topic) -> CommandResult<()> {
    show_page(&app, &page(&topic, stack_core::l10n::language().code()))
}
