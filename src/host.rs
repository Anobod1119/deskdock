//! Native Win32 host window for the embedded fly-island window.
//!
//! DeskDock no longer draws its own Dynamic Island. Instead a dedicated thread
//! owns a plain Win32 host window that covers the primary screen with its
//! client origin at (0, 0). The window is made transparent with DWM
//! blur-behind (the same technique tao uses for fly-island itself) and is
//! click-through via `WM_NCHITTEST -> HTTRANSPARENT`.
//!
//! fly-island's main window is reparented into this host as a `WS_CHILD`
//! without moving it. Because the host's client origin coincides with the
//! screen origin, fly-island's own stage coordinates (centered top strip) stay
//! valid, so its geometry, hover and expand logic keep working unmodified.
//! The child still receives the mouse wherever its visible island is; clicks
//! everywhere else fall through to the desktop.
//!
//! (A GPUI window cannot be used as the host: GPUI's DirectComposition surface
//! with `WS_EX_NOREDIRECTIONBITMAP` hides child HWNDs behind its swapchain.)

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use async_channel::{Receiver, Sender};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_BB_BLURREGION, DWM_BB_ENABLE, DWM_BLURBEHIND, DwmEnableBlurBehindWindow,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateRectRgn, DeleteObject, EndPaint, HGDIOBJ, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_EXSTYLE, GWL_STYLE,
    GetParent, GetWindowLongW, GetWindowRect, HWND_TOPMOST, IsWindow, IsWindowVisible, MSG,
    PM_REMOVE, PeekMessageW, PostQuitMessage, RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SetParent, SetWindowLongW, SetWindowPos, ShowWindow, TranslateMessage, WM_CLOSE, WM_DESTROY,
    WM_DWMCOMPOSITIONCHANGED, WM_ERASEBKGND, WM_NCHITTEST, WM_PAINT, WNDCLASSEXW, WS_CAPTION,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP,
    WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
};
use windows::core::PCWSTR;

use crate::win;

pub enum HostCmd {
    /// Reparent fly-island's stage window into the host.
    Embed(isize),
    /// Release the embedded child (fly-island window exited or was replaced).
    Detach,
    /// Hide / show the host window (and with it the embedded island).
    SetVisible(bool),
    /// Detach the child, destroy the host window and stop the host thread.
    Shutdown(async_channel::Sender<()>),
}

struct HostedInfo {
    child: isize,
    orig_style: u32,
    orig_ex_style: u32,
    /// The WS_CHILD style we keep enforcing while the child is hosted.
    child_style: u32,
}

static HOST_TX: OnceLock<Sender<HostCmd>> = OnceLock::new();
static HOST_EVENT_TX: OnceLock<Sender<crate::state::BgEvent>> = OnceLock::new();
static HOSTED: Mutex<Option<HostedInfo>> = Mutex::new(None);
static HOSTED_FLY: AtomicIsize = AtomicIsize::new(0);
static HOST_HWND: AtomicIsize = AtomicIsize::new(0);

/// Starts the host window thread. Returns true when the thread was spawned.
/// `events` receives `BgEvent::QuitRequested` when the host window is asked to
/// close (e.g. `taskkill` without `/F` or a future tray "Quit" item).
pub fn spawn_host(events: Sender<crate::state::BgEvent>) -> bool {
    let _ = HOST_EVENT_TX.set(events);
    let (tx, rx) = async_channel::unbounded::<HostCmd>();
    let spawned = std::thread::Builder::new()
        .name("deskdock-host".into())
        .spawn(move || unsafe { host_thread_main(rx) })
        .is_ok();
    if spawned {
        let _ = HOST_TX.set(tx);
    }
    // Guard thread: fly-island (tao) rewrites its own GWL_STYLE whenever it
    // toggles cursor passthrough on hover; its subclass then restores WS_POPUP
    // and drops WS_CHILD. Keep re-asserting the child style so the window stays
    // embedded inside our host across hover / expand / collapse transitions.
    std::thread::Builder::new()
        .name("deskdock-host-guard".into())
        .spawn(move || unsafe { host_guard_loop() })
        .ok();
    spawned
}

unsafe fn host_guard_loop() {
    loop {
        let hosted = {
            let guard = HOSTED.lock().unwrap_or_else(|e| e.into_inner());
            guard.as_ref().map(|info| (info.child, info.child_style))
        };
        let Some((child_raw, child_style)) = hosted else {
            std::thread::sleep(std::time::Duration::from_millis(20));
            continue;
        };
        let child = win::raw_hwnd(child_raw);
        if win::is_valid(child) {
            unsafe {
                let host = raw_host_hwnd();
                let style = GetWindowLongW(child, GWL_STYLE) as u32;
                let parent = GetParent(child).ok();
                let parent_ok = parent.is_some_and(|p| p.0 == host.0);
                let bad = (style & WS_CHILD.0) == 0
                    || (style & WS_POPUP.0) != 0
                    || (style & WS_VISIBLE.0) == 0;
                if (bad || !parent_ok) && win::is_valid(host) {
                    // fly-island (tao) rewrites its top-level window style on every
                    // passthrough / focus change; Windows can drop the child out of
                    // our host when WS_CHILD disappears. Put it right back.
                    if !parent_ok {
                        let _ = SetParent(child, Some(host));
                    }
                    SetWindowLongW(child, GWL_STYLE, child_style as i32);
                    let _ = SetWindowPos(
                        child,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOZORDER
                            | SWP_NOACTIVATE
                            | SWP_FRAMECHANGED
                            | SWP_SHOWWINDOW,
                    );
                    log::debug!(
                        "host guard restored child (style was {style:#x}, parent_ok={parent_ok})"
                    );
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        } else {
            // The child window disappeared (fly-island exited): clear the stale hosting.
            detach_hosted();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

fn post(cmd: HostCmd) {
    if let Some(tx) = HOST_TX.get() {
        let _ = tx.send_blocking(cmd);
    }
}

fn raw_host_hwnd() -> HWND {
    win::raw_hwnd(HOST_HWND.load(Ordering::SeqCst))
}

/// The embedded fly-island window handle, if it is still alive.
pub fn hosted_fly() -> Option<isize> {
    let raw = HOSTED_FLY.load(Ordering::SeqCst);
    if raw != 0 && win::is_valid(win::raw_hwnd(raw)) {
        Some(raw)
    } else {
        None
    }
}

/// Asks the host thread to embed `fly` (fly-island's stage window).
pub fn embed_fly(fly: isize) {
    post(HostCmd::Embed(fly));
}

/// Asks the host thread to release the embedded child window.
pub fn detach_fly() {
    post(HostCmd::Detach);
}

/// Shows or hides the host window.
pub fn set_host_visible(visible: bool) {
    post(HostCmd::SetVisible(visible));
}

/// Detaches the embedded fly-island window (so it survives DeskDock quitting)
/// and blocks briefly until the host thread has finished cleaning up.
pub fn shutdown() {
    let Some(tx) = HOST_TX.get() else {
        return;
    };
    let (done_tx, done_rx) = async_channel::bounded::<()>(1);
    let _ = tx.send_blocking(HostCmd::Shutdown(done_tx));
    let _ = done_rx.recv_blocking();
    // Also release synchronously in case the host thread was already gone.
    detach_hosted();
}

unsafe fn apply_transparency(hwnd: HWND) {
    unsafe {
        let region = CreateRectRgn(0, 0, -1, -1);
        if region.0.is_null() {
            return;
        }
        let bb = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
            fEnable: true.into(),
            hRgnBlur: region,
            fTransitionOnMaximized: false.into(),
        };
        let _ = DwmEnableBlurBehindWindow(hwnd, &bb);
        let _ = DeleteObject(HGDIOBJ(region.0));
    }
}

unsafe extern "system" fn host_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        // Let the embedded fly-island child receive the mouse where its visible
        // island is. fly-island keeps WS_EX_TRANSPARENT on its stage window while
        // the cursor is outside the island shape; everywhere else the host falls
        // through to the windows underneath (desktop, Stage Manager, Launchpad…).
        // Delegating to DefWindowProcW for the island area makes Windows route
        // mouse messages into the child hierarchy.
        WM_NCHITTEST => {
            let raw = HOSTED_FLY.load(Ordering::SeqCst);
            if raw != 0 {
                let child = win::raw_hwnd(raw);
                if win::is_valid(child) && unsafe { IsWindowVisible(child).as_bool() } {
                    let ex = unsafe { GetWindowLongW(child, GWL_EXSTYLE) } as u32;
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let mut rc = RECT::default();
                    let inside = unsafe { GetWindowRect(child, &mut rc).is_ok() }
                        && x >= rc.left
                        && x < rc.right
                        && y >= rc.top
                        && y < rc.bottom;
                    if inside && (ex & WS_EX_TRANSPARENT.0) == 0 {
                        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
                    }
                }
            }
            LRESULT(-1) // HTTRANSPARENT
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => unsafe {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        },
        WM_DWMCOMPOSITIONCHANGED => {
            unsafe { apply_transparency(hwnd) };
            LRESULT(0)
        }
        // Ask the GPUI side to quit cleanly; it calls `host::shutdown()`, which
        // detaches fly-island before the host window is destroyed.
        WM_CLOSE => {
            if let Some(tx) = HOST_EVENT_TX.get() {
                let _ = tx.try_send(crate::state::BgEvent::QuitRequested);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            detach_hosted();
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn embed_hosted(host: HWND, fly_raw: isize) {
    let fly = win::raw_hwnd(fly_raw);
    if !win::is_valid(host) || !win::is_valid(fly) || host == fly {
        return;
    }
    if let Ok(guard) = HOSTED.lock()
        && let Some(info) = guard.as_ref()
        && info.child == fly_raw
        && win::is_valid(win::raw_hwnd(info.child))
    {
        return; // already hosting this exact window
    }
    detach_hosted();
    unsafe {
        let orig_style = GetWindowLongW(fly, GWL_STYLE) as u32;
        let orig_ex_style = GetWindowLongW(fly, GWL_EXSTYLE) as u32;

        // fly-island keeps toggling WS_EX_TRANSPARENT on its own for click-through;
        // only the top-level-only extended styles are dropped here.
        let new_ex = orig_ex_style
            & !(WS_EX_TOOLWINDOW.0
                | WS_EX_APPWINDOW.0
                | WS_EX_TOPMOST.0
                | WS_EX_NOACTIVATE.0
                | WS_EX_LAYERED.0);
        let new_style = (orig_style
            & !(WS_POPUP.0
                | WS_CAPTION.0
                | WS_THICKFRAME.0
                | WS_SYSMENU.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0))
            | WS_CHILD.0
            | WS_VISIBLE.0;

        {
            let mut guard = HOSTED.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(HostedInfo {
                child: fly_raw,
                orig_style,
                orig_ex_style,
                child_style: new_style,
            });
        }
        HOSTED_FLY.store(fly_raw, Ordering::SeqCst);

        // Do not move the child: SetParent preserves its screen position and,
        // with the host's client origin at (0, 0), its stage coordinates remain
        // exactly where fly-island wants them.
        let _ = SetParent(fly, Some(host));
        SetWindowLongW(fly, GWL_STYLE, new_style as i32);
        SetWindowLongW(fly, GWL_EXSTYLE, new_ex as i32);
        let _ = SetWindowPos(
            fly,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOZORDER
                | SWP_NOACTIVATE
                | SWP_FRAMECHANGED
                | SWP_SHOWWINDOW,
        );
        log::info!(
            "embedded fly-island window {:#x} into host {:#x}",
            fly_raw,
            host.0 as isize
        );
    }
}

/// Restores an embedded fly-island window to a normal top-level window.
/// Safe to call repeatedly and when nothing is hosted.
pub fn detach_hosted() {
    let info = {
        let mut guard = HOSTED.lock().unwrap_or_else(|e| e.into_inner());
        guard.take()
    };
    HOSTED_FLY.store(0, Ordering::SeqCst);
    let Some(info) = info else {
        return;
    };
    let fly = win::raw_hwnd(info.child);
    if !win::is_valid(fly) {
        return;
    }
    unsafe {
        if let Ok(parent) = windows::Win32::UI::WindowsAndMessaging::GetParent(fly)
            && !parent.0.is_null()
        {
            let _ = SetParent(fly, None);
        }
        let restored_style = (info.orig_style & !WS_CHILD.0) | WS_POPUP.0;
        let restored_ex = info.orig_ex_style | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0;
        SetWindowLongW(fly, GWL_STYLE, restored_style as i32);
        SetWindowLongW(fly, GWL_EXSTYLE, restored_ex as i32);

        // Put the detached window back at top-center, where fly-island lives.
        let (sw, _sh) = win::primary_size();
        let mut rc = RECT::default();
        let (mut w, mut h) = (1100, 460);
        if GetWindowRect(fly, &mut rc).is_ok() {
            w = (rc.right - rc.left).max(1100);
            h = (rc.bottom - rc.top).max(460);
        }
        let _ = SetWindowPos(
            fly,
            Some(HWND_TOPMOST),
            (sw - w) / 2,
            0,
            w,
            h,
            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        log::info!("detached fly-island window {:#x}", info.child);
    }
}

unsafe fn host_thread_main(rx: Receiver<HostCmd>) {
    unsafe {
        let sw = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN,
        );
        let sh = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN,
        );
        // The host client area must cover the primary screen from (0, 0) so that
        // fly-island's screen-relative stage coordinates remain valid inside it.
        let hinst = match GetModuleHandleW(None) {
            Ok(h) => h,
            Err(_) => return,
        };
        let class_name = win::wide("DeskDockIslandHost");
        let title = win::wide("DeskDockIslandHost");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(host_wndproc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            log::error!("failed to register host window class");
            return;
        }
        // The host must be activatable so clicking the embedded island gives WebView2
        // focus. It deliberately stops short of the monitor's bottom edge: a window
        // covering the whole monitor that became foreground would be mistaken for a
        // fullscreen game by fly-island's game detector and retract the island.
        let host_h = (sh - 100).max(600);
        let host = match CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            sw,
            host_h,
            None,
            None,
            Some(hinst.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                log::error!("failed to create host window: {e}");
                return;
            }
        };
        HOST_HWND.store(host.0 as isize, Ordering::SeqCst);
        apply_transparency(host);
        let _ = ShowWindow(host, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            host,
            Some(HWND_TOPMOST),
            0,
            0,
            sw,
            host_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        log::info!(
            "island host window created {:#x} ({}x{})",
            host.0 as isize,
            sw,
            host_h
        );

        let mut msg = MSG::default();
        let mut running = true;
        while running {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    HostCmd::Embed(fly) => embed_hosted(host, fly),
                    HostCmd::Detach => detach_hosted(),
                    HostCmd::SetVisible(visible) => {
                        if !win::is_valid(host) {
                            continue;
                        }
                        if visible {
                            let _ = ShowWindow(host, SW_SHOWNOACTIVATE);
                            let _ = SetWindowPos(
                                host,
                                Some(HWND_TOPMOST),
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                            );
                        } else {
                            let _ = ShowWindow(host, SW_HIDE);
                        }
                    }
                    HostCmd::Shutdown(done) => {
                        detach_hosted();
                        if IsWindow(Some(host)).as_bool() {
                            let _ = DestroyWindow(host);
                        }
                        PostQuitMessage(0);
                        let _ = done.send_blocking(());
                        running = false;
                        break;
                    }
                }
            }
            if running && !IsWindow(Some(host)).as_bool() {
                running = false;
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        HOST_HWND.store(0, Ordering::SeqCst);
        HOSTED_FLY.store(0, Ordering::SeqCst);
    }
}
