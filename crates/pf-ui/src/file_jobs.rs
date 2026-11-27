//! The one file dialog or native message in progress, and what its answer is for.
//!
//! A dialog never blocks the frame (see `files`). `UiCtx::ask_file` starts one and records its
//! [`FilePurpose`]; `poll` runs at the end of every frame and, once the user answers, hands the
//! answer to the code that asked. While one is showing, further requests are ignored.

use std::path::PathBuf;
use std::sync::Arc;
use std::task::{Wake, Waker};

use pf_model::{AccountId, TransactionId};

use crate::app::UiCtx;
use crate::backup_flow::{self, ExitState};
use crate::dialogs::{csv_wizard, reconcile};
use crate::files::{FileAsk, Pending};
use crate::screens::{account, settings};

/// What a file dialog's answer is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilePurpose {
    /// Attach the file to this transaction (R-TXN-14).
    Attach(TransactionId),
    /// Open the CSV wizard for this account (T22).
    BankCsv(AccountId),
    /// Open the CSV wizard in Monarch mode (T22).
    MonarchCsv,
    /// Ask to wipe and import this Markdown file (R-MD-5).
    ImportMarkdown,
    /// Save this Markdown export there (R-MD-5).
    ExportMarkdown(String),
    /// Store the folder as `backupFolder` (Settings).
    BackupFolder,
    /// Store the folder, then back up into it (Cmd-S with no folder set, R-MD-7).
    BackupNow,
    /// Store the folder, then finish the exit backup (R-MD-8).
    ExitBackupFolder,
    /// Load the statement into the open Reconcile dialog (T30).
    Statement,
}

/// What to do once a native message is dismissed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterMessage {
    /// Nothing more.
    Nothing,
    /// Close the window (the exit backup's message, R-MD-8).
    CloseWindow,
}

/// The dialog and message in progress, and the exit backup's state.
#[derive(Debug, Default)]
pub struct FileJobs {
    pick: Option<(FilePurpose, Pending<Option<PathBuf>>)>,
    message: Option<(AfterMessage, Pending<()>)>,
    /// The backup made when the window closes (R-MD-8).
    pub exit: ExitState,
}

impl FileJobs {
    /// Whether a dialog or message is showing.
    pub fn busy(&self) -> bool {
        self.pick.is_some() || self.message.is_some()
    }
}

impl UiCtx<'_> {
    /// Starts asking for a file or folder; the answer goes to `purpose`'s handler on a later frame.
    /// Ignored while another dialog is showing.
    pub fn ask_file(&mut self, purpose: FilePurpose, ask: FileAsk) {
        if self.jobs.busy() {
            return;
        }
        let pending = self.files.ask(&ask);
        self.jobs.pick = Some((purpose, pending));
    }

    /// Starts showing a native message with an OK button; `after` runs once it is dismissed.
    pub fn tell(&mut self, title: &str, text: &str, after: AfterMessage) {
        let pending = self.files.tell(title, text);
        self.jobs.message = Some((after, pending));
    }
}

/// Repaints the app when rfd has an answer, so the next frame picks it up.
struct Repaint(egui::Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}

/// Collects any answer that has arrived and runs what it was for. Call once per frame, after the
/// screens and dialogs are drawn (a fake answer then lands in the frame that asked).
pub fn poll(cx: &mut UiCtx, ctx: &egui::Context) {
    let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
    let answered = match &mut cx.jobs.pick {
        Some((_, pending)) => pending.poll(&waker),
        None => None,
    };
    if let Some(answer) = answered
        && let Some((purpose, _)) = cx.jobs.pick.take()
    {
        dispatch(cx, ctx, purpose, answer);
        ctx.request_repaint();
    }
    let dismissed = match &mut cx.jobs.message {
        Some((_, pending)) => pending.poll(&waker).is_some(),
        None => false,
    };
    if dismissed && let Some((after, _)) = cx.jobs.message.take() {
        if after == AfterMessage::CloseWindow {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

/// Runs the code waiting for `answer`. A cancel (`None`) does nothing, except for the exit backup,
/// which still lets the window close.
fn dispatch(cx: &mut UiCtx, ctx: &egui::Context, purpose: FilePurpose, answer: Option<PathBuf>) {
    match (purpose, answer) {
        (FilePurpose::ExitBackupFolder, answer) => {
            backup_flow::exit_folder_chosen(cx, ctx, answer);
        }
        (_, None) => {}
        (FilePurpose::Attach(id), Some(path)) => account::edit::attach_chosen(cx, id, &path),
        (FilePurpose::BankCsv(id), Some(path)) => csv_wizard::bank_csv_chosen(cx, id, &path),
        (FilePurpose::MonarchCsv, Some(path)) => settings::monarch_csv_chosen(cx, &path),
        (FilePurpose::ImportMarkdown, Some(path)) => settings::import_file_chosen(cx, path),
        (FilePurpose::ExportMarkdown(content), Some(path)) => {
            settings::save_export(cx, &content, &path);
        }
        (FilePurpose::BackupFolder, Some(path)) => settings::backup_folder_chosen(cx, &path),
        (FilePurpose::BackupNow, Some(path)) => {
            backup_flow::backup_into_new_folder(cx, &path);
        }
        (FilePurpose::Statement, Some(path)) => reconcile::statement_chosen(cx, path),
    }
}
