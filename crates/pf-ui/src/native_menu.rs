//! The macOS menu bar at the top of the screen, built with `muda`. It replaces the in-window egui
//! menu bar, which stays for other platforms and for tests. Menu clicks come back as `MenuAction`s.

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{AboutMetadata, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};

use crate::app::MenuAction;
use crate::screen::Screen;

/// The native menu bar and the items whose text or enabled state change.
pub struct NativeMenu {
    // Kept alive: dropping the menu removes it from the app.
    _menu: Menu,
    entries: Vec<(MenuId, MenuAction)>,
    undo: MenuItem,
    redo: MenuItem,
    sidebar: MenuItem,
}

impl NativeMenu {
    /// Installs the menu bar for the running application. Call once, after the window system is up.
    pub fn install() -> Option<Self> {
        disable_window_tabbing();
        let menu = Menu::new();
        let mut entries = Vec::new();
        let mut item = |text: &str, action: MenuAction, accel: Option<Accelerator>| {
            let item = MenuItem::new(text, true, accel);
            entries.push((item.id().clone(), action));
            item
        };
        let cmd = |code| Some(Accelerator::new(Modifiers::META, code));

        let backup = item("Backup Data", MenuAction::Backup, cmd(Code::KeyS));
        // Undo and Redo carry no accelerator: Cmd-Z must reach text fields, which undo for themselves
        // (R-UND-5). The app's own key handling still runs them.
        let undo = item("Undo", MenuAction::Undo, None);
        let redo = item("Redo", MenuAction::Redo, None);
        let sidebar = item(
            "Hide Sidebar",
            MenuAction::ToggleSidebar,
            cmd(Code::Backslash),
        );
        let screens = [
            ("Dashboard", Screen::Dashboard),
            ("Budget", Screen::Budget),
            ("Obligations", Screen::Obligations),
            ("Scenarios", Screen::Scenarios),
            ("Charts", Screen::Charts),
            ("Reports", Screen::Reports),
            ("Categories", Screen::Categories),
            ("Contexts", Screen::Contexts),
            ("Settings", Screen::Settings),
        ]
        .map(|(name, screen)| item(name, MenuAction::Go(screen), None));
        let [
            dashboard,
            budget,
            obligations,
            scenarios,
            charts,
            reports,
            categories,
            contexts,
            settings,
        ] = &screens;

        let app = Submenu::with_items(
            "PF",
            true,
            &[
                &PredefinedMenuItem::about(None, Some(about_metadata())),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::services(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::hide(None),
                &PredefinedMenuItem::hide_others(None),
                &PredefinedMenuItem::show_all(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::quit(None),
            ],
        )
        .ok()?;
        let file = Submenu::with_items("File", true, &[&backup]).ok()?;
        let edit = Submenu::with_items("Edit", true, &[&undo, &redo]).ok()?;
        let sep = PredefinedMenuItem::separator();
        let view = Submenu::with_items(
            "View",
            true,
            &[
                &sidebar,
                &sep,
                dashboard,
                &sep,
                budget,
                obligations,
                scenarios,
                &sep,
                charts,
                reports,
                categories,
                contexts,
                settings,
            ],
        )
        .ok()?;
        menu.append_items(&[&app, &file, &edit, &view]).ok()?;
        menu.init_for_nsapp();
        Some(Self {
            _menu: menu,
            entries,
            undo,
            redo,
            sidebar,
        })
    }

    /// The actions chosen since the last call.
    pub fn poll(&self) -> Vec<MenuAction> {
        let mut actions = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if let Some((_, action)) = self.entries.iter().find(|(id, _)| *id == event.id) {
                actions.push(*action);
            }
        }
        actions
    }

    /// Brings the item texts and enabled states in line with the app.
    pub fn sync(&self, undo: Option<&str>, redo: Option<&str>, sidebar_open: bool) {
        self.undo.set_text(match undo {
            Some(name) => format!("Undo {name}"),
            None => "Undo".to_string(),
        });
        self.undo.set_enabled(undo.is_some());
        self.redo.set_text(match redo {
            Some(name) => format!("Redo {name}"),
            None => "Redo".to_string(),
        });
        self.redo.set_enabled(redo.is_some());
        self.sidebar.set_text(if sidebar_open {
            "Hide Sidebar"
        } else {
            "Show Sidebar"
        });
    }
}

/// The About panel's version line, "Version 1.2.0 (703e794)": the app version, then the git commit
/// it was built from (set by `build.rs`).
fn about_metadata() -> AboutMetadata {
    AboutMetadata {
        version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        short_version: Some(env!("PF_GIT_COMMIT").to_owned()),
        ..Default::default()
    }
}

/// Turns off macOS automatic window tabbing, which removes View > Show Tab Bar and Show All Tabs.
/// PF has one window, so a tab bar could never hold a second tab.
fn disable_window_tabbing() {
    // `install` runs from an eframe callback, which is always on the main thread; off it, skip.
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        objc2_app_kit::NSWindow::setAllowsAutomaticWindowTabbing(false, mtm);
    }
}
