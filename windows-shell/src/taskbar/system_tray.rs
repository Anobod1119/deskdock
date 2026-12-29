use crate::theme::Theme;
use egui::{FontId, Pos2, Ui};

/// Placeholder system tray: network / volume / battery glyphs.
#[derive(Default)]
pub struct SystemTray;

impl SystemTray {
    /// Draws the tray right-aligned to `right`, returns width consumed.
    pub fn show(&mut self, ui: &mut Ui, right: Pos2, t: &Theme) -> f32 {
        let glyphs = ["🔈", "📶", "🔋"];
        let mut x = right.x;
        for g in glyphs.iter().rev() {
            x -= 20.0;
            ui.painter().text(
                Pos2::new(x + 10.0, right.y),
                egui::Align2::CENTER_CENTER,
                *g,
                FontId::proportional(14.0),
                t.icon_fg,
            );
        }
        right.x - x
    }
}
