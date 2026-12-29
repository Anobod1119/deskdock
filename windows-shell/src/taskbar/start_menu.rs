use crate::theme::Theme;
use egui::{FontId, Rounding, Stroke, Ui, Vec2};

/// 推荐的快捷入口
const PINS: &[(&str, &str)] = &[
    ("📁", "文件夹"),
    ("🌐", "浏览器"),
    ("⚙", "设置"),
    ("🎵", "音乐"),
    ("📷", "相机"),
    ("✉", "邮件"),
];

pub fn show(ui: &mut Ui, w: f32, h: f32, t: &Theme) {
    let rect = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(w, h));

    // 背景
    ui.painter().rect(
        rect,
        Rounding::same(14.0),
        t.taskbar_bg,
        Stroke::new(1.0_f32, t.taskbar_border),
    );

    // 标题
    ui.painter().text(
        rect.min + Vec2::new(28.0, 22.0),
        egui::Align2::LEFT_CENTER,
        "已固定",
        FontId::proportional(13.0),
        t.clock_fg,
    );

    // 图标网格 3×2
    let icon_sz = 56.0_f32;
    let gap     = 16.0_f32;
    let start_x = rect.min.x + 28.0;
    let start_y = rect.min.y + 46.0;

    for (i, (icon, label)) in PINS.iter().enumerate() {
        let col = i % 3;
        let row = i / 3;
        let ix  = start_x + col as f32 * (icon_sz + gap);
        let iy  = start_y + row as f32 * (icon_sz + gap + 18.0);

        let icon_rect = egui::Rect::from_min_size(
            egui::pos2(ix, iy),
            Vec2::splat(icon_sz),
        );
        let resp = ui.allocate_rect(icon_rect, egui::Sense::click());
        let bg   = if resp.hovered() { t.icon_hover_bg } else { egui::Color32::TRANSPARENT };
        ui.painter().rect_filled(icon_rect, Rounding::same(10.0), bg);

        // 大图标
        ui.painter().text(
            icon_rect.center() - Vec2::new(0.0, 6.0),
            egui::Align2::CENTER_CENTER,
            *icon,
            FontId::proportional(28.0),
            t.icon_fg,
        );
        // 标签
        ui.painter().text(
            egui::pos2(icon_rect.center().x, icon_rect.bottom() + 10.0),
            egui::Align2::CENTER_CENTER,
            *label,
            FontId::proportional(11.0),
            t.clock_fg,
        );
    }

    // 底部电源按钮
    let power_y = rect.max.y - 32.0;
    let power_x = rect.max.x - 48.0;
    let pr = egui::Rect::from_min_size(
        egui::pos2(power_x, power_y - 12.0),
        Vec2::new(32.0, 24.0),
    );
    let resp = ui.allocate_rect(pr, egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(pr, Rounding::same(6.0), t.icon_hover_bg);
    }
    ui.painter().text(
        pr.center(),
        egui::Align2::CENTER_CENTER,
        "⏻",
        FontId::proportional(18.0),
        t.icon_fg,
    );
}
