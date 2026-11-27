//! Backups from the UI: Cmd-S (R-MD-7) and the backup made when the app exits (R-MD-8).
//!
//! Closing the window runs the exit backup without blocking: the close is cancelled while a folder
//! is asked for or the "Backup Saved" message shows, and the window is closed again afterwards.
//! Cmd-Q skips the close request and ends in `on_exit`, which has no later frame, so that path
//! (`exit_backup_blocking`) waits on its dialogs.
//!
//! When the window may finally close, `close_window` quits through `quit::quit` on macOS
//! (`terminate:`, which runs `on_exit` too) rather than letting eframe drop the window.

use std::path::{Path, PathBuf};

use pf_engine::commands::{backup, settings};

use crate::app::UiCtx;
use crate::file_jobs::{AfterMessage, FilePurpose};
use crate::files::FileAsk;
use crate::toasts::ToastKind;

/// Seconds the backup toast stays up (R-MD-7).
const BACKUP_TOAST_SECS: f64 = 4.0;
/// The folder prompt's title.
const FOLDER_TITLE: &str = "Set Backup Folder";

/// The exit backup made when the window closes (R-MD-8).
#[derive(Debug, Default)]
pub struct ExitState {
    /// Finished (written, unchanged, cancelled, or failed twice): let the window close.
    pub done: bool,
    /// Failed once, and the window stayed open to show the alert. The next close goes ahead.
    pub failed: bool,
    /// Waiting for the folder prompt; the window stays open meanwhile.
    pub waiting: bool,
    /// Close by quitting the app (`quit::quit`) instead of letting the window close. Set by the
    /// desktop app; tests leave it off, as quitting would end the test process.
    pub quit_on_close: bool,
    /// The quit has been scheduled.
    pub quitting: bool,
}

/// How a backup attempt ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupOutcome {
    /// The file was written here.
    Saved(PathBuf),
    /// The newest backup already holds the current data, so nothing was written (exit backup only).
    Unchanged,
    /// The user cancelled the folder prompt.
    Cancelled,
    /// The folder prompt is showing; the answer arrives on a later frame.
    Asking,
    /// It failed, for this reason. An alert has been opened too.
    Failed(String),
}

/// How to ask for a folder when none is set.
enum Ask {
    /// Start the prompt; its answer goes to this purpose.
    Later(FilePurpose),
    /// Ask and wait (`on_exit` only).
    Now,
}

/// Cmd-S / File → Backup Data (R-MD-7).
pub(crate) fn backup_now(cx: &mut UiCtx) {
    run_backup(cx, Ask::Later(FilePurpose::BackupNow));
}

/// Stores `folder` as the backup folder, then backs up into it. A folder that cannot be stored is
/// reported.
pub(crate) fn backup_into_new_folder(cx: &mut UiCtx, folder: &Path) -> BackupOutcome {
    if let Err(e) = backup::set_backup_folder(cx.engine, folder) {
        cx.dialogs.alert("Backup Error", e.to_string());
        return BackupOutcome::Failed(e.to_string());
    }
    backup_into(cx, folder)
}

/// R-MD-8: the window was asked to close. Call each frame while that request is set.
pub(crate) fn on_close_requested(cx: &mut UiCtx, ctx: &egui::Context) {
    if cx.jobs.exit.done || !settings::backup_on_exit(cx.engine) {
        close_window(cx, ctx, true);
        return;
    }
    if cx.jobs.exit.waiting {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        return;
    }
    match run_exit_backup(cx, Ask::Later(FilePurpose::ExitBackupFolder)) {
        BackupOutcome::Asking => {
            cx.jobs.exit.waiting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        outcome => finish_exit(cx, ctx, &outcome, true),
    }
}

/// R-MD-8: the folder prompt of the exit backup was answered. Cancelling still closes.
pub(crate) fn exit_folder_chosen(cx: &mut UiCtx, ctx: &egui::Context, answer: Option<PathBuf>) {
    cx.jobs.exit.waiting = false;
    let outcome = match answer {
        Some(folder) => backup_into_new_folder(cx, &folder),
        None => BackupOutcome::Cancelled,
    };
    finish_exit(cx, ctx, &outcome, false);
}

/// R-MD-8: the backup for an exit that skips the window's close request (Cmd-Q on macOS). The app is
/// already going and cannot stay open, so a failure is only reported.
pub(crate) fn exit_backup_blocking(cx: &mut UiCtx) {
    if cx.jobs.exit.done {
        return;
    }
    cx.jobs.exit.done = true;
    if !settings::backup_on_exit(cx.engine) {
        return;
    }
    match run_exit_backup(cx, Ask::Now) {
        BackupOutcome::Saved(path) => cx.files.tell_blocking(
            "Backup Saved",
            &format!("Backup saved to: {}", path.display()),
        ),
        BackupOutcome::Failed(reason) => {
            log::warn!("the backup on exit failed: {reason}");
            cx.files.tell_blocking("Backup Error", &reason);
        }
        BackupOutcome::Unchanged | BackupOutcome::Cancelled | BackupOutcome::Asking => {}
    }
}

/// R-MD-8: acts on the exit backup's outcome. `in_close_frame` is true in the frame of the close
/// request itself, where the close can still be cancelled or allowed to go ahead; afterwards the
/// window is already held open and is closed with a command.
///
/// A written backup shows the small native message, and the window closes once it is dismissed
/// (a toast or an alert would not be seen). A first failure keeps the window open with the alert;
/// a second one is shown in the message and the window closes. An exit that wrote nothing says
/// nothing.
fn finish_exit(cx: &mut UiCtx, ctx: &egui::Context, outcome: &BackupOutcome, in_close_frame: bool) {
    let hold = |ctx: &egui::Context| {
        if in_close_frame {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    };
    match outcome {
        BackupOutcome::Failed(_) if !cx.jobs.exit.failed => {
            cx.jobs.exit.failed = true;
            hold(ctx);
        }
        BackupOutcome::Saved(path) => {
            cx.jobs.exit.done = true;
            hold(ctx);
            let text = format!("Backup saved to: {}", path.display());
            cx.tell("Backup Saved", &text, AfterMessage::CloseWindow);
        }
        BackupOutcome::Failed(reason) => {
            log::warn!("the backup on exit failed: {reason}");
            cx.jobs.exit.done = true;
            hold(ctx);
            cx.tell("Backup Error", reason, AfterMessage::CloseWindow);
        }
        BackupOutcome::Unchanged | BackupOutcome::Cancelled => {
            cx.jobs.exit.done = true;
            close_window(cx, ctx, in_close_frame);
        }
        BackupOutcome::Asking => {}
    }
}

/// Lets the window close. In the frame of the close request that means not cancelling it; later it
/// means sending `Close`. With `quit_on_close` the app quits instead (see the module docs), and the
/// close is held until the process ends.
pub(crate) fn close_window(cx: &mut UiCtx, ctx: &egui::Context, in_close_frame: bool) {
    // `quit` is only called once; it returns false where the platform has no such quit.
    if cx.jobs.exit.quit_on_close && (cx.jobs.exit.quitting || crate::quit::quit()) {
        cx.jobs.exit.quitting = true;
        if in_close_frame {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        return;
    }
    if !in_close_frame {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

/// R-MD-8: a backup unless the newest one already holds the current data. With no usable folder there
/// is nothing to compare, so this goes on to `run_backup`, which asks for one or reports it.
fn run_exit_backup(cx: &mut UiCtx, ask: Ask) -> BackupOutcome {
    if let Some(folder) = backup::backup_folder(cx.engine)
        && backup::backup_is_current(cx.engine, &folder)
    {
        return BackupOutcome::Unchanged;
    }
    run_backup(cx, ask)
}

/// Writes a backup (R-MD-7). Asks for a folder when none is set; a cancelled pick does nothing.
fn run_backup(cx: &mut UiCtx, ask: Ask) -> BackupOutcome {
    match backup::backup_folder(cx.engine) {
        Some(path) if !path.as_os_str().is_empty() => backup_into(cx, &path),
        _ => match ask {
            Ask::Later(purpose) => {
                cx.ask_file(purpose, FileAsk::folder(FOLDER_TITLE));
                BackupOutcome::Asking
            }
            Ask::Now => match cx.files.ask_blocking(&FileAsk::folder(FOLDER_TITLE)) {
                Some(folder) => backup_into_new_folder(cx, &folder),
                None => BackupOutcome::Cancelled,
            },
        },
    }
}

/// Writes a backup into `folder`. A folder that has gone missing is forgotten and reported.
fn backup_into(cx: &mut UiCtx, folder: &Path) -> BackupOutcome {
    if !folder.is_dir() {
        // An empty path is the "no folder" setting, so the next backup asks again.
        if let Err(e) = backup::set_backup_folder(cx.engine, Path::new("")) {
            log::warn!("could not clear the backup folder: {e}");
        }
        let reason = "Backup folder access lost. Please choose the folder again.";
        cx.dialogs.alert("Backup Error", reason);
        return BackupOutcome::Failed(reason.to_owned());
    }
    match backup::perform_backup(cx.engine, folder) {
        Ok(path) => {
            cx.toasts.show_for(
                format!("Backup saved to: {}", path.display()),
                ToastKind::Success,
                BACKUP_TOAST_SECS,
            );
            BackupOutcome::Saved(path)
        }
        Err(e) => {
            cx.dialogs.alert("Backup Error", e.to_string());
            BackupOutcome::Failed(e.to_string())
        }
    }
}
