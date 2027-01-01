#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "windows"))]
compile_error!("9router-indicator is designed exclusively for native Windows.");

mod api;
mod app;
mod config;
mod models;
mod theme;
mod tray;
mod worker;

use app::{NineRouterApp, POPUP_H, POPUP_W};
use config::AppConfig;

fn main() -> eframe::Result<()> {
    let config = AppConfig::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("9router Indicator")
            .with_inner_size([POPUP_W, POPUP_H])
            .with_min_inner_size([POPUP_W, POPUP_H])
            .with_max_inner_size([POPUP_W, POPUP_H])
            .with_decorations(false)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_minimize_button(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_visible(false),
        ..Default::default()
    };

    eframe::run_native(
        "9router-indicator",
        options,
        Box::new(move |cc| Ok(Box::new(NineRouterApp::new(cc, config)))),
    )
}
