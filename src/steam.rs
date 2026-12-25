//! Finds the Baldur's Gate 3 folder.

use std::path::PathBuf;

use crate::db::data_folder;

const GAME: &str = "Baldurs Gate 3";

// "where did you install it" "idk D drive somewhere" truly the hardest boss
pub fn find() -> Option<PathBuf> {
    let mut out = vec![];
    for root in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"].map(PathBuf::from) {
        if let Ok(src) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
            // "path"  "D:\\SteamLibrary"
            for line in src.lines() {
                let p: Vec<&str> = line.split('"').collect();
                if p.len() >= 4 && p[1] == "path" {
                    out.push(PathBuf::from(p[3].replace(r"\\", r"\")).join("steamapps").join("common").join(GAME));
                }
            }
        }
        out.push(root.join("steamapps").join("common").join(GAME));
    }
    for letter in 'C'..='Z' {
        for rel in [r"SteamLibrary\steamapps\common", r"Steam\steamapps\common", "Games", "GOG Games", r"GOG Galaxy\Games", "games installer"] {
            for game in [GAME, "Baldur's Gate 3"] {
                out.push(PathBuf::from(format!(r"{letter}:\{rel}\{game}")));
            }
        }
    }
    out.into_iter().find(|p| data_folder(p).is_some())
}
