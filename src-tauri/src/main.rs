//! Strata's executable: starts the app from the library crate (`lib.rs`).

// Release builds are a GUI app: no console window next to Strata. Debug builds keep the console for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    strata_lib::run();
}
