use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, GetDC, GetDeviceCaps,
    ReleaseDC, SetWindowRgn, HGDIOBJ, LOGPIXELSX, RGN_OR,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetSystemMetrics, SetWindowPos, ShowWindow,
    SystemParametersInfoW, HWND_TOPMOST, SET_WINDOW_POS_FLAGS,
    SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, SW_HIDE, SW_SHOW,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};
use windows::core::PCWSTR;

pub fn screen_size_physical() -> (i32, i32) {
    unsafe {
        (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
    }
}

pub fn work_area_physical() -> (i32, i32, i32, i32) {
    unsafe {
        let mut rc = RECT::default();
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA, 0,
            Some(&mut rc as *mut RECT as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        (rc.left, rc.top, rc.right, rc.bottom)
    }
}

pub fn system_dpi() -> i32 {
    unsafe {
        let hdc = GetDC(HWND(std::ptr::null_mut()));
        let dpi = GetDeviceCaps(hdc, LOGPIXELSX);
        ReleaseDC(HWND(std::ptr::null_mut()), hdc);
        if dpi <= 0 { 96 } else { dpi }
    }
}

pub fn find_window(title: &str) -> Option<*mut std::ffi::c_void> {
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        match FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) {
            Ok(hwnd) if !hwnd.0.is_null() => Some(hwnd.0 as *mut std::ffi::c_void),
            _ => None,
        }
    }
}

/// 把窗口强制置顶（HWND_TOPMOST）
pub fn force_topmost(hwnd: *mut std::ffi::c_void) {
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd),
            HWND_TOPMOST,
            0, 0, 0, 0,
            SET_WINDOW_POS_FLAGS(0x0003), // SWP_NOMOVE | SWP_NOSIZE
        );
    }
}

/// 隐藏 / 显示 Windows 原生任务栏
pub fn set_native_taskbar_visible(visible: bool) {
    let class: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) {
            let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}

pub fn set_hit_regions(hwnd: *mut std::ffi::c_void, rects: &[(i32, i32, i32, i32)]) {
    if rects.is_empty() { return; }
    unsafe {
        let hwnd = HWND(hwnd);
        let (x0, y0, x1, y1) = rects[0];
        let region = CreateRectRgn(x0, y0, x1, y1);
        for &(x0, y0, x1, y1) in &rects[1..] {
            let r = CreateRectRgn(x0, y0, x1, y1);
            CombineRgn(region, region, r, RGN_OR);
            let _ = DeleteObject(HGDIOBJ(r.0));
        }
        let _ = SetWindowRgn(hwnd, region, true);
    }
}
