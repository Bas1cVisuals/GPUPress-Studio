#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod hardware;
mod icon;
mod media;
mod planner;
mod presets;
mod settings;
mod thumbnail;
mod worker;

use app::GpuPressApp;
use egui::ViewportBuilder;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("GPUPress")
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([980.0, 640.0])
            .with_drag_and_drop(true)
            .with_icon(icon::build_window_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "GPUPress",
        options,
        Box::new(|cc| Ok(Box::new(GpuPressApp::new(cc)))),
    )
}
