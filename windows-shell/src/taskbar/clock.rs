use crate::theme::Theme;
use egui::{FontId, Pos2, Ui};

#[derive(Default)]
pub struct Clock;

pub fn show(ui: &mut Ui, right: Pos2, t: &Theme) {
    let now      = chrono::Local::now();
    let time_str = now.format("%H:%M").to_string();
    let date_str = now.format("%m/%d").to_string();

    for (i, (text, size)) in [(&time_str, 15.0_f32), (&date_str, 11.0_f32)].iter().enumerate() {
        let g = ui.painter().layout_no_wrap(
            text.to_string(),
            FontId::proportional(*size),
            t.clock_fg,
        );
        let w = g.size().x;
        let y = right.y + (i as f32 - 0.5) * 14.0 - 1.0;
        ui.painter().galley(Pos2::new(right.x - w, y), g, t.clock_fg);
    }
}
