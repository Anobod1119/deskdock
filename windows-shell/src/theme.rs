/// Win11 Fluent Design color tokens.
pub struct Theme {
    pub taskbar_bg: egui::Color32,
    pub taskbar_border: egui::Color32,
    pub icon_fg: egui::Color32,
    pub icon_hover_bg: egui::Color32,
    pub clock_fg: egui::Color32,
    pub start_btn_bg: egui::Color32,
    pub start_btn_hover: egui::Color32,
    pub accent: egui::Color32,
}

impl Theme {
    /// Dark Mica-style theme matching Windows 11 defaults.
    pub fn dark() -> Self {
        Self {
            taskbar_bg:      egui::Color32::from_rgba_premultiplied(32, 32, 32, 220),
            taskbar_border:  egui::Color32::from_rgba_premultiplied(255, 255, 255, 18),
            icon_fg:         egui::Color32::from_gray(230),
            icon_hover_bg:   egui::Color32::from_rgba_premultiplied(255, 255, 255, 20),
            clock_fg:        egui::Color32::from_gray(230),
            start_btn_bg:    egui::Color32::TRANSPARENT,
            start_btn_hover: egui::Color32::from_rgba_premultiplied(255, 255, 255, 20),
            accent:          egui::Color32::from_rgb(0, 103, 192),
        }
    }

    /// Light Mica theme.
    pub fn light() -> Self {
        Self {
            taskbar_bg:      egui::Color32::from_rgba_premultiplied(243, 243, 243, 230),
            taskbar_border:  egui::Color32::from_rgba_premultiplied(0, 0, 0, 18),
            icon_fg:         egui::Color32::from_gray(30),
            icon_hover_bg:   egui::Color32::from_rgba_premultiplied(0, 0, 0, 12),
            clock_fg:        egui::Color32::from_gray(30),
            start_btn_bg:    egui::Color32::TRANSPARENT,
            start_btn_hover: egui::Color32::from_rgba_premultiplied(0, 0, 0, 12),
            accent:          egui::Color32::from_rgb(0, 103, 192),
        }
    }
}
