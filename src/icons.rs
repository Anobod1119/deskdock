//! Inline SVG icon constructors. Icons are loaded from `assets/icons/*.svg` at build time.

use gpui::{Svg, svg};

macro_rules! icon_fn {
    ($name:ident, $file:literal) => {
        pub fn $name() -> Svg {
            svg().data(include_bytes!(concat!("../assets/icons/", $file)))
        }
    };
}

icon_fn!(search, "search.svg");
icon_fn!(grid, "grid.svg");
icon_fn!(sidebar, "sidebar.svg");
icon_fn!(pin, "pin.svg");
icon_fn!(music, "music.svg");
icon_fn!(play, "play.svg");
icon_fn!(pause, "pause.svg");
icon_fn!(next, "next.svg");
icon_fn!(prev, "prev.svg");
icon_fn!(sparkles, "sparkles.svg");
icon_fn!(close, "close.svg");
icon_fn!(window, "window.svg");
icon_fn!(chevron_down, "chevron-down.svg");
