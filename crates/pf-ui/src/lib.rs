//! The egui user interface: app shell, screens, dialogs, and shared widgets (T13).
//! Writes go through `pf_engine::commands`; this crate never touches SQLite or `Db` fields mutably.

pub mod app;
pub mod backup_flow;
pub mod caches;
pub mod dialogs;
pub mod file_jobs;
pub mod files;
pub mod fonts;
#[cfg(target_os = "macos")]
pub mod native_menu;
pub mod quit;
pub mod scenario_menu;
pub mod screen;
pub mod screens;
pub mod sidebar;
pub mod toasts;
pub mod widgets;

pub use app::PfApp;
