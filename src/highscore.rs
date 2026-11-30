//! High-score persistence: a plain integer in a text file (same format as tetris-cpp's `.highscore`),
//! in the folder `platform::data_dir` gives.

use std::path::PathBuf;

use crate::platform;

fn path() -> Option<PathBuf> {
    platform::data_dir().map(|dir| dir.join("highscore"))
}

pub fn load() -> u32 {
    path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

pub fn save(score: u32) {
    let Some(p) = path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(p, format!("{score}\n"));
}
