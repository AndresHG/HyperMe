//! How HyperMe's windows come and go without quitting the app. HyperMe lives in the menu bar
//! and must keep running when its windows close: on 28 November 2026 a ⌘Q pressed while the
//! walkthrough was in front (just after System Settings closed) quit the whole app through the
//! default app menu, and the owner had to open it again.

/// The app menu's item that closes the window in front. It takes ⌘Q, so the habit of quitting
/// whatever is in front closes HyperMe's window and leaves dictation running.
pub const CLOSE_WINDOW: &str = "close-window";
pub const CLOSE_WINDOW_SHORTCUT: &str = "CmdOrCtrl+Q";

/// Quit HyperMe, in the app menu and in the menu-bar icon's menu. No shortcut: the app ends only
/// when the user picks it.
pub const QUIT: &str = "quit";
pub const QUIT_SHORTCUT: Option<&str> = None;

/// Whether HyperMe shows a Dock icon (and so appears in ⌘Tab): while Home or the walkthrough
/// is open (spec 98, R-3). The walkthrough sends the user to System Settings and back; without
/// a Dock icon a window hidden behind System Settings can only be found again from Spotlight.
pub fn dock_icon(home_open: bool, walkthrough_open: bool) -> bool {
    home_open || walkthrough_open
}

/// The app menu while a HyperMe window is in front, replacing Tauri's default one, whose Quit
/// item takes ⌘Q. Edit keeps copy and paste working in the pages (the API key fields).
#[cfg(target_os = "macos")]
pub fn app_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
    let about = AboutMetadata {
        name: Some("HyperMe".into()),
        version: Some(app.package_info().version.to_string()),
        ..Default::default()
    };
    let separator = || PredefinedMenuItem::separator(app);
    let hyperme = Submenu::with_items(
        app,
        "HyperMe",
        true,
        &[
            &PredefinedMenuItem::about(app, None, Some(about))?,
            &separator()?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &separator()?,
            &MenuItem::with_id(
                app,
                CLOSE_WINDOW,
                "Close Window",
                true,
                Some(CLOSE_WINDOW_SHORTCUT),
            )?,
            &MenuItem::with_id(app, QUIT, "Quit HyperMe", true, QUIT_SHORTCUT)?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &separator()?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &separator()?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&hyperme, &edit, &window])
}

/// What ⌘Q (Close Window) does to the HyperMe window in front.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontClose {
    /// The pill's panel is never closed: it is key only while the quick sheet's ask box has
    /// the cursor (spec 391, R-24), and there ⌘Q acts like Esc (review of PR 461).
    LetGoOfTheBox,
    /// The walkthrough keeps its step.
    Walkthrough,
    Close,
}

#[cfg(target_os = "macos")]
pub fn front_close(label: &str) -> FrontClose {
    if label == crate::PILL {
        FrontClose::LetGoOfTheBox
    } else if label == crate::walkthrough::WALKTHROUGH {
        FrontClose::Walkthrough
    } else {
        FrontClose::Close
    }
}

/// Closes the HyperMe window in front, if any. The pill's panel is front only while the quick
/// sheet's ask box has the cursor; then the box lets go of the keyboard, as with Esc.
#[cfg(target_os = "macos")]
pub fn close_front_window(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(window) = app
        .webview_windows()
        .into_values()
        .find(|w| w.is_focused().unwrap_or(false))
    {
        match front_close(window.label()) {
            FrontClose::LetGoOfTheBox => crate::runtime::ask_release(app, true),
            FrontClose::Walkthrough => crate::walkthrough::close_keeping_step(&window),
            FrontClose::Close => {
                let _ = window.close();
            }
        }
    }
}

/// Shows or removes the Dock icon to match the windows open now, not counting `closing`, the
/// window being destroyed.
#[cfg(target_os = "macos")]
pub fn update_dock_icon(app: &tauri::AppHandle, closing: &str) {
    use tauri::Manager;
    let open = |label: &str| label != closing && app.get_webview_window(label).is_some();
    let policy = if dock_icon(
        open(crate::home::HOME),
        open(crate::walkthrough::WALKTHROUGH),
    ) {
        tauri::ActivationPolicy::Regular
    } else {
        tauri::ActivationPolicy::Accessory
    };
    let _ = app.set_activation_policy(policy);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⌘Q in a HyperMe window closes that window; it never quits the app.
    #[test]
    fn command_q_closes_the_window_and_never_quits() {
        assert_eq!(CLOSE_WINDOW_SHORTCUT, "CmdOrCtrl+Q");
        assert_eq!(QUIT_SHORTCUT, None);
        assert_ne!(CLOSE_WINDOW, QUIT);
    }

    /// Review of PR 461: ⌘Q with the quick sheet's ask box focused (the pill's panel key) never
    /// closes the pill; it lets go of the box like Esc. Other windows close as before.
    #[cfg(target_os = "macos")]
    #[test]
    fn command_q_never_closes_the_pill() {
        assert_eq!(front_close(crate::PILL), FrontClose::LetGoOfTheBox);
        assert_eq!(
            front_close(crate::walkthrough::WALKTHROUGH),
            FrontClose::Walkthrough
        );
        assert_eq!(front_close(crate::home::HOME), FrontClose::Close);
    }

    /// The walkthrough has a Dock icon like Home, so the user finds it again after System
    /// Settings; with neither open HyperMe is back to a menu-bar app.
    #[test]
    fn dock_icon_while_home_or_walkthrough_is_open() {
        assert!(dock_icon(true, false));
        assert!(dock_icon(false, true));
        assert!(dock_icon(true, true));
        assert!(!dock_icon(false, false));
    }
}
