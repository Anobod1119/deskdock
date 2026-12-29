use crate::theme::Theme;
use egui::{FontId, Pos2, Rect, Rounding, Sense, Ui, Vec2};

/// The Windows start button (four-square logo).
#[derive(Default)]
pub struct StartButton;

impl StartButton {
    pub fn show(&mut self, ui: &mut Ui, pos: Pos2, t: &Theme) -> egui::Response {
        let size = 32.0_f32;
        let rect = Rect::from_min_size(pos - Vec2::new(0.0, size / 2.0), Vec2::splat(size));
        let resp = ui.allocate_rect(rect, Sense::click());

        let bg = if resp.hovered() || resp.clicked() {
            t.start_btn_hover
        } else {
            t.start_btn_bg
        };
        if bg != egui::Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, Rounding::same(4.0), bg);
        }

        // Four-square Windows logo.
        let q = rect.shrink(6.0);
        let (qs, gap) = (q.size() / 2.0 - Vec2::new(1.0, 1.0), 2.0);
        let origins = [
            q.left_top(),
            egui::pos2(q.left() + qs.x + gap, q.top()),
            egui::pos2(q.left(), q.top() + qs.y + gap),
            egui::pos2(q.left() + qs.x + gap, q.top() + qs.y + gap),
        ];
        for o in origins {
            ui.painter().rect_filled(
                Rect::from_min_size(o, qs),
                Rounding::same(1.0),
                t.accent,
            );
        }

        resp
    }
}
