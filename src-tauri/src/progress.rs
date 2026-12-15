//! Work going on in the background, for the status bar to show, as VS Code's window progress
//! (`progressService.ts` `withWindowProgress`): one item, the newest task's "<title>: <message>" behind a spinning
//! icon. The core keeps the tasks; every change sends the whole list (`progress` events), and a window that opens
//! later reads it (`progress_tasks`).

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

/// A task in progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Task {
    /// Which task (one of each at a time).
    pub id: &'static str,
    /// What it is ("Setting up 7-Zip").
    pub title: String,
    /// How far it is ("Downloading (45%)"), when it says.
    pub message: Option<String>,
}

/// What a [`Told`] tells: per mille, and what is being done.
type Tell<'a> = dyn FnMut(u32, &str) + Send + 'a;

/// How far one piece of work is, told on only when it got further or does something else (a plugin reports from several
/// threads, and for every file).
pub struct Told<'a>(Mutex<(u32, String, Box<Tell<'a>>)>);

impl<'a> Told<'a> {
    /// `tell` gets how far it is, per mille and never back, and what is being done.
    pub fn new(tell: impl FnMut(u32, &str) + Send + 'a) -> Self {
        Self(Mutex::new((0, String::new(), Box::new(tell))))
    }

    /// It is `done` (0 to 1), `doing` this from now on (empty: the same as before).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // (0 to 1000)
    pub fn tell(&self, done: f32, doing: &str) {
        let mut told = lock(&self.0);
        let (mille, before, tell) = &mut *told;
        let now = ((done.clamp(0.0, 1.0) * 1000.0) as u32).max(*mille);
        let other = !doing.is_empty() && doing != before;
        if now == *mille && !other {
            return;
        }
        *mille = now;
        if other {
            doing.clone_into(before);
        }
        tell(now, before);
    }
}

/// The tasks in progress, newest first (VS Code's stack).
#[derive(Default)]
pub struct Tasks(Mutex<Vec<Task>>);

impl Tasks {
    /// The tasks now.
    pub fn list(&self) -> Vec<Task> {
        lock(&self.0).clone()
    }
}

/// Starts or moves on a task: shown until [`done`].
pub fn report(app: &AppHandle, id: &'static str, title: &str, message: Option<String>) {
    change(app, |tasks| {
        let task = Task { id, title: title.to_owned(), message };
        match tasks.iter_mut().find(|t| t.id == id) {
            Some(t) => *t = task,
            None => tasks.insert(0, task),
        }
    });
}

/// Ends a task.
pub fn done(app: &AppHandle, id: &'static str) {
    change(app, |tasks| tasks.retain(|t| t.id != id));
}

fn change(app: &AppHandle, f: impl FnOnce(&mut Vec<Task>)) {
    let tasks = app.state::<Tasks>();
    let list = {
        let mut tasks = lock(&tasks.0);
        f(&mut tasks);
        tasks.clone()
    };
    let _ = app.emit("progress", list);
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
