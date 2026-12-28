//! Stage Manager: a glass sidebar on the left edge that groups open windows by
//! app and lets you switch stages (bring an app's windows to the foreground).

use std::collections::HashMap;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ObjectFit, Render, RenderImage,
    SharedString, Subscription, Window, div, img, linear_color_stop, linear_gradient, px, rgba,
};

use crate::icons;
use crate::state::AppState;
use crate::theme;
use crate::win::{self, OpenWindow};

pub struct StageManagerView {
    state: Entity<AppState>,
    _sub: Subscription,
}

struct Group {
    exe_path: String,
    app_name: String,
    windows: Vec<OpenWindow>,
    active: bool,
}

impl StageManagerView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let _sub = cx.observe(&state, |_, _, cx| cx.notify());
        Self { state, _sub }
    }

    pub fn on_open(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }
}

fn build_groups(
    windows: &[OpenWindow],
    active_exe: Option<&str>,
    override_exe: Option<&str>,
) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for w in windows {
        if let Some(g) = groups.iter_mut().find(|g| g.exe_path == w.exe_path) {
            g.windows.push(w.clone());
        } else {
            groups.push(Group {
                exe_path: w.exe_path.clone(),
                app_name: w.app_name.clone(),
                windows: vec![w.clone()],
                active: false,
            });
        }
    }
    // Mark the active stage: a stage picked manually wins; otherwise the group
    // owning the foreground window, else the foreground process' app group.
    let active_exe = active_exe.map(|s| s.to_lowercase());
    let override_exe = override_exe.map(|s| s.to_lowercase());
    for g in groups.iter_mut() {
        if let Some(picked) = override_exe.as_deref() {
            g.active = g.exe_path == picked;
            continue;
        }
        let owns_foreground = g.windows.iter().any(|w| w.active);
        let exe_matches = active_exe.as_deref() == Some(g.exe_path.as_str());
        g.active = owns_foreground
            || (exe_matches && !windows.iter().any(|w| w.active && w.exe_path != g.exe_path));
    }
    groups.sort_by_key(|g| if g.active { 0 } else { 1 });
    groups
}

impl Render for StageManagerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let windows = state.windows.clone();
        let active_exe = state.active_exe.clone();
        let override_exe = state.active_override.clone();
        let total_windows = windows.len();
        let previews: HashMap<isize, Arc<RenderImage>> = state.previews.clone();

        let groups = build_groups(&windows, active_exe.as_deref(), override_exe.as_deref());
        let state_for_clicks = self.state.clone();

        let mut body = div()
            .id("stage-scroll")
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pb(px(4.));

        if groups.is_empty() {
            body = body.child(
                div()
                    .mt(px(18.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(22.))
                    .rounded(px(16.))
                    .bg(rgba(0xFFFFFF0A))
                    .border_1()
                    .border_color(rgba(0xFFFFFF10))
                    .child(icons::window().size(px(24.)).text_color(theme::text_4()))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::text_3())
                            .child("暂无其他窗口"),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme::text_4())
                            .text_center()
                            .child("打开应用后，窗口会按应用分组显示在这里"),
                    ),
            );
        } else {
            // Groups are sorted with the active stage first.
            let has_active_stage = groups[0].active || groups.len() == 1;
            if has_active_stage {
                let active_group = &groups[0];
                let win = active_group
                    .windows
                    .iter()
                    .find(|w| w.active)
                    .or_else(|| active_group.windows.iter().find(|w| !w.minimized))
                    .unwrap_or(&active_group.windows[0]);
                body = body.child(section_label("当前舞台"));
                body = body.child(stage_card(
                    "stage-active",
                    win,
                    previews.get(&win.hwnd).cloned(),
                    &active_group.app_name,
                    &active_group.exe_path,
                    active_group.windows.len(),
                    true,
                    0,
                    state_for_clicks.clone(),
                ));
            }

            let others: Vec<&Group> = if has_active_stage {
                groups.iter().skip(1).collect()
            } else {
                groups.iter().collect()
            };

            if !others.is_empty() {
                body = body.child(section_label("其他应用"));
                for (i, g) in others.iter().enumerate() {
                    let win = g
                        .windows
                        .iter()
                        .find(|w| !w.minimized)
                        .unwrap_or(&g.windows[0]);
                    body = body.child(stage_card(
                        "stage-card",
                        win,
                        previews.get(&win.hwnd).cloned(),
                        &g.app_name,
                        &g.exe_path,
                        g.windows.len(),
                        false,
                        i,
                        state_for_clicks.clone(),
                    ));
                }
            }
        }

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(4.))
            .pt(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icons::sidebar().size(px(14.)).text_color(theme::text_2()))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::text())
                            .child("台前调度"),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(theme::text_3())
                    .child(format!("{}", total_windows)),
            );

        let footer = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(5.))
            .pt(px(2.))
            .text_size(px(9.5))
            .text_color(theme::text_4())
            .child("单击切换 · Ctrl+Alt+S 开关");

        div()
            .size_full()
            .rounded(px(26.))
            .overflow_hidden()
            .relative()
            .font_family(theme::FONT)
            .bg(linear_gradient(
                180.0,
                linear_color_stop(rgba(0x1D1D26F5), 0.0),
                linear_color_stop(rgba(0x0C0C12F7), 1.0),
            ))
            .border_1()
            .border_color(rgba(0xFFFFFF29))
            .px(px(10.))
            .py(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .absolute()
                    .top(px(-60.))
                    .right(px(-70.))
                    .size(px(190.))
                    .rounded_full()
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(rgba(0x5E5CE636), 0.0),
                        linear_color_stop(rgba(0x5E5CE600), 1.0),
                    )),
            )
            .child(header)
            .child(body)
            .child(footer)
    }
}

fn section_label(text: &'static str) -> impl IntoElement {
    div()
        .px(px(4.))
        .pt(px(2.))
        .text_size(px(9.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::text_4())
        .child(text)
}

#[allow(clippy::too_many_arguments)]
fn stage_card(
    id_prefix: &'static str,
    win: &OpenWindow,
    preview: Option<Arc<RenderImage>>,
    app_name: &str,
    exe_path: &str,
    count: usize,
    active: bool,
    idx: usize,
    state: Entity<AppState>,
) -> AnyElement {
    let thumb_h = if active { 98.0 } else { 84.0 };
    let (c1, c2) = theme::app_gradient(app_name);
    let title = win.title.clone();
    let hwnd = win.hwnd;
    let minimized = win.minimized;
    let app_name_owned = app_name.to_string();
    let app_initial = app_name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "?".to_string());

    let thumb: AnyElement = if let Some(preview) = preview {
        img(preview)
            .w_full()
            .h_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    } else {
        // Fallback tile while no preview is available (minimized or protected windows).
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .bg(linear_gradient(
                145.0,
                linear_color_stop(c1.opacity(0.55), 0.0),
                linear_color_stop(c2.opacity(0.35), 1.0),
            ))
            .child(
                div()
                    .size(px(30.))
                    .rounded(px(9.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(0xFFFFFF24))
                    .text_size(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::text())
                    .child(app_initial.clone()),
            )
            .when(minimized, |d| {
                d.child(
                    div()
                        .text_size(px(9.))
                        .text_color(theme::text_3())
                        .child("已最小化"),
                )
            })
            .into_any_element()
    };

    let click_state = state.clone();
    let click_exe = exe_path.to_string();
    let on_card_click = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
        win_focus(hwnd);
        click_state.update(cx, |s, cx| s.select_stage(click_exe.clone(), hwnd, cx));
    };

    let close_click = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
        cx.stop_propagation();
        win::close_window(hwnd);
    };

    let card = div()
        .id((id_prefix, idx))
        .w_full()
        .rounded(px(16.))
        .relative()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(6.))
        .cursor_pointer()
        .bg(if active {
            rgba(0xFFFFFF1A)
        } else {
            rgba(0xFFFFFF0D)
        })
        .border_1()
        .border_color(if active {
            rgba(0xFFFFFF38)
        } else {
            rgba(0xFFFFFF14)
        })
        .hover(|s| s.bg(rgba(0xFFFFFF22)).border_color(rgba(0xFFFFFF40)))
        .active(|s| s.bg(rgba(0xFFFFFF0A)))
        .on_click(on_card_click)
        .child(
            div()
                .w_full()
                .h(px(thumb_h))
                .rounded(px(11.))
                .overflow_hidden()
                .relative()
                .bg(rgba(0x00000059))
                .border_1()
                .border_color(rgba(0xFFFFFF14))
                .child(thumb)
                .child(
                    div()
                        .id((
                            if active {
                                "stage-active-close"
                            } else {
                                "stage-card-close"
                            },
                            idx,
                        ))
                        .absolute()
                        .top(px(5.))
                        .right(px(5.))
                        .size(px(18.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgba(0x000000A6))
                        .opacity(if active { 0.0 } else { 0.72 })
                        .hover(|s| s.bg(theme::red()).opacity(1.0))
                        .cursor_pointer()
                        .child(icons::close().size(px(9.)).text_color(theme::text()))
                        .on_click(close_click),
                ),
        )
        .child(
            div()
                .w_full()
                .px(px(3.))
                .pb(px(2.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(div().size(px(5.)).rounded_full().bg(if active {
                            theme::green()
                        } else {
                            theme::text_4()
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .child(SharedString::from(app_name_owned)),
                        )
                        .when(count > 1, |d| {
                            d.child(
                                div()
                                    .px(px(5.))
                                    .rounded_full()
                                    .bg(rgba(0xFFFFFF1F))
                                    .text_size(px(9.))
                                    .text_color(theme::text_2())
                                    .child(format!("{}", count)),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(10.))
                        .text_color(theme::text_3())
                        .child(SharedString::from(title)),
                ),
        );

    card.into_any_element()
}

fn win_focus(hwnd: isize) {
    win::focus_window(hwnd);
}
