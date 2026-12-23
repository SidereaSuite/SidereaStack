//! The link between the help window and the app (SIDEREA-276). The pages of the help cannot call the app (the window has no capability), so
//! a small script in every page (`bridge.js`) reports the state of the window's history to an address of the help scheme, which the app
//! answers itself. The Help menu (Back, Forward, Find) is made from that state and sends its commands back as scripts run in the page.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// The address the script of a page reports its history to (a request to the scheme of the help, answered by `window::handle_request`).
pub const STATE_PATH: &str = "/__help/state";

/// The script of every help page, run before the page's own scripts.
const SCRIPT: &str = include_str!("bridge.js");

/// What the window's history holds around the page it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageHistory {
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

/// The report of a page: `back=1&forward=0`. Anything that does not say both, as 0 or 1, is not a report.
pub fn parse_history(query: Option<&str>) -> Option<PageHistory> {
    let flag = |name: &str| {
        query?.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            match (key == name, value) {
                (true, "1") => Some(true),
                (true, "0") => Some(false),
                _ => None,
            }
        })
    };
    Some(PageHistory {
        can_go_back: flag("back")?,
        can_go_forward: flag("forward")?,
    })
}

/// The page with the script of the bridge right after `<head>`, so it runs before the page's own scripts and sees every change of the
/// history. A page without a head is left alone.
pub fn with_bridge(html: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(html);
    match text.find("<head>") {
        Some(at) => {
            let after = at + "<head>".len();
            format!(
                "{}<script>{SCRIPT}</script>{}",
                &text[..after],
                &text[after..]
            )
            .into_bytes()
        }
        None => html.to_vec(),
    }
}

/// What a Help menu item asks of the help window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HelpAction {
    Back,
    Forward,
    Find,
}

impl HelpAction {
    /// The script that does it in the page.
    pub fn script(self) -> &'static str {
        match self {
            HelpAction::Back => "history.back()",
            HelpAction::Forward => "history.forward()",
            HelpAction::Find => "window.__helpFind && window.__helpFind()",
        }
    }
}

/// What the main window needs of the help window to make the Help menu (`logic/help.ts` `HelpWindowState`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelpWindowDto {
    pub open: bool,
    pub focused: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

/// The state of the help window: opened and closed by the window, focused by its focus events, the history reported by its pages.
#[derive(Default)]
pub struct HelpWindowState(Mutex<HelpWindowDto>);

impl HelpWindowState {
    fn change(&self, edit: impl FnOnce(&mut HelpWindowDto)) -> HelpWindowDto {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        edit(&mut state);
        state.clone()
    }

    /// A change that only makes sense while the window is open: a late report of a window that closed is dropped.
    fn change_open(&self, edit: impl FnOnce(&mut HelpWindowDto)) -> HelpWindowDto {
        self.change(|state| {
            if state.open {
                edit(state);
            }
        })
    }

    pub fn snapshot(&self) -> HelpWindowDto {
        self.change(|_| {})
    }

    pub fn opened(&self) -> HelpWindowDto {
        self.change(|state| state.open = true)
    }

    pub fn focus(&self, focused: bool) -> HelpWindowDto {
        self.change_open(|state| state.focused = focused)
    }

    pub fn page_loaded(&self, history: PageHistory) -> HelpWindowDto {
        self.change_open(|state| {
            state.can_go_back = history.can_go_back;
            state.can_go_forward = history.can_go_forward;
        })
    }

    pub fn closed(&self) -> HelpWindowDto {
        self.change(|state| *state = HelpWindowDto::default())
    }
}
