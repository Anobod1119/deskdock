use crate::theme::Theme;
use egui::{FontId, Pos2, Rect, Rounding, Sense, Ui, Vec2};
use std::time::{SystemTime, UNIX_EPOCH};

/// Live clock + date, Win11 style.
#[derive(Default)]
pub struct Clock {
    _anchor: SystemTime,
}

impl Clock {
    pub fn show(&mut self, ui: &mut Ui, right: Pos2, t: &Theme) {
        let now = chrono::Local::now();
        let time_text = now.format("%H:%M").to_string();
        let date_text = now.format("%Y/%m/%d").to_string();

        // Two stacked lines, right-aligned against `right.x`.
        let mut y = right.y - 14.0;
        for text in [time_text, date_text] {
            let galley = ui.painter().layout_no_wrap(
                text,
                FontId::proportional(13.0),
                t.clock_fg,
            );
            let w = galley.size().x;
            let pos = Pos2::new(right.x - w, y);
            ui.painter().galley(pos, galley, t.clock_fg);
            y += 16.0;
        }
    }
}
