//! Design tokens shared by Launchpad and Stage Manager. Values are tuned to
//! feel like macOS on Windows: deep blacks, soft glass strokes and the familiar
//! system accent palette.

use gpui::{Rgba, rgba};

pub const FONT: &str = "Segoe UI";

// Text
pub fn text() -> Rgba {
    rgba(0xFFFFFFFF)
}
pub fn text_2() -> Rgba {
    rgba(0xFFFFFFC7)
}
pub fn text_3() -> Rgba {
    rgba(0xFFFFFF8F)
}
pub fn text_4() -> Rgba {
    rgba(0xFFFFFF5C)
}

// Accents
pub fn blue() -> Rgba {
    rgba(0x0A84FFFF)
}
pub fn green() -> Rgba {
    rgba(0x30D158FF)
}
pub fn red() -> Rgba {
    rgba(0xFF453AFF)
}

/// Gradient pairs used for placeholder app icons and placeholder window previews.
pub fn app_gradient(name: &str) -> (Rgba, Rgba) {
    let pairs: [(Rgba, Rgba); 8] = [
        (rgba(0x0A84FFFF), rgba(0x5E5CE6FF)),
        (rgba(0xBF5AF2FF), rgba(0x5E5CE6FF)),
        (rgba(0xFF375FFF), rgba(0xFF9F0AFF)),
        (rgba(0xFF9F0AFF), rgba(0xFF453AFF)),
        (rgba(0x30D158FF), rgba(0x64D2FFFF)),
        (rgba(0x64D2FFFF), rgba(0x0A84FFFF)),
        (rgba(0x5E5CE6FF), rgba(0xBF5AF2FF)),
        (rgba(0xFFD60AFF), rgba(0xFF9F0AFF)),
    ];
    let seed: u32 = name
        .bytes()
        .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    pairs[(seed as usize) % pairs.len()]
}
