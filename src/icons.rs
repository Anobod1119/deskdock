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
icon_fn!(sidebar, "sidebar.svg");
icon_fn!(close, "close.svg");
icon_fn!(window, "window.svg");
