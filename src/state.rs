//! Shared application state and background event plumbing.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_channel::Sender;
use gpui::{Context, RenderImage, WindowHandle};

use crate::island::IslandView;
use crate::launchpad::LaunchpadView;
use crate::stage::StageManagerView;
use crate::win::{self, OpenWindow};

#[derive(Clone)]
pub struct AppEntry {
    pub name: String,
    pub shortcut: PathBuf,
    pub exe_name: String,
    pub icon: Option<Arc<RenderImage>>,
}

#[derive(Clone, Default)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub has_session: bool,
    pub app: String,
}

#[derive(Clone, Copy)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
}

pub struct StageSnapshot {
    pub windows: Vec<OpenWindow>,
    pub active_exe: Option<String>,
    pub foreground_hwnd: isize,
    pub previews: Vec<(isize, Arc<RenderImage>)>,
}

/// Events produced on worker threads and consumed on the GPUI foreground thread.
pub enum BgEvent {
    Apps(Vec<AppEntry>),
    Icon {
        index: usize,
        image: Arc<RenderImage>,
    },
    Stage(StageSnapshot),
    Media(MediaInfo),
    Hotkey(i32),
}

pub struct AppState {
    // system
    pub clock: win::TimeInfo,
    pub battery: win::BatteryInfo,
    pub memory_mb: f32,
    // island
    pub island_visible: bool,
    pub island_hwnd: isize,
    pub island_window: Option<WindowHandle<IslandView>>,
    // launchpad
    pub launchpad_open: bool,
    pub launchpad_hwnd: isize,
    pub launchpad_window: Option<WindowHandle<LaunchpadView>>,
    pub apps: Vec<AppEntry>,
    pub apps_loaded: bool,
    pub selection: usize,
    // stage manager
    pub stage_active: Arc<AtomicBool>,
    pub stage_on: bool,
    pub stage_hwnd: isize,
    pub stage_window: Option<WindowHandle<StageManagerView>>,
    pub windows: Vec<OpenWindow>,
    pub active_exe: Option<String>,
    /// Stage picked manually from the sidebar (some windows, e.g. fly-island,
    /// cannot become the OS foreground window, so we keep the choice ourselves).
    pub active_override: Option<String>,
    pub last_foreground_hwnd: isize,
    pub previews: HashMap<isize, Arc<RenderImage>>,
    // media
    pub media: MediaInfo,
    pub media_tx: Sender<MediaCmd>,
    // fly-island companion
    pub fly_installed: bool,
    pub fly_running: bool,
    pub fly_hwnd: Option<isize>,
    pub fly_note: Option<String>,
}

impl AppState {
    pub fn new(stage_active: Arc<AtomicBool>, media_tx: Sender<MediaCmd>) -> Self {
        let mut s = Self {
            clock: win::local_time(),
            battery: win::battery_info(),
            memory_mb: 0.0,
            island_visible: true,
            island_hwnd: 0,
            island_window: None,
            launchpad_open: false,
            launchpad_hwnd: 0,
            launchpad_window: None,
            apps: Vec::new(),
            apps_loaded: false,
            selection: 0,
            stage_active,
            stage_on: true,
            stage_hwnd: 0,
            stage_window: None,
            windows: Vec::new(),
            active_exe: None,
            active_override: None,
            last_foreground_hwnd: 0,
            previews: HashMap::new(),
            media: MediaInfo::default(),
            media_tx,
            fly_installed: false,
            fly_running: false,
            fly_hwnd: None,
            fly_note: None,
        };
        s.refresh_system();
        s.refresh_fly_island();
        s
    }

    pub fn refresh_system(&mut self) {
        self.clock = win::local_time();
        self.battery = win::battery_info();
        // Task Manager's "Memory" column (private working set); fall back to the
        // total working set if performance counters are unavailable.
        self.memory_mb = win::own_private_ws_mb().unwrap_or_else(win::own_memory_mb);
    }

    pub fn refresh_fly_island(&mut self) {
        self.fly_hwnd = win::find_fly_island_window();
        self.fly_running = self.fly_hwnd.is_some();
        if !self.fly_installed {
            self.fly_installed = win::find_fly_island_exe().is_some();
        }
        log::debug!(
            "fly-island window {:?} installed={}",
            self.fly_hwnd,
            self.fly_installed
        );
    }

    /// Marks a Stage Manager group as the chosen stage (called on card click).
    pub fn select_stage(&mut self, exe_path: String, hwnd: isize, cx: &mut Context<Self>) {
        self.active_override = Some(exe_path);
        for w in self.windows.iter_mut() {
            w.active = w.hwnd == hwnd;
        }
        cx.notify();
    }

    pub fn handle_event(&mut self, event: BgEvent, cx: &mut Context<Self>) {
        match event {
            BgEvent::Apps(apps) => {
                self.apps = apps;
                self.apps_loaded = true;
                if self.selection >= self.apps.len() {
                    self.selection = 0;
                }
                cx.notify();
            }
            BgEvent::Icon { index, image } => {
                if let Some(app) = self.apps.get_mut(index) {
                    app.icon = Some(image);
                }
                cx.notify();
            }
            BgEvent::Stage(snapshot) => {
                self.windows = snapshot.windows;
                self.active_exe = snapshot.active_exe.clone();
                for (hwnd, image) in snapshot.previews {
                    self.previews.insert(hwnd, image);
                }
                let open: Vec<isize> = self.windows.iter().map(|w| w.hwnd).collect();
                self.previews.retain(|hwnd, _| open.contains(hwnd));
                // A manual stage choice survives while the real foreground window
                // stays put; once the user switches to another window it expires.
                if snapshot.foreground_hwnd != self.last_foreground_hwnd {
                    self.last_foreground_hwnd = snapshot.foreground_hwnd;
                    let fg_exe = self
                        .windows
                        .iter()
                        .find(|w| w.active)
                        .map(|w| w.exe_path.clone());
                    let same_stage = match (&self.active_override, &fg_exe) {
                        (Some(picked), Some(active)) => picked == active,
                        _ => false,
                    };
                    if !same_stage {
                        self.active_override = None;
                    }
                }
                // Detect fly-island appearing / disappearing.
                let fly_hwnd = win::find_fly_island_window();
                if fly_hwnd != self.fly_hwnd {
                    self.fly_hwnd = fly_hwnd;
                    self.fly_running = fly_hwnd.is_some();
                }
                cx.notify();
            }
            BgEvent::Media(info) => {
                if info.has_session || self.media.has_session {
                    self.media = info;
                    cx.notify();
                }
            }
            BgEvent::Hotkey(id) => self.handle_hotkey(id, cx),
        }
    }

    fn handle_hotkey(&mut self, id: i32, cx: &mut Context<Self>) {
        match id {
            win::HOTKEY_LAUNCHPAD => self.toggle_launchpad(cx),
            win::HOTKEY_STAGE_MANAGER => self.toggle_stage_manager(cx),
            win::HOTKEY_TOGGLE_ISLAND => self.toggle_island(cx),
            _ => {}
        }
    }

    pub fn toggle_island(&mut self, cx: &mut Context<Self>) {
        if self.island_hwnd == 0 {
            return;
        }
        self.island_visible = !self.island_visible;
        let hwnd = win::HWND(self.island_hwnd as *mut std::ffi::c_void);
        if self.island_visible {
            win::show_window(hwnd, false);
        } else {
            win::hide_window(hwnd);
        }
        cx.notify();
    }

    pub fn toggle_launchpad(&mut self, cx: &mut Context<Self>) {
        if self.launchpad_open {
            self.close_launchpad(cx);
        } else {
            self.open_launchpad(cx);
        }
    }

    pub fn open_launchpad(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.launchpad_window else {
            return;
        };
        if self.launchpad_hwnd == 0 {
            return;
        }
        let hwnd = win::HWND(self.launchpad_hwnd as *mut std::ffi::c_void);
        win::disable_ime(hwnd);
        win::fill_primary_screen(hwnd);
        win::show_window(hwnd, true);
        self.launchpad_open = true;
        self.selection = 0;
        log::debug!("open launchpad hwnd={:#x}", self.launchpad_hwnd);
        let _ = handle.update(cx, |view, window, cx| view.on_open(window, cx));
        cx.notify();
        // The window is shown asynchronously by the poser thread; ask for
        // keyboard focus once more after it has become visible.
        cx.spawn(async move |_this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(90))
                .await;
            cx.update(|cx| {
                let _ = handle.update(cx, |view, window, cx| view.refocus(window, cx));
            });
        })
        .detach();
    }

    pub fn close_launchpad(&mut self, cx: &mut Context<Self>) {
        if !self.launchpad_open {
            return;
        }
        log::debug!("close launchpad");
        self.launchpad_open = false;
        if self.launchpad_hwnd != 0 {
            win::hide_window(win::HWND(self.launchpad_hwnd as *mut std::ffi::c_void));
        }
        if let Some(handle) = self.launchpad_window {
            let _ = handle.update(cx, |view, window, cx| view.on_close(window, cx));
        }
        cx.notify();
    }

    pub fn toggle_stage_manager(&mut self, cx: &mut Context<Self>) {
        if self.stage_hwnd == 0 {
            return;
        }
        self.stage_on = !self.stage_on;
        self.stage_active.store(self.stage_on, Ordering::Relaxed);
        let hwnd = win::HWND(self.stage_hwnd as *mut std::ffi::c_void);
        if self.stage_on {
            win::show_window(hwnd, false);
            if let Some(handle) = self.stage_window {
                let _ = handle.update(cx, |view, window, cx| view.on_open(window, cx));
            }
        } else {
            win::hide_window(hwnd);
        }
        cx.notify();
    }

    pub fn launch_app(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(app) = self.apps.get(index) {
            win::shell_open(&app.shortcut);
        }
        self.close_launchpad(cx);
    }

    pub fn filtered_apps(&self, query: &str) -> Vec<usize> {
        filter_apps(&self.apps, query)
    }

    pub fn media_toggle(&mut self) {
        let _ = self.media_tx.send_blocking(MediaCmd::PlayPause);
    }

    pub fn media_next(&mut self) {
        let _ = self.media_tx.send_blocking(MediaCmd::Next);
    }

    pub fn media_prev(&mut self) {
        let _ = self.media_tx.send_blocking(MediaCmd::Prev);
    }

    /// Launch fly-island if installed, otherwise open its release page.
    pub fn open_or_launch_fly_island(&mut self, cx: &mut Context<Self>) {
        if let Some(exe) = win::find_fly_island_exe() {
            self.fly_installed = true;
            if win::launch_exe(&exe) {
                self.fly_note = Some("正在启动 fly-island…".into());
            }
        } else {
            win::shell_open(std::path::Path::new(
                "https://github.com/flyl1u/fly-island/releases/latest",
            ));
            self.fly_note = Some("已打开 fly-island 下载页，安装后回来点「连接」".into());
        }
        cx.notify();
    }
}

/// Indices of apps whose display name or executable name contains `query`
/// (case-insensitive). An empty query returns every app in order.
pub fn filter_apps(apps: &[AppEntry], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    apps.iter()
        .enumerate()
        .filter(|(_, app)| {
            q.is_empty() || app.name.to_lowercase().contains(&q) || app.exe_name.contains(&q)
        })
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, exe: &str) -> AppEntry {
        AppEntry {
            name: name.to_string(),
            shortcut: PathBuf::from(format!("{name}.lnk")),
            exe_name: exe.to_string(),
            icon: None,
        }
    }

    #[test]
    fn empty_query_keeps_every_app_in_order() {
        let apps = vec![app("Alpha", "alpha"), app("Beta", "beta")];
        assert_eq!(filter_apps(&apps, ""), vec![0, 1]);
        assert_eq!(filter_apps(&apps, "   "), vec![0, 1]);
    }

    #[test]
    fn matches_display_or_executable_case_insensitively() {
        let apps = vec![
            app("Visual Studio Code", "code"),
            app("Google Chrome", "chrome"),
            app("微信", "wechat"),
        ];
        assert_eq!(filter_apps(&apps, "CODE"), vec![0]);
        assert_eq!(filter_apps(&apps, "chrome"), vec![1]);
        // Matches the executable name even though the display name is Chinese.
        assert_eq!(filter_apps(&apps, "wechat"), vec![2]);
        assert!(filter_apps(&apps, "nothing-like-this").is_empty());
    }

    #[test]
    fn friendly_app_names_cover_common_windows_apps() {
        assert_eq!(win::friendly_app_name("chrome"), "Google Chrome");
        assert_eq!(win::friendly_app_name("explorer"), "文件资源管理器");
        assert_eq!(win::friendly_app_name("notepad"), "记事本");
        // Unknown executables fall back to a capitalised name.
        assert_eq!(win::friendly_app_name("someapp"), "Someapp");
    }
}
