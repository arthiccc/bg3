#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// roll for initiative
// (natural 1. the window opens facing the wall)
fn main() -> eframe::Result {
    bg3::run()
}
