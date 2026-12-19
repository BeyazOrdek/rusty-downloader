#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod downloader;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Rusty Downloader")
        .with_inner_size([820.0, 520.0])
        .with_min_inner_size([560.0, 360.0]);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Rusty Downloader",
        options,
        Box::new(|cc| Ok(Box::new(app::RustyDownloaderApp::new(cc)))),
    )
}
