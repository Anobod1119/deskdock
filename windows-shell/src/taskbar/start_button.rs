use crate::theme::Theme;
use egui::{Pos2, Rect, Rounding, Sense, Ui, Vec2};

pub fn show(ui: &mut Ui, center: Pos2, t: &Theme) -> egui::Response {
    let size = 38.0_f32;
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    let resp = ui.allocate_rect(rect, Sense::click());

    if resp.hovered() || resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, Rounding::same(8.0), t.icon_hover_bg);
    }

    // Win 徽标四格
    let pad = 9.0_f32;
    let gap = 2.5_f32;
    let q   = (size - pad * 2.0 - gap) / 2.0;
    let tl  = rect.min + Vec2::splat(pad);
    for row in 0..2_i32 {
        for col in 0..2_i32 {
            let ox = col as f32 * (q + gap);
            let oy = row as f32 * (q + gap);
            ui.painter().rect_filled(
                Rect::from_min_size(tl + Vec2::new(ox, oy), Vec2::splat(q)),
                Rounding::same(1.5),
                t.accent,
            );
        }
    }
    resp
}
