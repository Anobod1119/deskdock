//! Design tokens shared by the Dynamic Island, Launchpad and Stage Manager.
//! Values are tuned to feel like macOS on Windows: deep blacks, soft glass
//! strokes and the familiar system accent palette.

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

// Surfaces
pub fn island_bg_top() -> Rgba {
    rgba(0x1B1B1FFF)
}
pub fn island_bg_bottom() -> Rgba {
    rgba(0x040405FF)
}

// Accents
pub fn blue() -> Rgba {
    rgba(0x0A84FFFF)
}
pub fn indigo() -> Rgba {
    rgba(0x5E5CE6FF)
}
pub fn purple() -> Rgba {
    rgba(0xBF5AF2FF)
}
pub fn pink() -> Rgba {
    rgba(0xFF375FFF)
}
pub fn yellow() -> Rgba {
    rgba(0xFFD60AFF)
}
pub fn green() -> Rgba {
    rgba(0x30D158FF)
}
pub fn teal() -> Rgba {
    rgba(0x64D2FFFF)
}
pub fn red() -> Rgba {
    rgba(0xFF453AFF)
}

/// Gradient pairs used for placeholder app icons.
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

pub fn greeting(hour: u16) -> &'static str {
    match hour {
        5..=10 => "早上好",
        11..=13 => "中午好",
        14..=17 => "下午好",
        18..=22 => "晚上好",
        _ => "夜深了",
    }
}

pub fn weekday_cn(dow: u16) -> &'static str {
    match dow {
        0 => "周日",
        1 => "周一",
        2 => "周二",
        3 => "周三",
        4 => "周四",
        5 => "周五",
        _ => "周六",
    }
}
