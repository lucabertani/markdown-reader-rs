#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assoc;
mod config;
mod editor;
mod icons;
mod images;
mod markdown;
mod math;
mod mermaid;
mod pdf;
mod renderer;
mod theme;
mod watcher;

use std::path::PathBuf;

use app::MarkdownApp;
use config::AppConfig;

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let initial_file = std::env::args_os().nth(1).map(PathBuf::from);
    let config = AppConfig::load();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Markdown Preview")
        .with_inner_size([config.window_width, config.window_height])
        .with_min_inner_size([360.0, 280.0])
        .with_drag_and_drop(true);

    if let (Some(x), Some(y)) = (config.window_x, config.window_y) {
        viewport = viewport.with_position([x, y]);
    }
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Markdown Preview",
        options,
        Box::new(move |cc| Ok(Box::new(MarkdownApp::new(cc, config, initial_file)))),
    )
}
