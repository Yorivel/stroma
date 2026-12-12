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
