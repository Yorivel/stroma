//! Stroma's questions from the core, asked in its window: a card there (`lib/questions.svelte.ts`), the same one the
//! interface's own questions use. The asking thread waits for the answer.
//!
//! The window is told that there is one, and fetches it. While nothing has fetched it (the page isn't there yet, or
//! doesn't answer), Windows' own dialog asks instead after [`UNSEEN`], so that a question is never lost. The
//! uninstaller and what runs before there is a window ask in that dialog straight away ([`Asker::WINDOWS`]).

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{Emitter, Manager, WebviewWindow};

use crate::commands::AppState;
use crate::desktop::{self, DialogKind};

/// How long the window has to fetch a question before Windows' dialog asks it: longer than a busy page takes.
const UNSEEN: Duration = Duration::from_secs(5);

/// A question's parts.
#[derive(Debug, Clone, Copy)]
pub struct Question<'a> {
    /// Its icon.
    pub kind: DialogKind,
    /// The question.
    pub message: &'a str,
    /// What is under it.
    pub detail: &'a str,
    /// Its buttons, with their `&` mnemonics.
    pub buttons: &'a [&'a str],
    /// The one Enter picks; None: Cancel (or OK), for what can't be undone.
    pub default: Option<usize>,
    /// Cancel after them; without it, OK.
    pub cancel: bool,
    /// The box to tick ("Do not ask me again").
    pub checkbox: Option<&'a str>,
}

/// The button chosen (None: Cancel, OK, Escape or the close button), and whether the box was ticked.
pub type Reply = (Option<usize>, bool);

/// The answer to [`Asker::ask_for_good`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForGood {
    /// It stays.
    No,
    /// Delete it for good.
    Yes,
    /// Delete it, and from now on without asking.
    Always,
}

/// Where questions are asked. Each blocks until it is answered: never on the main thread, which the window needs to
/// show it.
#[derive(Clone)]
pub struct Asker(Option<WebviewWindow>);

impl Asker {
    /// Windows' own dialogs, where there is no window of Stroma's.
    pub const WINDOWS: Self = Self(None);

    /// Cards in `window`.
    pub fn of(window: &WebviewWindow) -> Self {
        Self(Some(window.clone()))
    }

    /// Asks `message` (with `detail` under it): which of `buttons` was chosen, or None for Cancel. `default`: see
    /// [`Question::default`].
    pub fn ask(
        &self,
        kind: DialogKind,
        message: &str,
        detail: &str,
        buttons: &[&str],
        default: Option<usize>,
    ) -> Option<usize> {
        self.show(&Question { kind, message, detail, buttons, default, cancel: true, checkbox: None }).0
    }

    /// The sentence after "goes to the Recycle Bin": what happens to what the bin doesn't take, when the user chose not to
    /// be asked about that again (`confirm-permanent-delete`; the interface's `pastBin`).
    pub fn past_bin(&self) -> &'static str {
        let asks = |w: &WebviewWindow| w.state::<AppState>().settings().confirm_permanent_delete;
        if self.0.as_ref().is_none_or(asks) {
            ""
        } else {
            " What it doesn't take (it is turned off, or too small) is deleted for good."
        }
    }

    /// VS Code's question when the Recycle Bin refuses something, with the error (fileActions.ts): whether to delete it
    /// for good. `may_stop`: with "Do not ask me again", as VS Code's other questions have it; it counts only with a
    /// yes, as there.
    pub fn ask_for_good(&self, error: &str, may_stop: bool) -> ForGood {
        let reply = self.show(&Question {
            kind: DialogKind::Warning,
            message: "Failed to delete using the Recycle Bin. Do you want to permanently delete instead?",
            detail: &format!("{error}\n\nThis action is irreversible!"),
            buttons: &["&Delete Permanently"],
            default: None,
            cancel: true,
            checkbox: may_stop.then_some("Do not ask me again"),
        });
        match reply {
            (None, _) => ForGood::No,
            (Some(_), false) => ForGood::Yes,
            (Some(_), true) => ForGood::Always,
        }
    }

    /// Tells `message` (with `detail`), with only OK.
    pub fn tell(&self, kind: DialogKind, message: &str, detail: &str) {
        self.show(&Question { kind, message, detail, buttons: &[], default: None, cancel: false, checkbox: None });
    }

    /// [`Self::tell`] with a Copy before OK, as VS Code's About; whether Copy was chosen.
    pub fn tell_to_copy(&self, message: &str, detail: &str) -> bool {
        let (kind, buttons) = (DialogKind::Info, &["&Copy"]);
        self.show(&Question { kind, message, detail, buttons, default: Some(0), cancel: false, checkbox: None })
            .0
            .is_some()
    }

    pub fn show(&self, question: &Question) -> Reply {
        let Some(window) = &self.0 else { return desktop::show(0, question) };
        in_window(window, question)
            .unwrap_or_else(|| desktop::show(window.hwnd().map_or(0, |h| h.0 as isize), question))
    }
}

/// Asks `question` in `window`; None when nothing there took it.
fn in_window(window: &WebviewWindow, question: &Question) -> Option<Reply> {
    let questions = window.state::<Questions>();
    let (reply, replied) = channel();
    let id = questions.add(question, reply);
    if let Err(e) = window.emit("question", ()) {
        log::warn!("the window couldn't be told of a question: {e}");
    }
    match replied.recv_timeout(UNSEEN) {
        Ok(reply) => Some(reply),
        Err(RecvTimeoutError::Timeout) if !questions.withdraw_unseen(id) => replied.recv().ok(),
        Err(_) => {
            log::warn!("the window didn't take a question: asking in Windows' dialog");
            None
        }
    }
}

/// A question as the window gets it.
#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    id: u64,
    kind: DialogKind,
    message: String,
    detail: String,
    buttons: Vec<String>,
    default: Option<usize>,
    cancel: bool,
    checkbox: Option<String>,
}

/// One that waits for its answer.
struct Waiting {
    shown: Shown,
    /// Whether the window has fetched it.
    seen: bool,
    reply: Sender<Reply>,
}

/// The questions that wait for an answer in the window, the oldest first (managed state).
#[derive(Default)]
pub struct Questions(Mutex<Open>);

#[derive(Default)]
struct Open {
    last: u64,
    waiting: BTreeMap<u64, Waiting>,
}

impl Questions {
    fn open(&self) -> std::sync::MutexGuard<'_, Open> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn add(&self, question: &Question, reply: Sender<Reply>) -> u64 {
        let mut open = self.open();
        open.last += 1;
        let id = open.last;
        let shown = Shown {
            id,
            kind: question.kind,
            message: question.message.to_owned(),
            detail: question.detail.to_owned(),
            buttons: question.buttons.iter().map(|b| (*b).to_owned()).collect(),
            default: question.default,
            cancel: question.cancel,
            checkbox: question.checkbox.map(str::to_owned),
        };
        open.waiting.insert(id, Waiting { shown, seen: false, reply });
        id
    }

    /// All that wait: the window has them now (also those it had before it was loaded again).
    pub fn fetch(&self) -> Vec<Shown> {
        let each = |waiting: &mut Waiting| {
            waiting.seen = true;
            waiting.shown.clone()
        };
        self.open().waiting.values_mut().map(each).collect()
    }

    /// The window's answer to the question `id`.
    pub fn answer(&self, id: u64, reply: Reply) {
        let waiting = self.open().waiting.remove(&id);
        if let Some(waiting) = waiting {
            let _ = waiting.reply.send(reply);
        }
    }

    /// Takes the question `id` back unless the window has it; whether it was taken back.
    fn withdraw_unseen(&self, id: u64) -> bool {
        let mut open = self.open();
        let unseen = open.waiting.get(&id).is_some_and(|waiting| !waiting.seen);
        if unseen {
            open.waiting.remove(&id);
        }
        unseen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUESTION: Question = Question {
        kind: DialogKind::Warning,
        message: "Replace it?",
        detail: "",
        buttons: &["&Replace"],
        default: None,
        cancel: true,
        checkbox: None,
    };

    #[test]
    fn the_answer_reaches_who_asked() {
        let questions = Questions::default();
        let ((first, one), (second, two)) = (channel(), channel());
        let ids = (questions.add(&QUESTION, first), questions.add(&QUESTION, second));
        let shown: Vec<u64> = questions.fetch().iter().map(|q| q.id).collect();
        assert_eq!(shown, [ids.0, ids.1], "the oldest first");
        questions.answer(ids.1, (Some(0), true));
        questions.answer(ids.1, (None, false)); // (a second answer changes nothing)
        questions.answer(ids.0, (None, false));
        assert_eq!((one.recv(), two.recv()), (Ok((None, false)), Ok((Some(0), true))));
        assert!(questions.fetch().is_empty());
    }

    #[test]
    fn only_a_question_nobody_fetched_is_taken_back() {
        let questions = Questions::default();
        let id = questions.add(&QUESTION, channel().0);
        questions.fetch();
        assert!(!questions.withdraw_unseen(id));
        assert_eq!(questions.fetch().len(), 1, "a page that is loaded again gets it once more");
        let unseen = questions.add(&QUESTION, channel().0);
        assert!(questions.withdraw_unseen(unseen));
        assert_eq!(questions.fetch().len(), 1);
    }
}
