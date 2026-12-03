#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod engine;
mod export;
mod midi;
mod music;
mod plugins;
mod project;
mod sounds;
mod ui;

fn main() -> eframe::Result {
    // A copy of Oxbeat started only to look at one plug-in.
    if let Some(code) = plugins::scan::probe_main() {
        std::process::exit(code);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Oxbeat")
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([800.0, 500.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .expect("bundled icon is a valid PNG"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "Oxbeat",
        options,
        Box::new(|cc| Ok(Box::new(ui::OxbeatApp::new(cc)))),
    )
}
