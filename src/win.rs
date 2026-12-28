//! Thin, carefully scoped Win32 helpers. Everything `unsafe` in DeskDock lives here.
#![allow(dead_code)]

use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use gpui::{RenderImage, Window};
use image::{Frame, ImageBuffer, Rgba, RgbaImage};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
pub use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, RECT, SYSTEMTIME};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, GetDC, HDC, HGDIOBJ, ReleaseDC, SelectObject,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
    STGM_READ,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::Input::Ime::{HIMC, ImmAssociateContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey,
    VK_MENU, VK_S, VK_SPACE, keybd_event,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW, ShellExecuteW,
    ShellLink as CLSID_ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, DI_NORMAL, DestroyIcon, DrawIconEx, EnumWindows, GWL_EXSTYLE, GetClassNameW,
    GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, HICON, HWND_TOPMOST, IsIconic,
    IsWindow, IsWindowVisible, MSG, PostMessageW, PrivateExtractIconsW, SM_CXSCREEN, SM_CYSCREEN,
    SW_HIDE, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetForegroundWindow, SetWindowPos, ShowWindow, SwitchToThisWindow, WM_CLOSE, WM_HOTKEY,
    WS_EX_TOOLWINDOW,
};
use windows::core::{Interface, PCWSTR, PWSTR};

// ---------------------------------------------------------------------------
// Hotkeys
// ---------------------------------------------------------------------------

pub const HOTKEY_LAUNCHPAD: i32 = 1;
pub const HOTKEY_STAGE_MANAGER: i32 = 2;
pub const HOTKEY_TOGGLE_ISLAND: i32 = 3;

/// Registers the three global hotkeys on the current thread and forwards
/// `WM_HOTKEY` ids through `tx`. The thread parks in `GetMessageW` afterwards.
pub fn spawn_hotkey_thread(tx: async_channel::Sender<crate::state::BgEvent>) {
    std::thread::Builder::new()
        .name("deskdock-hotkeys".into())
        .spawn(move || unsafe {
            let combos = [
                (HOTKEY_LAUNCHPAD, VK_SPACE.0 as u32),
                (HOTKEY_STAGE_MANAGER, VK_S.0 as u32),
                (HOTKEY_TOGGLE_ISLAND, 'I' as u32),
            ];
            for (id, vk) in combos {
                let _ = RegisterHotKey(None, id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, vk);
            }
            let mut msg = MSG::default();
            loop {
                let r = GetMessageW(&mut msg, None, 0, 0);
                if r.0 <= 0 {
                    break;
                }
                if msg.message == WM_HOTKEY {
                    let _ = tx.send_blocking(crate::state::BgEvent::Hotkey(msg.wParam.0 as i32));
                }
            }
        })
        .ok();
}

// ---------------------------------------------------------------------------
// GPUI window -> HWND and positioning
// ---------------------------------------------------------------------------

pub fn hwnd_of(window: &Window) -> HWND {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => HWND(h.hwnd.get() as *mut c_void),
        _ => HWND(std::ptr::null_mut()),
    }
}

pub fn is_valid(hwnd: HWND) -> bool {
    !hwnd.0.is_null() && unsafe { IsWindow(Some(hwnd)).as_bool() }
}

pub fn dpi_scale(hwnd: HWND) -> f32 {
    let dpi = if is_valid(hwnd) {
        unsafe { GetDpiForWindow(hwnd) }
    } else {
        0
    };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

pub fn raw_hwnd(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

pub fn system_scale() -> f32 {
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

pub fn primary_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

/// Visible frame rectangle of a top-level window (physical pixels).
pub fn window_rect(raw: isize) -> Option<(i32, i32, i32, i32)> {
    let hwnd = raw_hwnd(raw);
    if !is_valid(hwnd) {
        return None;
    }
    let mut rc = RECT::default();
    unsafe {
        GetWindowRect(hwnd, &mut rc).ok()?;
    }
    Some((rc.left, rc.top, rc.right, rc.bottom))
}

// ---------------------------------------------------------------------------
// Window poser
//
// Win32 calls such as SetWindowPos/ShowWindow send messages synchronously to
// the target window. If we made them from inside a GPUI update, GPUI's window
// procedure would re-enter the App while it is mutably borrowed (RefCell
// panic / logged error). All window placement and visibility changes are
// therefore funnelled through a dedicated worker thread which calls Win32 on
// our behalf; GPUI's main thread processes the resulting messages between
// updates. Commands are executed in FIFO order.
// ---------------------------------------------------------------------------

pub enum PoserCmd {
    PlaceIsland {
        hwnd: isize,
        width: f32,
        height: f32,
        top: f32,
        beside: Option<(i32, i32, i32, i32)>,
        reserve_left: Option<f32>,
    },
    PlaceStage {
        hwnd: isize,
        left: f32,
        top: f32,
        width: f32,
        height: f32,
    },
    FillPrimary {
        hwnd: isize,
    },
    Show {
        hwnd: isize,
        activate: bool,
    },
    Hide {
        hwnd: isize,
    },
    FocusRaw {
        raw: isize,
    },
    DisableIme {
        hwnd: isize,
    },
}

static POSER: OnceLock<async_channel::Sender<PoserCmd>> = OnceLock::new();

/// Starts the window-poser worker thread. Call once, early in `main`.
pub fn spawn_poser() {
    let (tx, rx) = async_channel::unbounded::<PoserCmd>();
    let spawned = std::thread::Builder::new()
        .name("deskdock-poser".into())
        .spawn(move || {
            while let Ok(cmd) = rx.recv_blocking() {
                unsafe { exec_poser(cmd) };
            }
        })
        .is_ok();
    if spawned {
        let _ = POSER.set(tx);
    }
}

fn post(cmd: PoserCmd) {
    if let Some(tx) = POSER.get() {
        // The channel is unbounded, so this never blocks.
        let _ = tx.send_blocking(cmd);
    }
}

unsafe fn exec_poser(cmd: PoserCmd) {
    match cmd {
        PoserCmd::PlaceIsland {
            hwnd,
            width,
            height,
            top,
            beside,
            reserve_left,
        } => unsafe { do_place_island(hwnd, width, height, top, beside, reserve_left) },
        PoserCmd::PlaceStage {
            hwnd,
            left,
            top,
            width,
            height,
        } => unsafe { do_place_stage(hwnd, left, top, width, height) },
        PoserCmd::FillPrimary { hwnd } => unsafe { do_fill_primary(hwnd) },
        PoserCmd::Show { hwnd, activate } => unsafe { do_show(hwnd, activate) },
        PoserCmd::Hide { hwnd } => unsafe { do_hide(hwnd) },
        PoserCmd::FocusRaw { raw } => unsafe { do_focus_window(raw) },
        PoserCmd::DisableIme { hwnd } => unsafe {
            let _ = ImmAssociateContext(raw_hwnd(hwnd), HIMC(std::ptr::null_mut()));
        },
    }
}

/// Detaches the IME from a window so the launcher receives raw key events.
pub fn disable_ime(hwnd: HWND) {
    post(PoserCmd::DisableIme {
        hwnd: hwnd.0 as isize,
    });
}

unsafe fn do_place_island(
    hwnd_raw: isize,
    width: f32,
    height: f32,
    top: f32,
    beside: Option<(i32, i32, i32, i32)>,
    reserve_left: Option<f32>,
) {
    let hwnd = raw_hwnd(hwnd_raw);
    if !is_valid(hwnd) {
        return;
    }
    let scale = dpi_scale(hwnd);
    let (sw, _sh) = primary_size();
    let w = (width * scale).round() as i32;
    let h = (height * scale).round() as i32;
    let y = (top * scale).round() as i32;
    let default_x = (sw - w) / 2;
    let mut x = default_x;
    let margin = (8.0 * scale).round() as i32;
    let reserved = reserve_left
        .map(|logical| (logical * scale).round() as i32)
        .unwrap_or(0);
    let occupied_left = reserved + margin; // Stage Manager strip, if visible
    if let Some((left, _top_px, right, _bottom)) = beside {
        let overlaps_default = left < default_x + w && right > default_x;
        // While fly-island is running we move out of its way even if its stage
        // window is parked away from the default spot only when we would
        // actually overlap it (or when the sidebar reserves the left edge).
        if overlaps_default {
            let gap = (10.0 * scale).round() as i32;
            let right_candidate = right + gap;
            let left_candidate = left - w - gap;
            if reserved > 0 {
                // The Stage Manager strip owns the left edge, so prefer the right
                // side of fly-island's stage window, then a free gap on the left.
                if right_candidate + w <= sw - margin {
                    x = right_candidate;
                } else if left_candidate >= occupied_left {
                    x = left_candidate;
                }
            } else if left_candidate >= margin {
                x = left_candidate;
            } else if right_candidate + w <= sw - margin {
                x = right_candidate;
            }
        }
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

unsafe fn do_place_stage(hwnd_raw: isize, left: f32, top: f32, width: f32, height: f32) {
    let hwnd = raw_hwnd(hwnd_raw);
    if !is_valid(hwnd) {
        return;
    }
    let scale = dpi_scale(hwnd);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            (left * scale).round() as i32,
            (top * scale).round() as i32,
            (width * scale).round() as i32,
            (height * scale).round() as i32,
            SWP_NOACTIVATE,
        );
    }
}

unsafe fn do_fill_primary(hwnd_raw: isize) {
    let hwnd = raw_hwnd(hwnd_raw);
    if !is_valid(hwnd) {
        return;
    }
    let (sw, sh) = primary_size();
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, sw, sh, SWP_NOACTIVATE);
    }
}

unsafe fn do_hide(hwnd_raw: isize) {
    let hwnd = raw_hwnd(hwnd_raw);
    if is_valid(hwnd) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

unsafe fn do_show(hwnd_raw: isize, activate: bool) {
    let hwnd = raw_hwnd(hwnd_raw);
    if !is_valid(hwnd) {
        return;
    }
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        if activate {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Anchors the island at top-center, or docks it immediately to the left of
/// `beside` (physical rect) so it does not overlap a running fly-island.
pub fn place_island(
    hwnd: HWND,
    width: f32,
    height: f32,
    top: f32,
    beside: Option<(i32, i32, i32, i32)>,
    reserve_left: Option<f32>,
) {
    post(PoserCmd::PlaceIsland {
        hwnd: hwnd.0 as isize,
        width,
        height,
        top,
        beside,
        reserve_left,
    });
}

/// Places the Stage Manager strip on the left edge of the primary screen.
pub fn place_stage_sidebar(hwnd: HWND, left: f32, top: f32, width: f32, height: f32) {
    post(PoserCmd::PlaceStage {
        hwnd: hwnd.0 as isize,
        left,
        top,
        width,
        height,
    });
}

/// Fills the primary screen (physical pixels) with the window.
pub fn fill_primary_screen(hwnd: HWND) {
    post(PoserCmd::FillPrimary {
        hwnd: hwnd.0 as isize,
    });
}

pub fn hide_window(hwnd: HWND) {
    post(PoserCmd::Hide {
        hwnd: hwnd.0 as isize,
    });
}

pub fn show_window(hwnd: HWND, activate: bool) {
    post(PoserCmd::Show {
        hwnd: hwnd.0 as isize,
        activate,
    });
}

// ---------------------------------------------------------------------------
// Window management for Stage Manager
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct OpenWindow {
    pub hwnd: isize,
    pub title: String,
    pub exe_path: String,
    pub exe_name: String,
    pub app_name: String,
    pub pid: u32,
    pub minimized: bool,
    pub active: bool,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn own_pid() -> u32 {
    std::process::id()
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

fn window_title(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if n <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// Full exe path of a process id, if accessible.
pub fn process_exe(pid: u32) -> Option<PathBuf> {
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        let r = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        r.ok()?;
        Some(PathBuf::from(std::ffi::OsString::from_wide(
            &buf[..size as usize],
        )))
    }
}

fn exe_name_of(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

/// Friendly display name for a process executable.
pub fn friendly_app_name(exe_name: &str) -> String {
    let lower = exe_name.to_lowercase();
    let known = match lower.as_str() {
        "chrome" => Some("Google Chrome"),
        "msedge" => Some("Microsoft Edge"),
        "firefox" => Some("Firefox"),
        "brave" => Some("Brave"),
        "code" | "code - insiders" => Some("Visual Studio Code"),
        "cursor" => Some("Cursor"),
        "explorer" => Some("文件资源管理器"),
        "wechat" | "weixin" => Some("微信"),
        "qq" => Some("QQ"),
        "dingtalk" => Some("钉钉"),
        "feishu" | "lark" => Some("飞书"),
        "telegram" => Some("Telegram"),
        "discord" => Some("Discord"),
        "spotify" => Some("Spotify"),
        "steam" => Some("Steam"),
        "cloudmusic" => Some("网易云音乐"),
        "windows-terminal" | "windowsterminal" => Some("Windows Terminal"),
        "powershell" | "pwsh" => Some("PowerShell"),
        "cmd" => Some("命令提示符"),
        "notepad" => Some("记事本"),
        "mspaint" => Some("画图"),
        "snippingtool" => Some("截图工具"),
        "applicationframehost" => Some("Windows 应用"),
        "fly-island" => Some("fly-island"),
        "deskdock" => Some("DeskDock"),
        "ms-teams" | "teams" => Some("Microsoft Teams"),
        "everything" => Some("Everything"),
        "wps" | "wpscloudsvr" | "et" | "wpp" => Some("WPS Office"),
        "acrobat" | "acroread" => Some("Adobe Acrobat"),
        "photoshop" => Some("Adobe Photoshop"),
        _ => None,
    };
    match known {
        Some(n) => n.to_string(),
        None => {
            let mut chars = exe_name.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                None => "未知应用".to_string(),
            }
        }
    }
}

const IGNORED_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "XamlExplorerHostIslandWindow",
    "SysShadow",
    "TaskListThumbnailWnd",
    "EdgeUiInputTopWndClass",
    "NarratorHelperWindow",
    "WindowsDashboard",
    "SearchHost",
    "StartMenuExperienceHost",
    "Shell_InputSwitchTopLevelWindow",
    "ApplicationManager_ImmersiveShellWindow",
];

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    let out = unsafe { &mut *(lparam.0 as *mut Vec<OpenWindow>) };
    unsafe { inspect_window(hwnd, out) };
    windows::core::BOOL(1)
}

unsafe fn inspect_window(hwnd: HWND, out: &mut Vec<OpenWindow>) {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return;
        }
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
            return;
        }
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return;
        }
        let class = class_name(hwnd);
        if IGNORED_CLASSES.contains(&class.as_str()) {
            return;
        }
        let title = window_title(hwnd);
        if title.trim().is_empty() {
            return;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == own_pid() {
            return;
        }
        let Some(exe) = process_exe(pid) else {
            return;
        };
        let exe_lower = exe.to_string_lossy().to_lowercase();
        // Shell surfaces that should never show up as a "stage".
        if exe_lower.contains("\\windows\\systemapps\\")
            || exe_lower.contains("\\windows\\immersivecontrolpanel\\")
            || exe_lower.ends_with("\\searchapp.exe")
            || exe_lower.ends_with("\\startmenuexperiencehost.exe")
            || exe_lower.ends_with("\\shellexperiencehost.exe")
        {
            return;
        }
        let minimized = IsIconic(hwnd).as_bool();
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if !minimized && (w < 120 || h < 80) {
            return;
        }
        // Skip windows parked completely off-screen.
        if !minimized {
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            if rect.right <= 0 || rect.bottom <= 0 || rect.left >= sw || rect.top >= sh {
                return;
            }
        }
        let exe_name = exe_name_of(&exe_lower);
        let mut title: String = title.chars().take(80).collect();
        if title.chars().count() == 80 {
            title.push('…');
        }
        out.push(OpenWindow {
            hwnd: hwnd.0 as isize,
            title,
            app_name: friendly_app_name(&exe_name),
            exe_path: exe_lower,
            exe_name,
            pid,
            minimized,
            active: GetForegroundWindow() == hwnd,
        });
    }
}

/// Snapshot of the user's top-level windows, most recently active first.
pub fn list_windows() -> Vec<OpenWindow> {
    let mut out: Vec<OpenWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut out as *mut Vec<OpenWindow> as isize),
        );
    }
    // Foreground window first, then keep EnumWindows' z-order.
    out.sort_by_key(|w| if w.active { 0 } else { 1 });
    out
}

/// Foreground window's exe path (used to highlight the active stage).
pub fn foreground_exe() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        process_exe(pid).map(|p| p.to_string_lossy().to_lowercase())
    }
}

/// Restores (if minimized) and brings a window to the foreground.
pub fn focus_window(hwnd_raw: isize) {
    post(PoserCmd::FocusRaw { raw: hwnd_raw });
}

unsafe fn do_focus_window(hwnd_raw: isize) {
    let hwnd = raw_hwnd(hwnd_raw);
    if !is_valid(hwnd) {
        return;
    }
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let fg_before = GetForegroundWindow();
        if fg_before == hwnd {
            return;
        }
        let fg_tid = GetWindowThreadProcessId(fg_before, None);
        let target_tid = GetWindowThreadProcessId(hwnd, None);
        let cur_tid = GetCurrentThreadId();
        // A synthetic Alt keypress lifts the foreground lock for this process.
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        let a1 = AttachThreadInput(cur_tid, fg_tid, true).as_bool();
        let a2 = if target_tid != fg_tid && target_tid != cur_tid {
            AttachThreadInput(cur_tid, target_tid, true).as_bool()
        } else {
            false
        };
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        let mut fg_after = GetForegroundWindow();
        if fg_after != hwnd {
            SwitchToThisWindow(hwnd, true);
            fg_after = GetForegroundWindow();
        }
        if a2 {
            let _ = AttachThreadInput(cur_tid, target_tid, false);
        }
        if a1 {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
        log::debug!(
            "focus {:#x}: attached {}/{} foreground {:#x} -> {:#x}",
            hwnd_raw,
            a1,
            a2,
            fg_before.0 as isize,
            fg_after.0 as isize
        );
    }
}

/// Raw handle of the current foreground window (0 when there is none).
pub fn foreground_hwnd() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

/// Politely asks a window to close (WM_CLOSE).
pub fn close_window(hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut c_void);
    if is_valid(hwnd) {
        unsafe {
            let _ = PostMessageW(
                Some(hwnd),
                WM_CLOSE,
                windows::Win32::Foundation::WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

/// Copies a window's pixels with `PrintWindow`, crops the invisible DWM frame
/// and downscales the result into a small `RenderImage` thumbnail.
pub fn capture_window(hwnd_raw: isize, max_w: i32, max_h: i32) -> Option<Arc<RenderImage>> {
    let hwnd = HWND(hwnd_raw as *mut c_void);
    if !is_valid(hwnd) || unsafe { IsIconic(hwnd).as_bool() } {
        return None;
    }
    unsafe {
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() {
            return None;
        }
        let mut fr = wr;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut fr as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        );
        let ww = wr.right - wr.left;
        let wh = wr.bottom - wr.top;
        let fw = fr.right - fr.left;
        let fh = fr.bottom - fr.top;
        if ww <= 0 || wh <= 0 || ww > 4096 || wh > 4096 || fw <= 0 || fh <= 0 {
            return None;
        }

        let screen_dc: HDC = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ww,
                biHeight: -wh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let dib = match CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) => b,
            Err(_) => {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return None;
            }
        };
        let old = SelectObject(mem_dc, HGDIOBJ(dib.0));
        // Clear to a dark neutral so windows that refuse to paint don't show garbage.
        let byte_len = (ww as usize) * (wh as usize) * 4;
        std::ptr::write_bytes(bits as *mut u8, 0x20, byte_len);
        let ok = PrintWindow(hwnd, mem_dc, PRINT_WINDOW_FLAGS(2)).as_bool();
        // The DIB's pixel memory is only valid while the bitmap is selected and
        // alive, so copy the pixels out before releasing the GDI objects.
        let raw: Vec<u8> = if ok {
            std::slice::from_raw_parts(bits as *const u8, byte_len).to_vec()
        } else {
            Vec::new()
        };
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        if !ok || raw.len() != byte_len {
            return None;
        }

        // Raw capture is BGRA at ww x wh. Crop to the visible DWM frame.
        let src = raw.as_slice();
        let off_x = (fr.left - wr.left).clamp(0, ww - 1) as usize;
        let off_y = (fr.top - wr.top).clamp(0, wh - 1) as usize;
        let cw = (fw as usize).min(ww as usize - off_x);
        let ch = (fh as usize).min(wh as usize - off_y);
        let mut cropped: RgbaImage = RgbaImage::new(cw as u32, ch as u32);
        let dst = cropped.as_mut();
        let mut content_pixels = 0usize;
        for y in 0..ch {
            let src_row = ((y + off_y) * ww as usize + off_x) * 4;
            let dst_row = y * cw * 4;
            for x in 0..cw {
                let s = src_row + x * 4;
                let d = dst_row + x * 4;
                dst[d] = src[s + 2];
                dst[d + 1] = src[s + 1];
                dst[d + 2] = src[s];
                dst[d + 3] = 255;
                if src[s].max(src[s + 1]).max(src[s + 2]) > 44 {
                    content_pixels += 1;
                }
            }
        }
        // Windows Terminal, some games and protected surfaces return an empty
        // black frame from PrintWindow. Treat near-blank captures as failures so
        // the UI can show its nicer gradient placeholder instead.
        if content_pixels * 500 < cw * ch {
            return None;
        }
        let (tw, th) = fit_size(cw as i32, ch as i32, max_w, max_h);
        let resized = if tw as usize != cw || th as usize != ch {
            image::imageops::resize(&cropped, tw, th, image::imageops::FilterType::Triangle)
        } else {
            cropped
        };
        let mut bgra = resized.into_raw();
        for px in bgra.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
        Some(render_image_from_bgra(tw, th, bgra))
    }
}

fn fit_size(w: i32, h: i32, max_w: i32, max_h: i32) -> (u32, u32) {
    let scale = (max_w as f32 / w as f32)
        .min(max_h as f32 / h as f32)
        .min(1.0);
    (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    )
}

/// Builds a GPUI `RenderImage` from tightly packed BGRA pixels.
pub fn render_image_from_bgra(width: u32, height: u32, bgra: Vec<u8>) -> Arc<RenderImage> {
    let buffer: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(width, height, bgra).expect("BGRA buffer size mismatch");
    Arc::new(RenderImage::new([Frame::new(buffer)]))
}

// ---------------------------------------------------------------------------
// App icons & Start Menu scanning
// ---------------------------------------------------------------------------

fn draw_hicon(hicon: HICON, size: u32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(mem_dc, HGDIOBJ(dib.0));
        let n = (size * size * 4) as usize;
        std::ptr::write_bytes(bits as *mut u8, 0, n);
        let drawn = DrawIconEx(
            mem_dc,
            0,
            0,
            hicon,
            size as i32,
            size as i32,
            0,
            None,
            DI_NORMAL,
        )
        .is_ok();
        // Copy the pixels out before deleting the DIB section.
        let mut data = if drawn {
            std::slice::from_raw_parts(bits as *const u8, n).to_vec()
        } else {
            Vec::new()
        };
        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);
        if !drawn || data.len() != n {
            return None;
        }
        // Some legacy icons draw with an all-zero alpha channel. Fall back to opaque.
        let any_alpha = data.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        if !any_alpha {
            for p in data.as_chunks_mut::<4>().0 {
                p[3] = 255;
            }
        }
        Some((size, size, data))
    }
}

/// Extracts an icon for a Start Menu shortcut as a BGRA `RenderImage`.
///
/// The icon is extracted directly from the shortcut's icon location with
/// `PrivateExtractIconsW` at the requested size. This avoids the system "jumbo"
/// image list: that list caches every icon at 256x256 (256 KB each) inside our
/// process, which cost ~40 MB for ~180 apps. If direct extraction fails we fall
/// back to the classic 32 px shell icon of the shortcut itself.
pub fn extract_icon(
    shortcut: &Path,
    icon_source: Option<&(PathBuf, i32)>,
    size: u32,
) -> Option<Arc<RenderImage>> {
    unsafe {
        if let Some((icon_path, icon_index)) = icon_source {
            let w = wide(&icon_path.to_string_lossy());
            if w.len() <= 260 {
                let mut file = [0u16; 260];
                file[..w.len()].copy_from_slice(&w);
                let mut icons = [HICON(std::ptr::null_mut()); 1];
                let mut icon_id = 0u32;
                let count = PrivateExtractIconsW(
                    &file,
                    *icon_index,
                    size as i32,
                    size as i32,
                    Some(&mut icons),
                    Some(&mut icon_id),
                    0,
                );
                if count > 0 && !icons[0].0.is_null() {
                    let out = draw_hicon(icons[0], size);
                    let _ = DestroyIcon(icons[0]);
                    if let Some((w, h, bgra)) = out {
                        return Some(render_image_from_bgra(w, h, bgra));
                    }
                }
            }
        }

        let w = wide(&shortcut.to_string_lossy());
        let mut sfi = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if r == 0 || sfi.hIcon.0.is_null() {
            return None;
        }
        let out = draw_hicon(sfi.hIcon, size);
        let _ = DestroyIcon(sfi.hIcon);
        let (w, h, bgra) = out?;
        Some(render_image_from_bgra(w, h, bgra))
    }
}

pub struct ResolvedLink {
    pub target: Option<PathBuf>,
    pub icon_source: Option<(PathBuf, i32)>,
}

/// Expands `%VAR%` references in a path string (used for icon locations).
fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let var = &after[..end];
            match std::env::var(var) {
                Ok(value) if !var.is_empty() => out.push_str(&value),
                _ => {
                    out.push('%');
                    out.push_str(var);
                    out.push('%');
                }
            }
            rest = &after[end + 1..];
        } else {
            out.push('%');
            out.push_str(after);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

/// Resolves a `.lnk` shortcut to its target executable and its preferred icon
/// location (`IShellLinkW::GetIconLocation`).
pub fn resolve_lnk(path: &Path) -> Option<ResolvedLink> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW =
            CoCreateInstance(&CLSID_ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = link.cast().ok()?;
        let w = wide(&path.to_string_lossy());
        pf.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?;

        let mut buf = [0u16; 1024];
        let target = if link.GetPath(&mut buf, std::ptr::null_mut(), 0).is_ok() {
            let s = from_wide(&buf);
            if s.is_empty() {
                None
            } else {
                Some(PathBuf::from(expand_env_vars(&s)))
            }
        } else {
            None
        };

        let mut icon_index = 0i32;
        let icon_source = if link.GetIconLocation(&mut buf, &mut icon_index).is_ok() {
            let s = expand_env_vars(&from_wide(&buf));
            if s.is_empty() {
                target.clone().map(|t| (t, 0))
            } else {
                Some((PathBuf::from(s), icon_index))
            }
        } else {
            target.clone().map(|t| (t, 0))
        };

        Some(ResolvedLink {
            target,
            icon_source,
        })
    }
}

pub struct ScannedApp {
    pub name: String,
    pub shortcut: PathBuf,
    pub target: Option<PathBuf>,
    pub icon_source: Option<(PathBuf, i32)>,
}

/// Scans both Start Menu program trees for `.lnk` shortcuts (deduplicated by name).
pub fn scan_start_menu() -> Vec<ScannedApp> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        roots.push(PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Ok(program_data) = std::env::var("ProgramData") {
        roots.push(PathBuf::from(program_data).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    let mut files: Vec<PathBuf> = Vec::new();
    for root in &roots {
        collect_lnk(root, 0, &mut files);
    }
    let mut apps: Vec<ScannedApp> = Vec::new();
    let mut seen_names: Vec<String> = Vec::new();
    for file in files {
        let Some(stem) = file.file_stem().map(|s| s.to_string_lossy().to_string()) else {
            continue;
        };
        let lower = stem.to_lowercase();
        if [
            "uninstall",
            "卸载",
            "readme",
            "帮助",
            "help",
            "website",
            "documentation",
            "release notes",
            "license",
            "manual",
            "更新日志",
            "用户手册",
        ]
        .iter()
        .any(|k| lower.contains(k))
        {
            continue;
        }
        if seen_names.contains(&lower) {
            continue;
        }
        seen_names.push(lower);
        let (target, icon_source) = match resolve_lnk(&file) {
            Some(resolved) => (resolved.target, resolved.icon_source),
            None => (None, None),
        };
        apps.push(ScannedApp {
            name: stem,
            shortcut: file,
            target,
            icon_source,
        });
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

fn collect_lnk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_lnk(&path, depth + 1, out);
        } else if path
            .extension()
            .map(|e| e.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

/// Opens a file, shortcut or URL with the system shell.
pub fn shell_open(path: &Path) -> bool {
    let w = wide(&path.to_string_lossy());
    let op = wide("open");
    unsafe {
        let r = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        );
        r.0 as usize > 32
    }
}

// ---------------------------------------------------------------------------
// System info
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
pub struct TimeInfo {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub day_of_week: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

pub fn local_time() -> TimeInfo {
    let st: SYSTEMTIME = unsafe { GetLocalTime() };
    TimeInfo {
        year: st.wYear,
        month: st.wMonth,
        day: st.wDay,
        day_of_week: st.wDayOfWeek,
        hour: st.wHour,
        minute: st.wMinute,
        second: st.wSecond,
    }
}

#[derive(Clone, Copy, Default)]
pub struct BatteryInfo {
    pub percent: u8,
    pub on_ac: bool,
    pub present: bool,
}

pub fn battery_info() -> BatteryInfo {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut s).is_err() {
            return BatteryInfo::default();
        }
    }
    let present = s.BatteryFlag != 128; // BATTERY_FLAG_NO_BATTERY
    BatteryInfo {
        percent: if s.BatteryLifePercent <= 100 {
            s.BatteryLifePercent
        } else {
            0
        },
        on_ac: s.ACLineStatus == 1,
        present,
    }
}

#[cfg(target_arch = "x86_64")]
#[link(name = "ntdll")]
unsafe extern "system" {
    /// `NtQuerySystemInformation(SystemProcessInformation = 5, ...)`.
    fn NtQuerySystemInformation(class: u32, info: *mut c_void, len: u32, ret_len: *mut u32) -> i32;
}

static WSP_BUFFER: OnceLock<std::sync::Mutex<Vec<u8>>> = OnceLock::new();

/// Private working set in MiB — the number Task Manager shows in its "Memory"
/// column. Read from `SYSTEM_PROCESS_INFORMATION.WorkingSetPrivateSize` via
/// `NtQuerySystemInformation(SystemProcessInformation)`, which is a single
/// syscall (no PDH runtime, no extra background memory).
///
/// Returns `None` if the query fails or the layout does not match, in which
/// case callers fall back to the total working set.
#[cfg(target_arch = "x86_64")]
pub fn own_private_ws_mb() -> Option<f32> {
    const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004u32 as i32;
    const SYSTEM_PROCESS_INFORMATION: u32 = 5;
    // Offsets inside SYSTEM_PROCESS_INFORMATION on x64:
    //   0  NextEntryOffset (u32)
    //   8  WorkingSetPrivateSize (i64)
    //  80  UniqueProcessId (usize)
    const PID_OFFSET: usize = 80;
    const MIN_ENTRY: usize = PID_OFFSET + 8;

    let cell = WSP_BUFFER.get_or_init(|| std::sync::Mutex::new(vec![0u8; 512 * 1024]));
    let mut buf = cell.lock().ok()?;
    let pid = std::process::id() as usize;
    loop {
        let mut needed = 0u32;
        let status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_PROCESS_INFORMATION,
                buf.as_mut_ptr() as *mut c_void,
                buf.len() as u32,
                &mut needed,
            )
        };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            let new_len = (needed as usize).saturating_add(64 * 1024);
            if new_len > 64 * 1024 * 1024 {
                return None;
            }
            buf.resize(new_len, 0);
            continue;
        }
        if status != 0 {
            return None;
        }
        let mut offset = 0usize;
        while offset + MIN_ENTRY <= buf.len() {
            let next = u32::from_ne_bytes(buf[offset..offset + 4].try_into().ok()?) as usize;
            let ws_private = i64::from_ne_bytes(buf[offset + 8..offset + 16].try_into().ok()?);
            let unique_pid = usize::from_ne_bytes(
                buf[offset + PID_OFFSET..offset + PID_OFFSET + 8]
                    .try_into()
                    .ok()?,
            );
            if unique_pid == pid {
                return Some(ws_private as f32 / (1024.0 * 1024.0));
            }
            if next == 0 {
                break;
            }
            offset = offset.checked_add(next)?;
        }
        return None;
    }
}

#[cfg(not(target_arch = "x86_64"))]
pub fn own_private_ws_mb() -> Option<f32> {
    None
}

/// Total working set in MiB (this process), including shareable pages. Used as a
/// fallback when the private-working-set counter is unavailable.
pub fn own_memory_mb() -> f32 {
    unsafe {
        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        if GetProcessMemoryInfo(
            windows::Win32::System::Threading::GetCurrentProcess(),
            &mut counters,
            counters.cb,
        )
        .is_ok()
        {
            counters.WorkingSetSize as f32 / (1024.0 * 1024.0)
        } else {
            0.0
        }
    }
}

// ---------------------------------------------------------------------------
// fly-island companion integration
// ---------------------------------------------------------------------------

/// Finds the main fly-island stage window. fly-island.exe can own several
/// windows (translation, clipboard, pinned images…); the island itself is the
/// wide stage window pinned to the top edge of the screen.
pub fn find_fly_island_window() -> Option<isize> {
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let out = unsafe { &mut *(lparam.0 as *mut Vec<(isize, RECT)>) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return windows::core::BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0
                && let Some(exe) = process_exe(pid)
                && let Some(name) = exe.file_name().map(|n| n.to_string_lossy().to_lowercase())
                && name == "fly-island.exe"
            {
                let mut rc = RECT::default();
                if GetWindowRect(hwnd, &mut rc).is_ok() {
                    out.push((hwnd.0 as isize, rc));
                }
            }
        }
        windows::core::BOOL(1)
    }
    let mut candidates: Vec<(isize, RECT)> = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(cb),
            LPARAM(&mut candidates as *mut Vec<(isize, RECT)> as isize),
        );
    }
    if candidates.is_empty() {
        return None;
    }
    let described: Vec<String> = candidates
        .iter()
        .map(|(h, r)| format!("{:#x}:({},{})-({},{})", h, r.left, r.top, r.right, r.bottom))
        .collect();
    log::debug!("fly-island windows: {}", described.join(" "));

    // Prefer the wide stage window touching the top edge.
    let is_stage = |r: &RECT| {
        let w = r.right - r.left;
        r.top <= 120 && w >= 700
    };
    candidates
        .iter()
        .find(|(_, r)| is_stage(r))
        .or_else(|| {
            candidates.iter().max_by_key(|(_, r)| {
                (r.right - r.left).max(0) as i64 * (r.bottom - r.top).max(0) as i64
            })
        })
        .map(|(h, _)| *h)
}

/// Candidate install locations for fly-island.
pub fn fly_island_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("DESKDOCK_FLY_ISLAND") {
        v.push(PathBuf::from(p));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        v.push(PathBuf::from(&local).join("Programs\\fly-island\\fly-island.exe"));
        v.push(PathBuf::from(&local).join("fly-island\\fly-island.exe"));
        v.push(PathBuf::from(&local).join("Programs\\Fly Island\\fly-island.exe"));
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        v.push(PathBuf::from(pf).join("fly-island\\fly-island.exe"));
    }
    for dir in [
        "C:\\Program Files\\fly-island",
        "D:\\Program Files\\fly-island",
    ] {
        v.push(PathBuf::from(dir).join("fly-island.exe"));
    }
    v
}

pub fn find_fly_island_exe() -> Option<PathBuf> {
    fly_island_candidates().into_iter().find(|p| p.is_file())
}

pub fn launch_exe(path: &Path) -> bool {
    shell_open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_size_scales_down_preserving_aspect_ratio() {
        // 1920x1080 into 336x210 -> width-limited.
        assert_eq!(fit_size(1920, 1080, 336, 210), (336, 189));
        // Smaller images are never upscaled.
        assert_eq!(fit_size(200, 100, 336, 210), (200, 100));
        // Tall windows are height-limited.
        assert_eq!(fit_size(400, 2000, 336, 210), (42, 210));
    }

    #[test]
    fn from_wide_stops_at_nul() {
        let buf = [b'A' as u16, b'B' as u16, 0, b'C' as u16];
        assert_eq!(from_wide(&buf), "AB");
    }
}
