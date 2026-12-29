mod clock;
mod start_button;
mod start_menu;
mod system_tray;

use crate::theme::Theme;
use crate::win32;
use egui::{Area, CentralPanel, Context, Frame, Id, Order, Rounding, Stroke, Vec2};

const BAR_H:    f32 = 52.0;
const MARGIN:   f32 = 6.0;
const PILL_MAX: f32 = 960.0;   // 更宽的 pill
const RADIUS:   f32 = 10.0;
const MENU_W:   f32 = 640.0;
const MENU_H:   f32 = 500.0;

pub struct Taskbar {
    theme:      Theme,
    start_open: bool,
    hwnd:       Option<*mut std::ffi::c_void>,
    sw:         f32,
    sh:         f32,
    initialized:bool,
}

unsafe impl Send for Taskbar {}
unsafe impl Sync for Taskbar {}

impl Taskbar {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            theme: Theme::dark(),
            start_open: false,
            hwnd: None,
            sw: 0.0,
            sh: 0.0,
            initialized: false,
        }
    }
}

impl eframe::App for Taskbar {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));

        // 从 egui 读真实逻辑像素（winit 已处理 DPI）
        let screen = ctx.screen_rect();
        self.sw = screen.width();
        self.sh = screen.height();
        let sw  = self.sw;
        let sh  = self.sh;
        let ppp = ctx.pixels_per_point();

        // 初始化一次
        if !self.initialized && sw > 100.0 {
            if let Some(h) = win32::find_window("DeskDock Shell") {
                self.hwnd = Some(h);
                win32::force_topmost(h);
                set_hit(h, false, sw, sh, ppp);
            }
            self.initialized = true;
        }

        // 每帧保持置顶
        if let Some(h) = self.hwnd {
            win32::force_topmost(h);
        }

        let t = &self.theme;

        // 任务栏 pill
        let pill_w = sw.min(PILL_MAX);
        let pill_x = (sw - pill_w) / 2.0;
        let pill_y = sh - BAR_H - MARGIN;
        let pill   = egui::Rect::from_min_size(
            egui::pos2(pill_x, pill_y),
            Vec2::new(pill_w, BAR_H),
        );

        CentralPanel::default()
            .frame(Frame::none())
            .show(ctx, |ui| {

                // Mica 半透明背景
                ui.painter().rect(
                    pill, Rounding::same(RADIUS),
                    t.taskbar_bg,
                    Stroke::new(1.0_f32, t.taskbar_border),
                );

                let inner = pill.shrink(8.0);

                // ── 开始按钮（左）──
                let sr = start_button::show(ui, inner.left_center(), t);
                if sr.clicked() {
                    self.start_open = !self.start_open;
                    if let Some(h) = self.hwnd {
                        set_hit(h, self.start_open, sw, sh, ppp);
                    }
                }

                // ── 右侧：托盘 + 时钟 ──
                let right  = inner.right_center();
                let tray_w = system_tray::show(ui, right, t);
                clock::show(ui, egui::pos2(right.x - tray_w - 12.0, right.y), t);

                // ── 居中图标行 ──
                // 避开左侧开始按钮(~50px)和右侧托盘+时钟(~140px)
                let left_edge  = pill_x + 56.0;
                let right_edge = right.x - tray_w - 100.0;
                let center_x   = (left_edge + right_edge) / 2.0;

                let icons   = ["🗂", "🌐", "✉", "🎵", "⚙"];
                let icon_sz = 36.0_f32;
                let gap     = 10.0_f32;
                let total   = icons.len() as f32 * (icon_sz + gap) - gap;
                let start_x = center_x - total / 2.0;

                for (i, label) in icons.iter().enumerate() {
                    let r = egui::Rect::from_min_size(
                        egui::pos2(
                            start_x + i as f32 * (icon_sz + gap),
                            inner.center().y - icon_sz / 2.0,
                        ),
                        Vec2::splat(icon_sz),
                    );
                    let resp = ui.allocate_rect(r, egui::Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, Rounding::same(6.0), t.icon_hover_bg);
                    }
                    ui.painter().text(
                        r.center(), egui::Align2::CENTER_CENTER,
                        *label,
                        egui::FontId::proportional(22.0),
                        t.icon_fg,
                    );
                }

                // 点击空白关闭开始菜单
                if self.start_open {
                    let close = ui.allocate_rect(
                        egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(sw, sh)),
                        egui::Sense::click(),
                    );
                    if close.clicked() {
                        self.start_open = false;
                        if let Some(h) = self.hwnd {
                            set_hit(h, false, sw, sh, ppp);
                        }
                    }
                }
            });

        // ── 开始菜单浮层 ──
        if self.start_open {
            let mx = sw / 2.0 - MENU_W / 2.0;
            let my = pill_y - MENU_H - 8.0;
            Area::new(Id::new("start_menu"))
                .order(Order::Foreground)
                .fixed_pos(egui::pos2(mx, my))
                .show(ctx, |ui| {
                    start_menu::show(ui, MENU_W, MENU_H, t);
                });
        }
    }
}

fn set_hit(hwnd: *mut std::ffi::c_void, menu_open: bool, sw: f32, sh: f32, ppp: f32) {
    let p = |v: f32| (v * ppp) as i32;

    let pill_w = sw.min(PILL_MAX);
    let pill_x = (sw - pill_w) / 2.0;
    let pill_y = sh - BAR_H - MARGIN;

    let mut rects = vec![(p(pill_x), p(pill_y), p(pill_x + pill_w), p(sh))];

    if menu_open {
        let mx = sw / 2.0 - MENU_W / 2.0;
        let my = pill_y - MENU_H - 8.0;
        rects.push((p(mx - 8.0), p(my - 8.0), p(mx + MENU_W + 8.0), p(pill_y)));
    }

    win32::set_hit_regions(hwnd, &rects);
}
