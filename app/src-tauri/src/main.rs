//! Starts the Formwerk desktop app.

// Without a console window in release builds on Windows; debug builds keep it for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    formwerk_desktop::run();
}
