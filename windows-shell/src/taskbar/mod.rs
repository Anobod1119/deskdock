mod clock;
mod start_button;
mod start_menu;
mod system_tray;
mod launcher;

use crate::theme::Theme;
use crate::win32;
use egui::{Area, CentralPanel, Context, Frame, Id, Order, Rounding, Stroke, Vec2};

const BAR_H:    f32 = 52.0;
const MARGIN:   f32 = 6.0;
const PILL_MAX: f32 = 960.0;
const RADIUS:   f32 = 10.0;
const MENU_W:   f32 = 640.0;
const MENU_H:   f32 = 500.0;

pub struct Taskbar {
    theme:       Theme,
    start_open:  bool,
    hwnd:        Option<*mut std::ffi::c_void>,
    sw:          f32,
    sh:          f32,
    initialized: bool,
    pins:        Vec<launcher::PinnedApp>,
}

unsafe impl Send for Taskbar {}
unsafe impl Sync for Taskbar {}

impl Taskbar {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            theme:       Theme::dark(),
            start_open:  false,
            hwnd:        None,
            sw:          0.0,
            sh:          0.0,
            initialized: false,
            pins:        launcher::default_pins(),
        }
    }
}

impl eframe::App for Taskbar {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_secs(1));

        let screen = ctx.screen_rect();
        self.sw = screen.width();
        self.sh = screen.height();
        let sw  = self.sw;
        let sh  = self.sh;
        let ppp = ctx.pixels_per_point();

        if !self.initialized && sw > 100.0 {
            if let Some(h) = win32::find_window("DeskDock Shell") {
                self.hwnd = Some(h);
                win32::force_topmost(h);
                set_hit(h, false, sw, sh, ppp);
            }
            self.initialized = true;
        }
        if let Some(h) = self.hwnd {
            win32::force_topmost(h);
        }

        let t = &self.theme;

        let pill_w = sw.min(PILL_MAX);
        let pill_x = (sw - pill_w) / 2.0;
        let pill_y = sh - BAR_H - MARGIN;
        let pill   = egui::Rect::from_min_size(
            egui::pos2(pill_x, pill_y),
            Vec2::new(pill_w, BAR_H),
        );

        // 收集需要启动的程序（避免 borrow 冲突）
        let mut launch_idx: Option<usize> = None;

        CentralPanel::default()
            .frame(Frame::none())
            .show(ctx, |ui| {

                ui.painter().rect(
                    pill, Rounding::same(RADIUS),
                    t.taskbar_bg,
                    Stroke::new(1.0_f32, t.taskbar_border),
                );

                let inner = pill.shrink(8.0);

                // 开始按钮
                let sr = start_button::show(ui, inner.left_center(), t);
                if sr.clicked() {
                    self.start_open = !self.start_open;
                    if let Some(h) = self.hwnd {
                        set_hit(h, self.start_open, sw, sh, ppp);
                    }
                }

                // 右侧托盘 + 时钟
                let right  = inner.right_center();
                let tray_w = system_tray::show(ui, right, t);
                clock::show(ui, egui::pos2(right.x - tray_w - 12.0, right.y), t);

                // 居中钉住图标
                let icon_sz  = 36.0_f32;
                let gap      = 10.0_f32;
                let n        = self.pins.len() as f32;
                let total    = n * icon_sz + (n - 1.0) * gap;
                let start_x  = pill.center().x - total / 2.0;

                for (i, pin) in self.pins.iter().enumerate() {
                    let r = egui::Rect::from_min_size(
                        egui::pos2(
                            start_x + i as f32 * (icon_sz + gap),
                            inner.center().y - icon_sz / 2.0,
                        ),
                        Vec2::splat(icon_sz),
                    );
                    let resp = ui.allocate_rect(r, egui::Sense::click());

                    // 悬停高亮
                    if resp.hovered() {
                        ui.painter().rect_filled(r, Rounding::same(6.0), t.icon_hover_bg);
                        // 名称 tooltip
                        let g = ui.painter().layout_no_wrap(
                            pin.label.clone(),
                            egui::FontId::proportional(11.0),
                            t.clock_fg,
                        );
                        let tx = r.center().x - g.size().x / 2.0;
                        let ty = r.top() - g.size().y - 6.0;
                        // tooltip 背景
                        let tip_rect = egui::Rect::from_min_size(
                            egui::pos2(tx - 4.0, ty - 2.0),
                            g.size() + Vec2::new(8.0, 4.0),
                        );
                        ui.painter().rect_filled(tip_rect, Rounding::same(4.0), t.taskbar_bg);
                        ui.painter().galley(egui::pos2(tx, ty), g, t.clock_fg);
                    }

                    // 图标
                    ui.painter().text(
                        r.center(), egui::Align2::CENTER_CENTER,
                        &pin.icon,
                        egui::FontId::proportional(22.0),
                        t.icon_fg,
                    );

                    if resp.clicked() {
                        launch_idx = Some(i);
                    }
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

        // 启动程序（在 borrow 结束后）
        if let Some(idx) = launch_idx {
            self.pins[idx].launch();
        }

        // 开始菜单浮层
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
