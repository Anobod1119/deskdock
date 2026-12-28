//! The Dynamic Island: a top-center capsule that expands into a glass dashboard.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, App, Context, Div, Entity, FontWeight, IntoElement, Render, Rgba,
    SharedString, Subscription, Svg, Window, div, ease_in_out, linear_color_stop, linear_gradient,
    px, rgba,
};

use crate::icons;
use crate::state::{AppState, MediaInfo};
use crate::theme;
use crate::win;

pub const COMPACT_W: f32 = 320.0;
pub const COMPACT_H: f32 = 40.0;
pub const EXPAND_W: f32 = 440.0;
pub const EXPAND_H: f32 = 560.0;
pub const TOP: f32 = 8.0;
/// Stage Manager strip geometry (logical pixels, primary screen).
pub const STAGE_LEFT: f32 = 10.0;
pub const STAGE_TOP: f32 = 10.0;
pub const STAGE_WIDTH: f32 = 184.0;

const ANIM_STEP_MS: u64 = 16;

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn ease_out_cubic(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    1.0 - (1.0 - p).powi(3)
}

pub struct IslandView {
    pub state: Entity<AppState>,
    pub hwnd: isize,
    progress: f32,
    target: f32,
    pinned: bool,
    hovering: bool,
    anim_running: bool,
    hover_token: u64,
    fly_hwnd: isize,
    stage_on_seen: bool,
    _sub: Subscription,
}

impl IslandView {
    pub fn new(state: Entity<AppState>, hwnd: isize, cx: &mut Context<Self>) -> Self {
        let _sub = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            hwnd,
            progress: 0.0,
            target: 0.0,
            pinned: false,
            hovering: false,
            anim_running: false,
            hover_token: 0,
            fly_hwnd: 0,
            stage_on_seen: true,
            _sub,
        }
    }

    fn set_target(&mut self, target: f32, cx: &mut Context<Self>) {
        self.target = target;
        if !self.anim_running && (self.progress - target).abs() > 0.001 {
            self.anim_running = true;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(ANIM_STEP_MS))
                        .await;
                    let done = this
                        .update(cx, |this, cx| {
                            let diff = this.target - this.progress;
                            if diff.abs() < 0.004 {
                                this.progress = this.target;
                                this.apply_geometry(cx);
                                cx.notify();
                                true
                            } else {
                                this.progress += diff * 0.26;
                                this.apply_geometry(cx);
                                cx.notify();
                                false
                            }
                        })
                        .unwrap_or(true);
                    if done {
                        break;
                    }
                }
                let _ = this.update(cx, |this, _| {
                    this.anim_running = false;
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn apply_geometry(&self, cx: &mut Context<Self>) {
        let t = ease_out_cubic(self.progress);
        let w = lerp(COMPACT_W, EXPAND_W, t);
        let h = lerp(COMPACT_H, EXPAND_H, t);
        let fly_rect = if self.fly_hwnd != 0 {
            win::window_rect(self.fly_hwnd)
        } else {
            None
        };
        // While fly-island is running, keep the compact capsule clear of its stage
        // window and (if visible) of the Stage Manager strip on the left edge.
        let beside = if self.progress < 0.5 { fly_rect } else { None };
        let stage_on = self.state.read(cx).stage_on;
        let reserve_left = if stage_on {
            Some(STAGE_LEFT + STAGE_WIDTH + 6.0)
        } else {
            None
        };
        win::place_island(win::raw_hwnd(self.hwnd), w, h, TOP, beside, reserve_left);
    }

    fn collapse(&mut self, cx: &mut Context<Self>) {
        self.pinned = false;
        self.set_target(0.0, cx);
    }

    fn on_hover_changed(&mut self, hovered: &bool, _window: &mut Window, cx: &mut Context<Self>) {
        self.hovering = *hovered;
        self.hover_token = self.hover_token.wrapping_add(1);
        let token = self.hover_token;
        if *hovered {
            if self.target < 1.0 {
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(170))
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        if this.hover_token == token && this.hovering && this.target < 1.0 {
                            this.set_target(1.0, cx);
                        }
                    });
                })
                .detach();
            }
        } else if !self.pinned && self.target > 0.0 {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(420))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.hover_token == token && !this.hovering && !this.pinned {
                        this.set_target(0.0, cx);
                    }
                });
            })
            .detach();
        }
    }

    // ------------------------------------------------------------------
    // Compact capsule
    // ------------------------------------------------------------------

    fn render_compact(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let clock = state.clock;
        let battery = state.battery;
        let media_playing = state.media.playing && state.media.has_session;
        let stage_on = state.stage_on;

        let time = format!("{:02}:{:02}", clock.hour, clock.minute);

        let left = div()
            .flex()
            .items_center()
            .gap(px(7.))
            .child(pulse_dot())
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::text())
                    .child(time),
            )
            .into_any_element();

        let center = if media_playing {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(equalizer())
                .child(
                    div()
                        .max_w(px(140.))
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(theme::text_2())
                        .child(SharedString::from(state.media.title.clone())),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(icons::sparkles().size(px(13.)).text_color(theme::teal()))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgba(0xFFFFFFD9))
                        .child("DeskDock"),
                )
                .into_any_element()
        };

        let right = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .opacity(if stage_on { 1.0 } else { 0.28 })
                    .child(icons::sidebar().size(px(13.)).text_color(theme::text_2())),
            )
            .child(battery_badge(
                battery.percent,
                battery.on_ac,
                battery.present,
                true,
            ))
            .into_any_element();

        div()
            .w_full()
            .h(px(COMPACT_H))
            .px(px(14.))
            .flex()
            .items_center()
            .justify_between()
            .child(left)
            .child(center)
            .child(right)
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // Expanded dashboard
    // ------------------------------------------------------------------

    fn render_expanded(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let clock = state.clock;
        let battery = state.battery;
        let mem = state.memory_mb;
        let media = state.media.clone();
        let window_count = state.windows.len();
        let stage_on = state.stage_on;
        let fly_installed = state.fly_installed;
        let fly_running = state.fly_running;
        let fly_note = state.fly_note.clone();
        let state_for_click = self.state.clone();

        // ---- header -------------------------------------------------
        let date = format!(
            "{}月{}日 · {}",
            clock.month,
            clock.day,
            theme::weekday_cn(clock.day_of_week)
        );
        let pin_color = if self.pinned {
            theme::yellow()
        } else {
            theme::text_3()
        };
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(28.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text_2())
                    .child(date),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icon_button(
                        "island-pin",
                        icons::pin(),
                        pin_color,
                        self.pinned,
                        {
                            let cx_entity = cx.entity();
                            move |_, _, cx| {
                                cx_entity.update(cx, |this, cx| {
                                    this.pinned = !this.pinned;
                                    cx.notify();
                                });
                            }
                        },
                    ))
                    .child(icon_button(
                        "island-collapse",
                        icons::chevron_down(),
                        theme::text_3(),
                        false,
                        {
                            let cx_entity = cx.entity();
                            move |_, _, cx| {
                                cx_entity.update(cx, |this, cx| this.collapse(cx));
                            }
                        },
                    )),
            );

        // ---- hero ---------------------------------------------------
        let time_str = format!("{:02}:{:02}", clock.hour, clock.minute);
        let hero =
            div()
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .text_size(px(46.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::text())
                        .child(time_str),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .pb(px(6.))
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .child(theme::greeting(clock.hour)),
                        )
                        .child(div().text_size(px(11.)).text_color(theme::text_3()).child(
                            format!(
                                "{} · {}",
                                theme::weekday_cn(clock.day_of_week),
                                if battery.present {
                                    format!("电量 {}%", battery.percent)
                                } else {
                                    "接通电源".to_string()
                                }
                            ),
                        )),
                );

        // ---- quick actions -----------------------------------------
        let launchpad_tile = quick_tile(
            "tile-launchpad",
            icons::grid(),
            "启动台",
            "Ctrl + Alt + Space",
            theme::blue(),
            theme::indigo(),
            {
                let state = state_for_click.clone();
                move |_, _, cx| {
                    state.update(cx, |state, cx| state.toggle_launchpad(cx));
                }
            },
        );
        let stage_tile = quick_tile(
            "tile-stage",
            icons::sidebar(),
            "台前调度",
            if stage_on {
                "已开启 · Ctrl+Alt+S"
            } else {
                "已关闭 · Ctrl+Alt+S"
            },
            theme::purple(),
            theme::pink(),
            {
                let state = state_for_click.clone();
                move |_, _, cx| {
                    state.update(cx, |state, cx| state.toggle_stage_manager(cx));
                }
            },
        );
        let quick_row = div()
            .flex()
            .gap(px(10.))
            .child(launchpad_tile)
            .child(stage_tile);

        // ---- media card ---------------------------------------------
        let media_card = media_card(&media, &state_for_click);

        // ---- stats row ---------------------------------------------
        let battery_tone = if battery.on_ac || !battery.present {
            theme::green()
        } else if battery.percent <= 20 {
            theme::red()
        } else {
            theme::text()
        };
        let battery_text = if battery.present {
            format!("{}%", battery.percent)
        } else {
            "—".to_string()
        };
        let battery_sub = if !battery.present {
            "接通电源".to_string()
        } else if battery.on_ac {
            "正在充电".to_string()
        } else {
            "剩余电量".to_string()
        };
        let stats = div()
            .flex()
            .gap(px(8.))
            .h(px(62.))
            .child(stat_tile(
                battery_text,
                battery_sub,
                battery_tone,
                icons::sparkles(),
            ))
            .child(stat_tile(
                format!("{}", window_count),
                "打开窗口".to_string(),
                theme::text(),
                icons::window(),
            ))
            .child(stat_tile(
                format!("{:.1}", mem),
                "MB 内存".to_string(),
                if mem < 40.0 {
                    theme::green()
                } else {
                    theme::yellow()
                },
                icons::sparkles(),
            ));

        // ---- fly-island companion ----------------------------------
        let fly = fly_card(
            fly_installed,
            fly_running,
            fly_note,
            state_for_click.clone(),
        );

        // ---- footer -------------------------------------------------
        let footer = div()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.5))
            .text_color(theme::text_4())
            .child("悬停展开 · 点击图钉固定 · Ctrl+Alt+I 隐藏小岛");

        div()
            .w_full()
            .h_full()
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .px(px(18.))
            .pt(px(12.))
            .pb(px(10.))
            .gap(px(11.))
            .font_family(theme::FONT)
            // soft colour washes behind the glass cards
            .child(
                div()
                    .absolute()
                    .top(px(-70.))
                    .right(px(-60.))
                    .w(px(300.))
                    .h(px(240.))
                    .rounded_full()
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(rgba(0x5E5CE624), 0.0),
                        linear_color_stop(rgba(0x5E5CE600), 1.0),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(40.))
                    .left(px(-80.))
                    .w(px(260.))
                    .h(px(220.))
                    .rounded_full()
                    .bg(linear_gradient(
                        45.0,
                        linear_color_stop(rgba(0xBF5AF21C), 0.0),
                        linear_color_stop(rgba(0xBF5AF200), 1.0),
                    )),
            )
            .child(header)
            .child(hero)
            .child(quick_row)
            .child(media_card)
            .child(stats)
            .child(fly)
            .child(footer)
            .into_any_element()
    }
}

impl Render for IslandView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Keep the docked/avoidance geometry in sync with fly-island and the sidebar.
        let (fly_hwnd, stage_on) = {
            let state = self.state.read(cx);
            (state.fly_hwnd.unwrap_or(0), state.stage_on)
        };
        if fly_hwnd != self.fly_hwnd || stage_on != self.stage_on_seen {
            self.fly_hwnd = fly_hwnd;
            self.stage_on_seen = stage_on;
            self.apply_geometry(cx);
        }

        let t = ease_out_cubic(self.progress);
        let w = lerp(COMPACT_W, EXPAND_W, t);
        let h = lerp(COMPACT_H, EXPAND_H, t);
        let radius = lerp(COMPACT_H / 2.0, 30.0, t);
        let expanded = self.progress > 0.5;

        let content = if expanded {
            self.render_expanded(cx)
        } else {
            self.render_compact(cx)
        };

        div()
            .size_full()
            .flex()
            .justify_center()
            .items_start()
            .child(
                div()
                    .id("island-capsule")
                    .w(px(w))
                    .h(px(h))
                    .rounded(px(radius))
                    .overflow_hidden()
                    .relative()
                    .font_family(theme::FONT)
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::island_bg_top(), 0.0),
                        linear_color_stop(theme::island_bg_bottom(), 1.0),
                    ))
                    .border_1()
                    .border_color(rgba(0xFFFFFF24))
                    .on_hover(cx.listener(Self::on_hover_changed))
                    .child(content),
            )
    }
}

// ---------------------------------------------------------------------------
// Reusable pieces
// ---------------------------------------------------------------------------

use gpui::AnyElement;

fn pulse_dot() -> impl IntoElement {
    div()
        .size(px(6.))
        .rounded_full()
        .bg(theme::green())
        .with_animation(
            "island-live-pulse",
            Animation::new(Duration::from_millis(2000))
                .repeat()
                .with_easing(ease_in_out),
            |el, delta| {
                let wave = 1.0 - (delta - 0.5).abs() * 2.0;
                el.opacity(0.45 + 0.55 * wave)
            },
        )
}

fn equalizer() -> impl IntoElement {
    div()
        .flex()
        .items_end()
        .gap(px(2.))
        .h(px(14.))
        .child(eq_bar(0, 520, 0.0))
        .child(eq_bar(1, 430, 0.35))
        .child(eq_bar(2, 610, 0.7))
}

fn eq_bar(i: usize, dur_ms: u64, phase: f32) -> impl IntoElement {
    div()
        .w(px(2.5))
        .h(px(6.))
        .rounded_full()
        .bg(theme::teal())
        .with_animation(
            ("island-eq", i),
            Animation::new(Duration::from_millis(dur_ms))
                .repeat()
                .with_easing(ease_in_out),
            move |el, delta| {
                let t = ((delta + phase) % 1.0) * std::f32::consts::PI;
                el.h(px(3.0 + 10.0 * t.sin().abs()))
            },
        )
}

fn battery_badge(percent: u8, on_ac: bool, present: bool, compact: bool) -> AnyElement {
    if !present {
        return div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(div().size(px(6.)).rounded_full().bg(theme::green()))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme::text_2())
                    .child(if compact { "AC" } else { "电源" }),
            )
            .into_any_element();
    }
    let pct = percent.min(100);
    let fill_w = ((22.0 - 4.0) * pct as f32 / 100.0).max(1.5);
    let tone = if on_ac {
        theme::green()
    } else if pct <= 20 {
        theme::red()
    } else {
        theme::text()
    };
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .w(px(22.))
                        .h(px(11.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(rgba(0xFFFFFF73))
                        .p(px(1.5))
                        .flex()
                        .items_center()
                        .child(div().w(px(fill_w)).h(px(6.)).rounded(px(1.5)).bg(if on_ac {
                            theme::green()
                        } else {
                            rgba(0xFFFFFFE6)
                        })),
                )
                .child(
                    div()
                        .w(px(2.))
                        .h(px(5.))
                        .ml(px(1.))
                        .rounded(px(1.))
                        .bg(rgba(0xFFFFFF66)),
                ),
        )
        .child(
            div()
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(tone.opacity(0.92))
                .child(format!("{}%", pct)),
        )
        .into_any_element()
}

fn icon_button(
    id: &'static str,
    icon: Svg,
    color: Rgba,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .size(px(26.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(active, |d| d.bg(rgba(0xFFFFFF1F)))
        .hover(|s| s.bg(rgba(0xFFFFFF24)))
        .active(|s| s.bg(rgba(0xFFFFFF12)))
        .child(icon.size(px(14.)).text_color(color))
        .on_click(on_click)
}

fn quick_tile(
    id: &'static str,
    icon: Svg,
    title: &'static str,
    subtitle: &'static str,
    c1: Rgba,
    c2: Rgba,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .h(px(88.))
        .rounded(px(22.))
        .relative()
        .overflow_hidden()
        .cursor_pointer()
        .bg(linear_gradient(
            150.0,
            linear_color_stop(rgba(0xFFFFFF1C), 0.0),
            linear_color_stop(rgba(0xFFFFFF0A), 1.0),
        ))
        .border_1()
        .border_color(rgba(0xFFFFFF1F))
        .hover(|s| s.bg(rgba(0xFFFFFF26)).border_color(rgba(0xFFFFFF40)))
        .active(|s| s.bg(rgba(0xFFFFFF10)))
        .on_click(on_click)
        .child(
            div()
                .absolute()
                .top(px(-30.))
                .right(px(-30.))
                .size(px(100.))
                .rounded_full()
                .bg(linear_gradient(
                    135.0,
                    linear_color_stop(c1.opacity(0.8), 0.0),
                    linear_color_stop(c2.opacity(0.0), 1.0),
                )),
        )
        .child(
            div()
                .relative()
                .size_full()
                .p(px(12.))
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .size(px(32.))
                        .rounded(px(10.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(linear_gradient(
                            150.0,
                            linear_color_stop(c1, 0.0),
                            linear_color_stop(c2, 1.0),
                        ))
                        .child(icon.size(px(17.)).text_color(theme::text())),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme::text_3())
                                .child(subtitle),
                        ),
                ),
        )
}

fn media_card(media: &MediaInfo, state: &Entity<AppState>) -> Div {
    let has = media.has_session && !media.title.is_empty();
    let title = if has {
        media.title.clone()
    } else {
        "未在播放媒体".to_string()
    };
    let artist = if has {
        if media.artist.is_empty() {
            media.app.clone()
        } else if media.app.is_empty() {
            media.artist.clone()
        } else {
            format!("{} · {}", media.artist, media.app)
        }
    } else {
        "在任意播放器中播放音乐，这里会实时显示".to_string()
    };
    let playing = has && media.playing;

    let control = |id: &'static str, icon: Svg, cmd: crate::state::MediaCmd| {
        let state = state.clone();
        div()
            .id(id)
            .size(px(28.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(rgba(0xFFFFFF1F)))
            .active(|s| s.bg(rgba(0xFFFFFF0F)))
            .child(icon.size(px(14.)).text_color(rgba(0xFFFFFFD9)))
            .on_click(move |_, _, cx| {
                state.update(cx, |state, _| match cmd {
                    crate::state::MediaCmd::PlayPause => state.media_toggle(),
                    crate::state::MediaCmd::Next => state.media_next(),
                    crate::state::MediaCmd::Prev => state.media_prev(),
                });
            })
    };

    let play_button = {
        let state = state.clone();
        div()
            .id("media-play")
            .size(px(36.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(rgba(0xFFFFFF24))
            .hover(|s| s.bg(rgba(0xFFFFFF3B)))
            .active(|s| s.bg(rgba(0xFFFFFF14)))
            .child(
                (if playing {
                    icons::pause()
                } else {
                    icons::play()
                })
                .size(px(16.))
                .text_color(theme::text()),
            )
            .on_click(move |_, _, cx| {
                state.update(cx, |state, _| state.media_toggle());
            })
    };

    div()
        .h(px(82.))
        .rounded(px(20.))
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .bg(rgba(0xFFFFFF12))
        .border_1()
        .border_color(rgba(0xFFFFFF1A))
        .child(
            div()
                .size(px(58.))
                .rounded(px(14.))
                .relative()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .bg(linear_gradient(
                    140.0,
                    linear_color_stop(rgba(0xFF375FFF), 0.0),
                    linear_color_stop(rgba(0x5E5CE6FF), 1.0),
                ))
                .child(
                    div()
                        .absolute()
                        .top(px(-18.))
                        .left(px(-18.))
                        .size(px(64.))
                        .rounded_full()
                        .bg(rgba(0xFF9F0A66)),
                )
                .child(icons::music().size(px(24.)).text_color(theme::text())),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if has { theme::text() } else { theme::text_2() })
                        .child(title),
                )
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(10.5))
                        .text_color(theme::text_3())
                        .child(artist),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(control(
                    "media-prev",
                    icons::prev(),
                    crate::state::MediaCmd::Prev,
                ))
                .child(play_button)
                .child(control(
                    "media-next",
                    icons::next(),
                    crate::state::MediaCmd::Next,
                )),
        )
}

fn stat_tile(value: String, label: String, value_color: Rgba, icon: Svg) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .rounded(px(18.))
        .px(px(11.))
        .py(px(9.))
        .flex()
        .flex_col()
        .justify_between()
        .bg(rgba(0xFFFFFF10))
        .border_1()
        .border_color(rgba(0xFFFFFF14))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(value_color)
                        .child(value),
                )
                .child(
                    div()
                        .opacity(0.55)
                        .child(icon.size(px(13.)).text_color(theme::text_2())),
                ),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(theme::text_3())
                .child(label),
        )
}

fn fly_card(installed: bool, running: bool, note: Option<String>, state: Entity<AppState>) -> Div {
    let (status, button_label, tone) = if running {
        (
            "fly-island 运行中 · 顶部空间自动避让",
            "聚焦",
            theme::green(),
        )
    } else if installed {
        (
            note.as_deref()
                .unwrap_or("已安装 · 启动后 DeskDock 会自动让出顶部"),
            "启动",
            theme::text_3(),
        )
    } else {
        (
            note.as_deref()
                .unwrap_or("未安装 · 开源 Tauri 灵动岛，可去下载"),
            "下载",
            theme::text_3(),
        )
    };

    let on_click = {
        let state = state.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            state.update(cx, |state, cx| {
                if state.fly_running {
                    if let Some(hwnd) = state.fly_hwnd {
                        win::focus_window(hwnd);
                    }
                } else {
                    state.open_or_launch_fly_island(cx);
                }
            });
        }
    };

    div()
        .h(px(56.))
        .rounded(px(18.))
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(11.))
        .bg(rgba(0xFFFFFF10))
        .border_1()
        .border_color(rgba(0xFFFFFF14))
        .child(
            div()
                .size(px(32.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .bg(linear_gradient(
                    150.0,
                    linear_color_stop(rgba(0xBF5AF2FF), 0.0),
                    linear_color_stop(rgba(0x5E5CE6FF), 1.0),
                ))
                .child(icons::sparkles().size(px(17.)).text_color(theme::text())),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(div().size(px(5.)).rounded_full().bg(tone))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .child("fly-island 联动"),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(10.))
                        .text_color(theme::text_3())
                        .child(SharedString::from(status.to_string())),
                ),
        )
        .child(
            div()
                .id("fly-action")
                .h(px(28.))
                .px(px(14.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .bg(rgba(0xFFFFFF1F))
                .hover(|s| s.bg(rgba(0xFFFFFF33)))
                .active(|s| s.bg(rgba(0xFFFFFF12)))
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text())
                .child(button_label)
                .on_click(on_click),
        )
}
