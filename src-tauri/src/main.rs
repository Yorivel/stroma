//! Stroma's executable: starts the app from the library crate (`lib.rs`).

// Release builds are a GUI app: no console window next to Stroma. Debug builds keep the console for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Started from a VS Code terminal (or anything else inside VS Code), Stroma inherits ELECTRON_RUN_AS_NODE=1, and so
    // would every app it opens: VS Code (the usual app for .toml files) would then start as plain Node, try to run
    // the file as a script and quit. Dropped before any thread starts.
    std::env::remove_var("ELECTRON_RUN_AS_NODE");
    stroma_lib::run();
}
