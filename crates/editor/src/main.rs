//! Desktop level editor for Superluna (`egui`/`eframe`).
//!
//! Run from the repository root:
//!   cargo run --release -p superluna-editor
//!   cargo run --release -p superluna-editor -- meadow-1

mod app;
mod art;
mod canvas;
mod model;

use app::EditorApp;
use eframe::egui;
use std::path::PathBuf;

fn find_repo_root() -> PathBuf {
    if let Ok(cwd) = std::env::current_dir()
        && cwd.join("content").join("entities.ron").is_file()
    {
        return cwd;
    }
    let manifest_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    if manifest_root.join("content").join("entities.ron").is_file() {
        return manifest_root.canonicalize().unwrap_or(manifest_root);
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn main() -> eframe::Result<()> {
    let initial_level = std::env::args().nth(1);
    let repo_root = find_repo_root();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Superluna Level Editor")
            .with_inner_size([1360.0, 820.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Superluna Level Editor",
        options,
        Box::new(move |cc| Ok(Box::new(EditorApp::new(cc, repo_root, initial_level)))),
    )
}
