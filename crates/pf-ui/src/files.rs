//! Native file dialogs and "open in default app", behind a trait so tests can fake them.
//!
//! Dialogs never block the frame. `ask` and `tell` start one and return a [`Pending`] answer that
//! the app polls on later frames. On macOS rfd shows them as sheets on the window
//! (`beginSheetModalForWindow:completionHandler:`), so AppKit's modal loop never runs inside winit's
//! event handler, where an event arriving during the dialog would abort the app. The blocking
//! variants are only for `on_exit`, when the app is already terminating and there is no later frame.

use std::cell::RefCell;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// What to ask the user for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileAsk {
    /// One existing file. Empty `extensions` means any file.
    File {
        /// Panel title.
        title: String,
        /// Allowed extensions, without the dot.
        extensions: Vec<String>,
    },
    /// One folder.
    Folder {
        /// Panel title.
        title: String,
    },
    /// Where to save a new file.
    Save {
        /// Panel title.
        title: String,
        /// The file name filled in.
        default_name: String,
        /// Allowed extensions, without the dot.
        extensions: Vec<String>,
    },
}

impl FileAsk {
    /// Asks for one file with one of `extensions` (any file when empty).
    pub fn file(title: &str, extensions: &[&str]) -> Self {
        Self::File {
            title: title.to_owned(),
            extensions: extensions.iter().map(|e| (*e).to_owned()).collect(),
        }
    }

    /// Asks for a folder.
    pub fn folder(title: &str) -> Self {
        Self::Folder {
            title: title.to_owned(),
        }
    }

    /// Asks where to save `default_name`.
    pub fn save(title: &str, default_name: &str, extensions: &[&str]) -> Self {
        Self::Save {
            title: title.to_owned(),
            default_name: default_name.to_owned(),
            extensions: extensions.iter().map(|e| (*e).to_owned()).collect(),
        }
    }

    /// The panel title.
    fn title(&self) -> &str {
        match self {
            Self::File { title, .. } | Self::Folder { title } | Self::Save { title, .. } => title,
        }
    }

    /// The allowed extensions; empty for a folder or any file.
    fn extensions(&self) -> &[String] {
        match self {
            Self::File { extensions, .. } | Self::Save { extensions, .. } => extensions,
            Self::Folder { .. } => &[],
        }
    }

    /// The fake's record of this request, e.g. "pick_folder:Set Backup Folder".
    fn call_name(&self) -> String {
        match self {
            Self::File { title, .. } => format!("pick_file:{title}"),
            Self::Folder { title } => format!("pick_folder:{title}"),
            Self::Save { title, .. } => format!("save_file:{title}"),
        }
    }
}

/// An answer that arrives on a later frame. Poll it once per frame until it gives `Some`.
pub struct Pending<T> {
    future: Pin<Box<dyn Future<Output = T>>>,
}

impl<T: 'static> Pending<T> {
    /// An answer that is already known (the fake dialogs).
    pub fn ready(value: T) -> Self {
        Self::new(std::future::ready(value))
    }

    /// Wraps a future from rfd.
    pub fn new(future: impl Future<Output = T> + 'static) -> Self {
        Self {
            future: Box::pin(future),
        }
    }

    /// The answer, once it has arrived. `waker` is woken when it is worth polling again.
    pub fn poll(&mut self, waker: &Waker) -> Option<T> {
        match self.future.as_mut().poll(&mut Context::from_waker(waker)) {
            Poll::Ready(value) => Some(value),
            Poll::Pending => None,
        }
    }
}

impl<T> std::fmt::Debug for Pending<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pending")
    }
}

/// Native dialogs and opening files. The UI calls these on the UI thread only.
pub trait FileDialogs {
    /// Starts asking for a file or folder. The answer is `None` when the user cancels.
    fn ask(&self, ask: &FileAsk) -> Pending<Option<PathBuf>>;
    /// Starts showing a small native message with an OK button. The answer arrives on OK.
    fn tell(&self, title: &str, text: &str) -> Pending<()>;
    /// Asks and waits. Only for `on_exit`, which has no later frame (see the module docs).
    fn ask_blocking(&self, ask: &FileAsk) -> Option<PathBuf>;
    /// Shows a message and waits. Only for `on_exit`.
    fn tell_blocking(&self, title: &str, text: &str);
    /// Opens a file with the OS default app (`open <path>` on macOS).
    fn open_path(&self, path: &Path) -> Result<(), String>;
}

/// The rfd-backed implementation used by the desktop app.
pub struct RfdDialogs;

impl RfdDialogs {
    /// The rfd builder for `ask`, as an async (sheet) dialog.
    fn async_dialog(ask: &FileAsk) -> rfd::AsyncFileDialog {
        let mut dialog = rfd::AsyncFileDialog::new().set_title(ask.title());
        if !ask.extensions().is_empty() {
            dialog = dialog.add_filter("Files", ask.extensions());
        }
        if let FileAsk::Save { default_name, .. } = ask {
            dialog = dialog.set_file_name(default_name);
        }
        dialog
    }

    /// The rfd builder for `ask`, as a blocking dialog.
    fn blocking_dialog(ask: &FileAsk) -> rfd::FileDialog {
        let mut dialog = rfd::FileDialog::new().set_title(ask.title());
        if !ask.extensions().is_empty() {
            dialog = dialog.add_filter("Files", ask.extensions());
        }
        if let FileAsk::Save { default_name, .. } = ask {
            dialog = dialog.set_file_name(default_name);
        }
        dialog
    }

    /// The OK-only info message.
    fn message(title: &str, text: &str) -> rfd::AsyncMessageDialog {
        rfd::AsyncMessageDialog::new()
            .set_level(rfd::MessageLevel::Info)
            .set_title(title)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::Ok)
    }
}

impl FileDialogs for RfdDialogs {
    fn ask(&self, ask: &FileAsk) -> Pending<Option<PathBuf>> {
        let dialog = Self::async_dialog(ask);
        let path = |h: Option<rfd::FileHandle>| h.map(|h| h.path().to_path_buf());
        match ask {
            FileAsk::File { .. } => {
                let f = dialog.pick_file();
                Pending::new(async move { path(f.await) })
            }
            FileAsk::Folder { .. } => {
                let f = dialog.pick_folder();
                Pending::new(async move { path(f.await) })
            }
            FileAsk::Save { .. } => {
                let f = dialog.save_file();
                Pending::new(async move { path(f.await) })
            }
        }
    }

    fn tell(&self, title: &str, text: &str) -> Pending<()> {
        let f = Self::message(title, text).show();
        Pending::new(async move {
            f.await;
        })
    }

    fn ask_blocking(&self, ask: &FileAsk) -> Option<PathBuf> {
        let dialog = Self::blocking_dialog(ask);
        match ask {
            FileAsk::File { .. } => dialog.pick_file(),
            FileAsk::Folder { .. } => dialog.pick_folder(),
            FileAsk::Save { .. } => dialog.save_file(),
        }
    }

    fn tell_blocking(&self, title: &str, text: &str) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Info)
            .set_title(title)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }

    fn open_path(&self, path: &Path) -> Result<(), String> {
        let status = std::process::Command::new("open")
            .arg(path)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("open exited with {status}"))
        }
    }
}

/// What the fake dialogs have been asked and answered.
#[derive(Default)]
pub struct FakeState {
    /// Answers for file and folder requests, in call order.
    pub picks: std::collections::VecDeque<Option<PathBuf>>,
    /// Paths passed to `open_path`.
    pub opened: Vec<PathBuf>,
    /// One entry per call, e.g. "pick_folder:Set Backup Folder".
    pub calls: Vec<String>,
    /// While set, answers to `ask` and `tell` stay pending, as a real dialog's do until the user
    /// answers it.
    pub held: bool,
}

/// Test double. Clones share one state, so a test keeps a clone to inspect the app's calls.
#[derive(Clone, Default)]
pub struct FakeDialogs {
    inner: Rc<RefCell<FakeState>>,
}

impl FakeDialogs {
    /// Queues the answer to the next pick. `None` means the user cancelled.
    pub fn push_answer(&self, p: Option<PathBuf>) {
        self.inner.borrow_mut().picks.push_back(p);
    }

    /// Keeps the next answers pending until `release` (the user has not answered yet).
    pub fn hold(&self) {
        self.inner.borrow_mut().held = true;
    }

    /// Lets the held answers arrive.
    pub fn release(&self) {
        self.inner.borrow_mut().held = false;
    }

    /// `value`, once the fake is not held.
    fn later<T: Clone + 'static>(&self, value: T) -> Pending<T> {
        let inner = self.inner.clone();
        Pending::new(std::future::poll_fn(move |_| {
            if inner.borrow().held {
                Poll::Pending
            } else {
                Poll::Ready(value.clone())
            }
        }))
    }

    /// Every path opened so far.
    pub fn opened(&self) -> Vec<PathBuf> {
        self.inner.borrow().opened.clone()
    }

    /// Every call so far, in order.
    pub fn calls(&self) -> Vec<String> {
        self.inner.borrow().calls.clone()
    }

    /// Records `call`.
    fn record(&self, call: String) {
        self.inner.borrow_mut().calls.push(call);
    }

    /// Records `call` and returns the next queued answer (`None` when the queue is empty).
    fn answer(&self, call: String) -> Option<PathBuf> {
        let mut state = self.inner.borrow_mut();
        state.calls.push(call);
        state.picks.pop_front().flatten()
    }
}

impl FileDialogs for FakeDialogs {
    fn ask(&self, ask: &FileAsk) -> Pending<Option<PathBuf>> {
        let answer = self.answer(ask.call_name());
        self.later(answer)
    }

    fn tell(&self, title: &str, _text: &str) -> Pending<()> {
        self.record(format!("message:{title}"));
        self.later(())
    }

    fn ask_blocking(&self, ask: &FileAsk) -> Option<PathBuf> {
        self.answer(ask.call_name())
    }

    fn tell_blocking(&self, title: &str, _text: &str) {
        self.record(format!("message:{title}"));
    }

    fn open_path(&self, path: &Path) -> Result<(), String> {
        let mut state = self.inner.borrow_mut();
        state.calls.push(format!("open_path:{}", path.display()));
        state.opened.push(path.to_path_buf());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fake's answer to `ask`, which is ready on the first poll.
    fn answer(fake: &FakeDialogs, ask: FileAsk) -> Option<PathBuf> {
        fake.ask(&ask)
            .poll(Waker::noop())
            .expect("the fake answers at once")
    }

    #[test]
    /// Covers: file dialog fake (T13 spec). Answers come back in order, then None; calls recorded.
    fn fake_dialogs_returns_queued_answers_in_order() {
        let fake = FakeDialogs::default();
        fake.push_answer(Some(PathBuf::from("/a")));
        fake.push_answer(Some(PathBuf::from("/b")));
        assert_eq!(
            answer(&fake, FileAsk::folder("x")),
            Some(PathBuf::from("/a"))
        );
        assert_eq!(
            answer(&fake, FileAsk::file("y", &["md"])),
            Some(PathBuf::from("/b"))
        );
        assert_eq!(fake.ask_blocking(&FileAsk::folder("z")), None);
        assert_eq!(
            fake.calls(),
            vec!["pick_folder:x", "pick_file:y", "pick_folder:z"]
        );
    }

    #[test]
    /// Covers: file dialog fake (T13 spec). A queued `None` is a cancel; clones share state.
    fn fake_dialogs_clones_share_state_and_record_opens() {
        let fake = FakeDialogs::default();
        let shared = fake.clone();
        shared.push_answer(None);
        assert_eq!(answer(&fake, FileAsk::folder("cancel me")), None);
        assert!(fake.open_path(Path::new("/tmp/x.md")).is_ok());
        assert_eq!(shared.opened(), vec![PathBuf::from("/tmp/x.md")]);
        assert_eq!(shared.calls().len(), 2);
    }

    #[test]
    /// A held answer stays pending until released, then arrives.
    fn fake_dialogs_hold_answers_until_released() {
        let fake = FakeDialogs::default();
        fake.push_answer(Some(PathBuf::from("/a")));
        fake.hold();
        let mut pending = fake.ask(&FileAsk::folder("x"));
        assert_eq!(pending.poll(Waker::noop()), None);
        assert_eq!(pending.poll(Waker::noop()), None);
        fake.release();
        assert_eq!(pending.poll(Waker::noop()), Some(Some(PathBuf::from("/a"))));
    }
}
