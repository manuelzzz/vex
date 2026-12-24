mod app;
mod left_panel;
mod overlays;
mod preview;
mod right_panel;
mod terminal_widget;
mod theme;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("VEX — Your agents orchestrator")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "VEX — Your agents orchestrator",
        options,
        Box::new(|cc| Ok(Box::new(app::VexApp::new(cc)))),
    )
}
