#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod downloader;

use eframe::egui;

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Rusty Downloader")
        .with_inner_size([800.0, 500.0])
        .with_min_inner_size([560.0, 360.0]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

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
