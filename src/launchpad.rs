//! Launchpad: a full-screen glass overlay with a searchable grid of every app
//! registered in the Windows Start Menu.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, Entity, FontWeight, ImageSource,
    IntoElement, Render, SharedString, Subscription, Window, div, img, linear_color_stop,
    linear_gradient, px, rgba,
};

use crate::icons;
use crate::state::AppState;
use crate::theme;

const COLUMNS: usize = 7;
const CELL_W: f32 = 128.0;
const CELL_H: f32 = 140.0;
const GAP_X: f32 = 6.0;

pub struct LaunchpadView {
    state: Entity<AppState>,
    focus_handle: gpui::FocusHandle,
    query: String,
    focused: bool,
    _sub: Subscription,
}

impl LaunchpadView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let _sub = cx.observe(&state, |_, _, cx| cx.notify());
        let focus_handle = cx.focus_handle();
        Self {
            state,
            focus_handle,
            query: String::new(),
            focused: false,
            _sub,
        }
    }

    pub fn on_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.query.clear();
        self.focused = true;
        window.focus(&self.focus_handle, cx);
        window.activate_window();
        cx.notify();
    }

    pub fn on_close(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.focused = false;
        self.query.clear();
        cx.notify();
    }

    /// Called shortly after the window is shown to make sure it owns the
    /// keyboard even if another app held the foreground lock at open time.
    pub fn refocus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focused {
            return;
        }
        window.focus(&self.focus_handle, cx);
        window.activate_window();
        cx.notify();
    }

    fn push_query(&mut self, ch: &str, cx: &mut Context<Self>) {
        if self.query.chars().count() < 48 {
            self.query.push_str(ch);
            let state = self.state.clone();
            state.update(cx, |state, cx| {
                state.selection = 0;
                cx.notify();
            });
        }
        cx.notify();
    }

    fn on_key_down(
        &mut self,
        ev: &gpui::KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = ev.keystroke.key.as_str();
        let state = self.state.clone();
        match key {
            "escape" => state.update(cx, |s, cx| s.close_launchpad(cx)),
            "enter" => {
                let filtered = self.state.read(cx).filtered_apps(&self.query);
                let sel = self.state.read(cx).selection;
                if let Some(&app_index) = filtered.get(sel) {
                    state.update(cx, |s, cx| s.launch_app(app_index, cx));
                }
            }
            "backspace" => {
                self.query.pop();
                state.update(cx, |s, cx| {
                    s.selection = 0;
                    cx.notify();
                });
                cx.notify();
            }
            "up" => self.move_selection(-(COLUMNS as i32), cx),
            "down" => self.move_selection(COLUMNS as i32, cx),
            "left" => self.move_selection(-1, cx),
            "right" => self.move_selection(1, cx),
            "space" => self.push_query(" ", cx),
            _ => {
                if ev.keystroke.modifiers.control
                    || ev.keystroke.modifiers.alt
                    || ev.keystroke.modifiers.platform
                {
                    return;
                }
                let Some(ch) = ev.keystroke.key_char.as_ref() else {
                    return;
                };
                if ch.is_empty() || ch.chars().any(|c| c.is_control()) {
                    return;
                }
                let ch = ch.clone();
                self.push_query(&ch, cx);
            }
        }
    }

    fn move_selection(&mut self, delta: i32, cx: &mut Context<Self>) {
        let state = self.state.clone();
        let len = self.state.read(cx).filtered_apps(&self.query).len();
        if len == 0 {
            return;
        }
        state.update(cx, |s, cx| {
            if delta.abs() == 1 {
                s.selection = ((s.selection as i32 + delta) % len as i32 + len as i32) as usize;
            } else {
                let next = s.selection as i32 + delta;
                let clamped = next.clamp(0, len as i32 - 1);
                s.selection = clamped as usize;
            }
            cx.notify();
        });
    }
}

impl Render for LaunchpadView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let filtered = state.filtered_apps(&self.query);
        let selection = state.selection.min(filtered.len().saturating_sub(1));
        let total = state.apps.len();
        let loaded = state.apps_loaded;
        let selection_valid = !filtered.is_empty();
        let query = self.query.clone();
        let state_for_clicks = self.state.clone();
        let app_snapshots: Vec<(String, Option<std::sync::Arc<gpui::RenderImage>>)> = state
            .apps
            .iter()
            .map(|a| (a.name.clone(), a.icon.clone()))
            .collect();

        // ---- search bar ------------------------------------------------
        let caret = div()
            .w(px(1.5))
            .h(px(18.))
            .rounded(px(1.))
            .bg(theme::blue())
            .with_animation(
                "lp-caret",
                Animation::new(Duration::from_millis(1100)).repeat(),
                |el, delta| el.opacity(if delta < 0.55 { 1.0 } else { 0.0 }),
            );

        let search_text: AnyElement = if query.is_empty() {
            div()
                .flex()
                .items_center()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(rgba(0xFFFFFF73))
                        .child("搜索应用"),
                )
                .when(self.focused, |d| d.child(caret))
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(1.))
                .min_w(px(0.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text())
                        .child(SharedString::from(query.clone())),
                )
                .child(caret)
                .into_any_element()
        };

        let search_bar = div()
            .id("lp-search")
            .w(px(340.))
            .h(px(42.))
            .rounded_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(16.))
            .bg(if self.focused {
                rgba(0xFFFFFF22)
            } else {
                rgba(0xFFFFFF16)
            })
            .border_1()
            .border_color(rgba(0xFFFFFF2B))
            .cursor(gpui::CursorStyle::IBeam)
            .child(icons::search().size(px(17.)).text_color(theme::text_2()))
            .child(search_text);

        // ---- grid ------------------------------------------------------
        let rows: Vec<Vec<usize>> = filtered
            .chunks(COLUMNS)
            .map(|chunk| chunk.to_vec())
            .collect();

        let grid_width = COLUMNS as f32 * CELL_W + (COLUMNS as f32 - 1.0) * GAP_X;

        let mut grid = div()
            .w(px(grid_width))
            .flex()
            .flex_col()
            .gap(px(2.))
            .pt(px(26.))
            .pb(px(40.));

        if rows.is_empty() {
            let hint = if !loaded {
                "正在扫描开始菜单…"
            } else if query.is_empty() {
                "没有在开始菜单里找到应用"
            } else {
                "没有匹配的应用"
            };
            grid = grid.child(
                div()
                    .pt(px(120.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .text_size(px(15.))
                    .text_color(theme::text_3())
                    .child(hint),
            );
        }

        for row in rows {
            let mut row_div = div().flex().items_start().gap(px(GAP_X)).justify_center();
            for app_index in row {
                let flat_pos = filtered
                    .iter()
                    .position(|&i| i == app_index)
                    .unwrap_or(usize::MAX);
                let selected = selection_valid && flat_pos == selection;
                let (name, icon) = &app_snapshots[app_index];
                let name = name.clone();
                let icon = icon.clone();

                let cell = div()
                    .id(("lp-app", app_index))
                    .flex_none()
                    .w(px(CELL_W))
                    .h(px(CELL_H))
                    .rounded(px(22.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .pt(px(10.))
                    .overflow_hidden()
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgba(0xFFFFFF1F)))
                    .hover(|s| s.bg(rgba(0xFFFFFF22)))
                    .active(|s| s.bg(rgba(0xFFFFFF10)))
                    .on_click({
                        let state = state_for_clicks.clone();
                        move |_, _, cx| {
                            state.update(cx, |s, cx| s.launch_app(app_index, cx));
                        }
                    })
                    .child(app_icon(&name, icon, 56.0))
                    .child(
                        // Outer row centres short names; the inner label can shrink and
                        // ellipsizes long names at the end without clipping both sides.
                        div()
                            .w_full()
                            .min_w(px(0.))
                            .px(px(8.))
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .min_w(px(0.))
                                    .truncate()
                                    .text_left()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text())
                                    .child(SharedString::from(name)),
                            ),
                    );
                row_div = row_div.child(cell);
            }
            grid = grid.child(row_div);
        }

        let grid_area = div()
            .id("lp-scroll")
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .child(grid);

        // ---- footer ------------------------------------------------------
        let footer_text = if loaded {
            format!("共 {} 个应用 · 方向键选择 · Enter 打开 · Esc 关闭", total)
        } else {
            "正在扫描开始菜单…".to_string()
        };
        let footer = div()
            .w_full()
            .flex()
            .justify_center()
            .pb(px(18.))
            .pt(px(6.))
            .text_size(px(11.5))
            .text_color(rgba(0xFFFFFF66))
            .child(footer_text);

        div()
            .id("launchpad-root")
            .size_full()
            .relative()
            .overflow_hidden()
            .font_family(theme::FONT)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .flex_col()
            .items_center()
            // macOS-style tinted glass over the (blurred) desktop
            .bg(linear_gradient(
                165.0,
                linear_color_stop(rgba(0x171433D9), 0.0),
                linear_color_stop(rgba(0x060812E0), 1.0),
            ))
            .child(div().relative().pt(px(72.)).pb(px(26.)).child(search_bar))
            .child(grid_area)
            .child(footer)
    }
}

fn app_icon(name: &str, icon: Option<std::sync::Arc<gpui::RenderImage>>, size: f32) -> AnyElement {
    if let Some(icon) = icon {
        return img(ImageSource::Render(icon))
            .size(px(size))
            .into_any_element();
    }
    let (c1, c2) = theme::app_gradient(name);
    let letter = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "?".to_string());
    div()
        .size(px(size))
        .rounded(px(size * 0.24))
        .flex()
        .items_center()
        .justify_center()
        .bg(linear_gradient(
            145.0,
            linear_color_stop(c1, 0.0),
            linear_color_stop(c2, 1.0),
        ))
        .border_1()
        .border_color(rgba(0xFFFFFF26))
        .child(
            div()
                .text_size(px(size * 0.4))
                .font_weight(FontWeight::BOLD)
                .text_color(rgba(0xFFFFFFEB))
                .child(letter),
        )
        .into_any_element()
}
