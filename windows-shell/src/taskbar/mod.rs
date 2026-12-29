mod clock;
mod start_button;
mod system_tray;

pub use clock::Clock;
pub use start_button::StartButton;
pub use system_tray::SystemTray;

use crate::theme::Theme;
use egui::{CentralPanel, Context, Frame, Rounding, Stroke, Vec2};

const HEIGHT: f32 = 48.0;
const RADIUS: f32 = 8.0;

pub struct Taskbar {
    theme: Theme,
    clock: Clock,
    start_button: StartButton,
    tray: SystemTray,
    start_open: bool,
}

impl Taskbar {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            theme: Theme::dark(),
            clock: Clock::default(),
            start_button: StartButton::default(),
            tray: SystemTray::default(),
            start_open: false,
        }
    }
}

impl eframe::App for Taskbar {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));

        let t = &self.theme;

        CentralPanel::default()
            .frame(Frame::none())
            .show(ctx, |ui| {
                let available = ui.available_size();
                let pill_w = available.x.min(800.0);
                let pill_h = HEIGHT;
                let pill_x = (available.x - pill_w) / 2.0;
                let pill_y = available.y - pill_h - 4.0;
                let pill_rect = egui::Rect::from_min_size(
                    egui::pos2(pill_x, pill_y),
                    Vec2::new(pill_w, pill_h),
                );

                // Mica-style pill background
                ui.painter().rect(
                    pill_rect,
                    Rounding::same(RADIUS),
                    t.taskbar_bg,
                    Stroke::new(1.0_f32, t.taskbar_border),
                );

                let inner = pill_rect.shrink(8.0);

                // Start button (left)
                let start_resp = self
                    .start_button
                    .show(ui, inner.left_center(), t);
                if start_resp.clicked() {
                    self.start_open = !self.start_open;
                }

                // Pinned icon row (centred)
                let icons: &[&str] = &["⊞", "🗂", "🌐", "✉"];
                let icon_size = 32.0_f32;
                let gap = 4.0_f32;
                let total_w = icons.len() as f32 * (icon_size + gap) - gap;
                let mut ix = pill_rect.center().x - total_w / 2.0;
                for label in icons {
                    let r = egui::Rect::from_min_size(
                        egui::pos2(ix, inner.top()),
                        Vec2::splat(icon_size),
                    );
                    let resp = ui.allocate_rect(r, egui::Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, Rounding::same(4.0), t.icon_hover_bg);
                    }
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        *label,
                        egui::FontId::proportional(20.0),
                        t.icon_fg,
                    );
                    ix += icon_size + gap;
                }

                // Right side: tray then clock
                let tray_w = self.tray.show(ui, inner.right_center(), t);
                self.clock
                    .show(ui, egui::pos2(inner.right() - tray_w - 8.0, inner.center().y), t);

                // Start menu
                if self.start_open {
                    show_start_menu(ui, pill_rect, t);
                }
            });
    }
}

fn show_start_menu(ui: &mut egui::Ui, taskbar: egui::Rect, t: &Theme) {
    let (w, h) = (640.0_f32, 480.0_f32);
    let rect = egui::Rect::from_min_size(
        egui::pos2(taskbar.center().x - w / 2.0, taskbar.top() - h - 8.0),
        Vec2::new(w, h),
    );
    ui.painter().rect(
        rect,
        Rounding::same(12.0),
        t.taskbar_bg,
        Stroke::new(1.0_f32, t.taskbar_border),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "开始菜单 — 开发中",
        egui::FontId::proportional(20.0),
        t.icon_fg,
    );
}

