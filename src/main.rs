//! DeskDock — a macOS-style desktop experience for Windows, built natively
//! with Rust and GPUI (no WebView, no Electron).
//!
//! Features:
//!  * Dynamic Island (top-center capsule with a glass dashboard)
//!  * Launchpad (full-screen glass app launcher backed by the Start Menu)
//!  * Stage Manager (left-edge sidebar with live window thumbnails)
//!  * Glass effects via DWM/Acrylic + translucent layered surfaces
//!  * fly-island companion handoff

#![cfg_attr(not(target_os = "windows"), allow(unused))]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod icons;
mod island;
mod launchpad;
mod media;
mod stage;
mod state;
mod theme;
mod win;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_channel::Sender;
use gpui::prelude::*;
use gpui::{
    App, Bounds, Entity, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, point, px, size,
};
use gpui_platform::application;

use crate::island::IslandView;
use crate::launchpad::LaunchpadView;
use crate::stage::StageManagerView;
use crate::state::{AppEntry, AppState, BgEvent, MediaCmd, StageSnapshot};

fn popup_options(
    bounds: Bounds<gpui::Pixels>,
    background: WindowBackgroundAppearance,
    show: bool,
    focus: bool,
) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("DeskDock".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        focus,
        show,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: background,
        ..Default::default()
    }
}

fn spawn_apps_thread(tx: Sender<BgEvent>) {
    std::thread::Builder::new()
        .name("deskdock-apps".into())
        .spawn(move || {
            let scanned = win::scan_start_menu();
            let apps: Vec<AppEntry> = scanned
                .iter()
                .map(|a| {
                    let name = clean_app_name(&a.name);
                    let exe_name = a
                        .target
                        .as_ref()
                        .and_then(|t| t.file_stem())
                        .map(|s| s.to_string_lossy().to_lowercase())
                        .unwrap_or_else(|| name.to_lowercase());
                    AppEntry {
                        name,
                        shortcut: a.shortcut.clone(),
                        exe_name,
                        icon: None,
                    }
                })
                .collect();
            if tx.send_blocking(BgEvent::Apps(apps)).is_err() {
                return;
            }
            // Icons are extracted one by one so the grid becomes usable immediately.
            for (index, app) in scanned.iter().enumerate() {
                if let Some(image) = win::extract_icon(&app.shortcut, app.icon_source.as_ref(), 56)
                    && tx.send_blocking(BgEvent::Icon { index, image }).is_err()
                {
                    break;
                }
            }
        })
        .ok();
}

fn clean_app_name(stem: &str) -> String {
    stem.trim()
        .trim_end_matches(" - 快捷方式")
        .trim_end_matches(" - Shortcut")
        .trim()
        .to_string()
}

fn spawn_stage_thread(stage_active: Arc<AtomicBool>, tx: Sender<BgEvent>) {
    std::thread::Builder::new()
        .name("deskdock-stage".into())
        .spawn(move || {
            loop {
                let active = stage_active.load(Ordering::Relaxed);
                let windows = win::list_windows();
                let active_exe = win::foreground_exe();
                let foreground_hwnd = win::foreground_hwnd();
                let mut previews = Vec::new();
                if active {
                    for w in windows.iter().filter(|w| !w.minimized).take(10) {
                        if let Some(image) = win::capture_window(w.hwnd, 336, 210) {
                            previews.push((w.hwnd, image));
                        }
                    }
                }
                if tx
                    .send_blocking(BgEvent::Stage(StageSnapshot {
                        windows,
                        active_exe,
                        foreground_hwnd,
                        previews,
                    }))
                    .is_err()
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(if active { 1500 } else { 900 }));
            }
        })
        .ok();
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    win::spawn_poser();
    log::info!("DeskDock starting");
    application().run(|cx: &mut App| {
        let (bg_tx, bg_rx) = async_channel::unbounded::<BgEvent>();
        let (media_tx, media_rx) = async_channel::unbounded::<MediaCmd>();
        let stage_active = Arc::new(AtomicBool::new(true));

        win::spawn_hotkey_thread(bg_tx.clone());
        spawn_apps_thread(bg_tx.clone());
        spawn_stage_thread(stage_active.clone(), bg_tx.clone());
        media::spawn_media_thread(bg_tx.clone(), media_rx);

        let state: Entity<AppState> =
            cx.new(|_| AppState::new(stage_active.clone(), media_tx.clone()));

        // Foreground consumer for worker-thread events.
        {
            let state = state.clone();
            cx.spawn(async move |cx| {
                while let Ok(event) = bg_rx.recv().await {
                    cx.update(|cx| {
                        state.update(cx, |state, cx| state.handle_event(event, cx));
                    });
                }
            })
            .detach();
        }

        // 1 Hz clock, battery and memory sampling.
        {
            let state = state.clone();
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    cx.update(|cx| {
                        state.update(cx, |state, cx| {
                            state.refresh_system();
                            cx.notify();
                        });
                    });
                }
            })
            .detach();
        }

        let (sw, sh) = win::primary_size();
        let sys_scale = win::system_scale();
        let logical_w = sw as f32 / sys_scale;
        let logical_h = sh as f32 / sys_scale;
        log::debug!("primary screen {sw}x{sh} @ scale {sys_scale}");

        // ---------------- Launchpad (hidden until toggled) ----------------
        let lp_state = state.clone();
        let lp_opening = cx.open_window(
            popup_options(
                Bounds {
                    origin: point(px(0.), px(0.)),
                    size: size(px(logical_w), px(logical_h)),
                },
                WindowBackgroundAppearance::Blurred,
                false,
                false,
            ),
            move |_window, cx| cx.new(|cx| LaunchpadView::new(lp_state, cx)),
        );
        {
            let state = state.clone();
            cx.spawn(async move |cx| {
                if let Ok(handle) = lp_opening.await {
                    cx.update(|cx| {
                        let hwnd = handle
                            .update(cx, |_, window, _| win::hwnd_of(window).0 as isize)
                            .unwrap_or(0);
                        state.update(cx, |s, cx| {
                            s.launchpad_window = Some(handle);
                            s.launchpad_hwnd = hwnd;
                            let h = win::raw_hwnd(hwnd);
                            win::fill_primary_screen(h);
                            win::hide_window(h);
                            cx.notify();
                        });
                    });
                }
            })
            .detach();
        }

        // ---------------- Stage Manager sidebar ----------------
        let stage_h = (logical_h - island::STAGE_TOP * 2.0).max(200.0);
        let st_state = state.clone();
        let st_opening = cx.open_window(
            popup_options(
                Bounds {
                    origin: point(px(island::STAGE_LEFT), px(island::STAGE_TOP)),
                    size: size(px(island::STAGE_WIDTH), px(stage_h)),
                },
                WindowBackgroundAppearance::Transparent,
                false,
                false,
            ),
            move |_window, cx| cx.new(|cx| StageManagerView::new(st_state, cx)),
        );
        {
            let state = state.clone();
            cx.spawn(async move |cx| {
                if let Ok(handle) = st_opening.await {
                    cx.update(|cx| {
                        let hwnd = handle
                            .update(cx, |_, window, _| win::hwnd_of(window).0 as isize)
                            .unwrap_or(0);
                        state.update(cx, |s, cx| {
                            s.stage_window = Some(handle);
                            s.stage_hwnd = hwnd;
                            let h = win::raw_hwnd(hwnd);
                            win::place_stage_sidebar(
                                h,
                                island::STAGE_LEFT,
                                island::STAGE_TOP,
                                island::STAGE_WIDTH,
                                stage_h,
                            );
                            win::show_window(h, false);
                            cx.notify();
                        });
                    });
                }
            })
            .detach();
        }

        // ---------------- Dynamic Island ----------------
        let is_state = state.clone();
        let island_bounds = Bounds {
            origin: point(px((logical_w - island::COMPACT_W) / 2.0), px(island::TOP)),
            size: size(px(island::COMPACT_W), px(island::COMPACT_H)),
        };
        let is_opening = cx.open_window(
            popup_options(
                island_bounds,
                WindowBackgroundAppearance::Transparent,
                true,
                false,
            ),
            move |window, cx| {
                let hwnd = win::hwnd_of(window).0 as isize;
                cx.new(|cx| IslandView::new(is_state, hwnd, cx))
            },
        );
        {
            let state = state.clone();
            cx.spawn(async move |cx| {
                if let Ok(handle) = is_opening.await {
                    cx.update(|cx| {
                        let hwnd = handle
                            .update(cx, |_, window, _| win::hwnd_of(window).0 as isize)
                            .unwrap_or(0);
                        state.update(cx, |s, cx| {
                            s.island_window = Some(handle);
                            s.island_hwnd = hwnd;
                            // IslandView positions the window itself on its first
                            // render (including docking beside fly-island).
                            cx.notify();
                        });
                    });
                }
            })
            .detach();
        }

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
}
