// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = pi_desktop_lib::run() {
        eprintln!("Pi Desktop failed to start: {error}");
    }
}
