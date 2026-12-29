mod taskbar;
mod theme;
mod win32;

use eframe::{egui, NativeOptions};
use egui::ViewportBuilder;

fn main() -> anyhow::Result<()> {
    // 隐藏原生任务栏
    win32::set_native_taskbar_visible(false);

    let (sw, sh) = win32::screen_size_physical();

    let options = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("DeskDock Shell")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top()
            .with_inner_size(egui::vec2(sw as f32, sh as f32))
            .with_position(egui::pos2(0.0, 0.0)),
        ..Default::default()
    };

    let result = eframe::run_native(
        "DeskDock Shell",
        options,
        Box::new(|cc| Ok(Box::new(taskbar::Taskbar::new(cc)))),
    );

    // 程序退出时恢复原生任务栏
    win32::set_native_taskbar_visible(true);

    result.map_err(|e| anyhow::anyhow!("{e}"))
}
