use crate::theme::Theme;
use egui::{FontId, Pos2, Rounding, Sense, Ui, Vec2, Rect};

pub fn show(ui: &mut Ui, right: Pos2, t: &Theme) -> f32 {
    let items  = [("🔈", "音量"), ("📶", "网络"), ("🔋", "电源")];
    let item_w = 32.0_f32;
    let total  = items.len() as f32 * item_w;
    let start  = right.x - total;

    for (i, (icon, tip)) in items.iter().enumerate() {
        let x = start + i as f32 * item_w;
        let r = Rect::from_min_size(
            Pos2::new(x, right.y - 16.0),
            Vec2::new(item_w, 32.0),
        );
        let resp = ui.allocate_rect(r, Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, Rounding::same(5.0), t.icon_hover_bg);
            let g = ui.painter().layout_no_wrap(
                tip.to_string(), FontId::proportional(11.0), t.clock_fg,
            );
            ui.painter().galley(
                Pos2::new(r.center().x - g.size().x / 2.0, r.top() - 20.0),
                g, t.clock_fg,
            );
        }
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            *icon,
            FontId::proportional(16.0),
            t.icon_fg,
        );
    }
    total
}
