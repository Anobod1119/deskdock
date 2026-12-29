mod taskbar;
mod theme;

use eframe::{egui, NativeOptions};
use egui::ViewportBuilder;

fn main() -> anyhow::Result<()> {
    // Transparent, borderless, always-on-top window the full screen size.
    // We draw only the taskbar pill inside it.
    let options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("DeskDock Shell")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top(),
        ..Default::default()
    };

    eframe::run_native(
        "DeskDock Shell",
        options,
        Box::new(|cc| Ok(Box::new(taskbar::Taskbar::new(cc)))),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
