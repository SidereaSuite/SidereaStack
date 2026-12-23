//! The system menu bar of the Mac (SIDEREA-251). The window describes the menu as data (`src/logic/menuModel.ts`: titles, enabled, checked,
//! accelerators, the command id of every item) and sends it here; this makes it a native menu. A chosen item comes back as the event
//! `menu-command` with the command id, so the same commands run from the menu and from the keys.

use serde::Deserialize;
use tauri::menu::{
    CheckMenuItem, HELP_SUBMENU_ID, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu,
    WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Runtime};

/// An item the system provides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PredefinedDto {
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Zoom,
    Fullscreen,
    BringAllToFront,
}

/// One entry of a menu, as `MenuNode` of the window script.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ItemDto {
    #[serde(rename_all = "camelCase")]
    Command {
        id: String,
        title: String,
        enabled: bool,
        checked: Option<bool>,
        accelerator: Option<String>,
    },
    Separator,
    Predefined {
        item: PredefinedDto,
    },
    Submenu {
        title: String,
        enabled: bool,
        items: Vec<ItemDto>,
    },
}

/// The menus the Mac gives special treatment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoleDto {
    Window,
    Help,
}

/// One menu of the menu bar.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MenuDto {
    pub title: String,
    pub role: Option<RoleDto>,
    pub items: Vec<ItemDto>,
}

fn predefined<R: Runtime>(
    app: &AppHandle<R>,
    item: PredefinedDto,
) -> tauri::Result<PredefinedMenuItem<R>> {
    match item {
        PredefinedDto::Services => PredefinedMenuItem::services(app, None),
        PredefinedDto::Hide => PredefinedMenuItem::hide(app, None),
        PredefinedDto::HideOthers => PredefinedMenuItem::hide_others(app, None),
        PredefinedDto::ShowAll => PredefinedMenuItem::show_all(app, None),
        PredefinedDto::Cut => PredefinedMenuItem::cut(app, None),
        PredefinedDto::Copy => PredefinedMenuItem::copy(app, None),
        PredefinedDto::Paste => PredefinedMenuItem::paste(app, None),
        PredefinedDto::SelectAll => PredefinedMenuItem::select_all(app, None),
        PredefinedDto::Minimize => PredefinedMenuItem::minimize(app, None),
        PredefinedDto::Zoom => PredefinedMenuItem::zoom(app, None),
        PredefinedDto::Fullscreen => PredefinedMenuItem::fullscreen(app, None),
        PredefinedDto::BringAllToFront => PredefinedMenuItem::bring_all_to_front(app, None),
    }
}

/// Adds the entries to a submenu. An accelerator that the menu cannot read is left off by Tauri; the item then has no key, which the
/// tests of the key table in the window script keep from happening.
fn fill<R: Runtime>(
    app: &AppHandle<R>,
    submenu: &Submenu<R>,
    items: &[ItemDto],
) -> tauri::Result<()> {
    for item in items {
        match item {
            ItemDto::Separator => submenu.append(&PredefinedMenuItem::separator(app)?)?,
            ItemDto::Predefined { item } => submenu.append(&predefined(app, *item)?)?,
            ItemDto::Command {
                id,
                title,
                enabled,
                checked: Some(checked),
                accelerator,
            } => submenu.append(&CheckMenuItem::with_id(
                app,
                id,
                title,
                *enabled,
                *checked,
                accelerator.as_deref(),
            )?)?,
            ItemDto::Command {
                id,
                title,
                enabled,
                checked: None,
                accelerator,
            } => submenu.append(&MenuItem::with_id(
                app,
                id,
                title,
                *enabled,
                accelerator.as_deref(),
            )?)?,
            ItemDto::Submenu {
                title,
                enabled,
                items,
            } => {
                let inner = Submenu::new(app, title, *enabled)?;
                fill(app, &inner, items)?;
                submenu.append(&inner as &dyn IsMenuItem<R>)?;
            }
        }
    }
    Ok(())
}

/// The native menu bar for the menus of the window script.
pub fn build<R: Runtime>(app: &AppHandle<R>, menus: &[MenuDto]) -> tauri::Result<Menu<R>> {
    let bar = Menu::new(app)?;
    for menu in menus {
        let submenu = match menu.role {
            Some(RoleDto::Window) => Submenu::with_id(app, WINDOW_SUBMENU_ID, &menu.title, true)?,
            Some(RoleDto::Help) => Submenu::with_id(app, HELP_SUBMENU_ID, &menu.title, true)?,
            None => Submenu::new(app, &menu.title, true)?,
        };
        fill(app, &submenu, &menu.items)?;
        bar.append(&submenu)?;
        #[cfg(target_os = "macos")]
        match menu.role {
            Some(RoleDto::Window) => submenu.set_as_windows_menu_for_nsapp()?,
            Some(RoleDto::Help) => submenu.set_as_help_menu_for_nsapp()?,
            None => {}
        }
    }
    Ok(bar)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A menu as the window script sends it: one of each kind of entry.
    const SAMPLE: &str = r#"[
        {"title": "File", "items": [
            {"kind": "command", "id": "file.openImage", "title": "Open Image…", "enabled": true, "accelerator": "CmdOrCtrl+O", "shortcut": "⌘O"},
            {"kind": "separator"},
            {"kind": "command", "id": "view.paintMask", "title": "Paint Mask", "enabled": false, "checked": true},
            {"kind": "predefined", "item": "hideOthers"},
            {"kind": "submenu", "title": "Move Image Window", "enabled": true, "items": [
                {"kind": "command", "id": "window.move.left", "title": "Left", "enabled": true, "accelerator": "CmdOrCtrl+Control+Left"}
            ]}
        ]},
        {"title": "Window", "role": "window", "items": []}
    ]"#;

    #[test]
    fn the_menu_of_the_window_script_is_read() {
        let menus: Vec<MenuDto> = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(menus.len(), 2);
        assert_eq!(menus[1].role, Some(RoleDto::Window));
        assert_eq!(menus[0].role, None);
        assert_eq!(
            menus[0].items[0],
            ItemDto::Command {
                id: "file.openImage".into(),
                title: "Open Image\u{2026}".into(),
                enabled: true,
                checked: None,
                accelerator: Some("CmdOrCtrl+O".into()),
            }
        );
        assert_eq!(menus[0].items[1], ItemDto::Separator);
        assert!(matches!(
            menus[0].items[2],
            ItemDto::Command {
                checked: Some(true),
                enabled: false,
                ..
            }
        ));
        assert_eq!(
            menus[0].items[3],
            ItemDto::Predefined {
                item: PredefinedDto::HideOthers
            }
        );
        assert!(matches!(&menus[0].items[4], ItemDto::Submenu { items, .. } if items.len() == 1));
    }

    #[test]
    fn an_unknown_kind_of_entry_is_refused() {
        let broken = r#"[{"title": "File", "items": [{"kind": "dial", "id": "x"}]}]"#;
        assert!(serde_json::from_str::<Vec<MenuDto>>(broken).is_err());
    }

    /// Every accelerator the window script makes (`src/logic/accelerators.fixture.json`, checked against the command table by a test there):
    /// the menu must be able to read each, since Tauri drops one it cannot without a word.
    #[test]
    fn the_accelerators_of_the_window_script_are_readable() {
        use muda::accelerator::Accelerator;
        let accelerators: Vec<String> =
            serde_json::from_str(include_str!("../../src/logic/accelerators.fixture.json"))
                .unwrap();
        assert!(accelerators.len() > 40);
        for accelerator in &accelerators {
            assert!(accelerator.parse::<Accelerator>().is_ok(), "{accelerator}");
        }
        // The reading is strict: a key without a token of its own is refused, which is why the script names "+" as Equal.
        assert!("CmdOrCtrl+Plus".parse::<Accelerator>().is_err());
    }
}
