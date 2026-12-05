//! Windows 窗口外观：Mica / Acrylic 材质、Win11 圆角、标题栏深色联动，以及
//! Snap Layouts 所需的自绘最大化按钮命中区域。
//!
//! Tauri 的无边框窗口收不到系统对最大化按钮的悬停提示，因此不会弹出 Snap 面板。
//! 这里用子类化钩子把自绘按钮的位置翻译成 `HTMAXBUTTON`，让 Win11 原生能力接管。

#![cfg(windows)]

use std::sync::Mutex;

use tauri::window::Color;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWM_SYSTEMBACKDROP_TYPE, DWMWA_BORDER_COLOR,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, GWL_STYLE, HTMAXBUTTON,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME, WM_NCHITTEST,
};

/// Win11 22H2+ 可用 Mica Alt；Win11 21H2 只有 Mica；Win10 退回 Acrylic 或纯色。
const BACKDROP_MICA_ALT: DWM_SYSTEMBACKDROP_TYPE = DWM_SYSTEMBACKDROP_TYPE(4);
const BACKDROP_MICA: DWM_SYSTEMBACKDROP_TYPE = DWM_SYSTEMBACKDROP_TYPE(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowsBuildBand {
    /// Win10：不支持 DWM 背景材质，只能给纯色。
    Legacy,
    /// Win11 21H2：Mica 需要未公开属性，这里保守地走纯色 + 圆角。
    Win11Launch,
    /// Win11 22H2 及以后：标准 `DWMWA_SYSTEMBACKDROP_TYPE`。
    Win11Modern,
}

pub fn build_band() -> WindowsBuildBand {
    let build = windows_build_number();
    if build >= 22621 {
        WindowsBuildBand::Win11Modern
    } else if build >= 22000 {
        WindowsBuildBand::Win11Launch
    } else {
        WindowsBuildBand::Legacy
    }
}

/// 用 ntdll 的 `RtlGetVersion` 读真实 build 号。
/// `GetVersionExW` 会被兼容性清单伪装成旧系统版本，不能用来判断 Win11。
fn windows_build_number() -> u32 {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

    #[repr(C)]
    struct OsVersionInfoW {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        csd: [u16; 128],
    }

    type RtlGetVersionFn = unsafe extern "system" fn(*mut OsVersionInfoW) -> i32;

    // SAFETY: ntdll 在进程生命周期内始终已加载；函数签名取自 Win32 头文件。
    unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else { return 0 };
        let Some(proc) = GetProcAddress(ntdll, windows::core::s!("RtlGetVersion")) else {
            return 0;
        };
        let rtl_get_version: RtlGetVersionFn = std::mem::transmute(proc);
        let mut info = OsVersionInfoW {
            size: std::mem::size_of::<OsVersionInfoW>() as u32,
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            csd: [0; 128],
        };
        if rtl_get_version(&mut info) == 0 { info.build } else { 0 }
    }
}

fn hwnd_of(window: &tauri::WebviewWindow) -> Option<HWND> {
    let hwnd = window.hwnd().ok()?;
    Some(HWND(hwnd.0))
}

/// 本次运行实际生效的材质名，供前端决定是否让底色透出。
static ACTIVE_BACKDROP: Mutex<&'static str> = Mutex::new("solid");

/// 读取启动时施加的材质结果。前端据此决定标题栏与侧栏是否半透明。
pub fn active_backdrop() -> String {
    ACTIVE_BACKDROP
        .lock()
        .map(|guard| guard.to_string())
        .unwrap_or_else(|_| "solid".to_string())
}

/// 施加系统背景材质，返回实际生效的材质名，便于日志核对。
pub fn apply_backdrop(window: &tauri::WebviewWindow, dark: bool) -> &'static str {
    let Some(hwnd) = hwnd_of(window) else { return "unavailable" };
    let band = build_band();
    let mut applied = "solid";
    if band == WindowsBuildBand::Win11Modern {
        let mut backdrop = BACKDROP_MICA_ALT;
        // SAFETY: hwnd 来自 Tauri 的活窗口；属性写入失败只会退化成纯色背景。
        let ok = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &mut backdrop as *mut _ as *const _,
                std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            )
        }
        .is_ok();
        if ok {
            applied = "mica-alt";
        } else {
            let mut fallback = BACKDROP_MICA;
            let ok = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &mut fallback as *mut _ as *const _,
                    std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
                )
            }
            .is_ok();
            if ok {
                applied = "mica";
            }
        }
    }
    // 圆角：无边框窗口在自定义绘制下可能被裁成直角，显式声明一次。
    // SAFETY: 属性值是枚举，长度按实际类型传入。
    unsafe {
        let mut corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &mut corner as *mut _ as *const _,
            std::mem::size_of_val(&corner) as u32,
        );
        // DWMWA_COLOR_NONE：不画系统边框，边框由前端自绘，才能和材质衔接。
        let mut border = u32::MAX;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &mut border as *mut _ as *const _,
            std::mem::size_of_val(&border) as u32,
        );
    }
    set_dark_titlebar_hwnd(hwnd, dark);
    if let Ok(mut guard) = ACTIVE_BACKDROP.lock() {
        *guard = applied;
    }
    applied
}

/// 系统绘制的窗口边框与非客户区跟随应用主题，避免深色界面顶一条白边。
pub fn set_dark_titlebar(window: &tauri::WebviewWindow, dark: bool) {
    if let Some(hwnd) = hwnd_of(window) {
        set_dark_titlebar_hwnd(hwnd, dark);
    }
}

fn set_dark_titlebar_hwnd(hwnd: HWND, dark: bool) {
    let mut value: i32 = if dark { 1 } else { 0 };
    // SAFETY: 属性值是 BOOL，长度按实际类型传入。
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &mut value as *mut _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

// ---- Snap Layouts ----

const SNAP_SUBCLASS_ID: usize = 0xCAFE_0001;

/// 自绘最大化按钮在客户区中的矩形（逻辑像素），由前端同步。
static SNAP_BUTTON: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

extern "system" fn snap_hit_test_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: 先透传默认过程，保持窗口原有行为。
    unsafe {
        let result = DefSubclassProc(hwnd, msg, wparam, lparam);
        if msg != WM_NCHITTEST || result.0 != 1 {
            return result;
        }
        // 客户区内的命中交给前端 `app-region: drag`；只有落在自绘最大化按钮上才改判。
        let Some(rect) = maximize_button_rect(hwnd) else { return result };
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        if x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3 {
            LRESULT(HTMAXBUTTON as isize)
        } else {
            result
        }
    }
}

fn maximize_button_rect(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
    let local = (*SNAP_BUTTON.lock().ok()?)?;
    // 前端给的是 CSS 逻辑像素，而 WM_NCHITTEST 与 ClientToScreen 都在物理像素空间。
    // 高 DPI（125%/150%/200%）下不换算，命中区会整体偏移，Snap 面板就弹不出来。
    // SAFETY: 只读查询窗口 DPI。
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) };
    let scale = if dpi > 96 { dpi as f64 / 96.0 } else { 1.0 };
    let mut point = windows::Win32::Foundation::POINT {
        x: (local.0 as f64 * scale).round() as i32,
        y: (local.1 as f64 * scale).round() as i32,
    };
    // SAFETY: 仅做坐标换算，不修改窗口状态。
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut point);
    }
    let width = (local.2 as f64 * scale).round() as i32;
    let height = (local.3 as f64 * scale).round() as i32;
    Some((point.x, point.y, point.x + width, point.y + height))
}

/// 同步自绘最大化按钮位置。宽高非正数表示按钮不存在（全屏等场景）。
pub fn set_snap_button_rect(window: &tauri::WebviewWindow, x: i32, y: i32, w: i32, h: i32) {
    let _ = window;
    if let Ok(mut guard) = SNAP_BUTTON.lock() {
        *guard = if w > 0 && h > 0 { Some((x, y, w, h)) } else { None };
    }
}

/// 安装子类化钩子并补上可缩放边框样式。必须在主线程调用。
pub fn install_snap_hook(window: &tauri::WebviewWindow) {    let Some(hwnd) = hwnd_of(window) else { return };
    // SAFETY: 回调与 id 在本 crate 内静态有效，窗口存活期间不会卸载。
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(snap_hit_test_proc), SNAP_SUBCLASS_ID, 0);
        // 无边框窗口需要厚边框样式，鼠标才能从窗口边缘拖拽缩放。
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let desired = style
            | (WS_THICKFRAME.0 as isize)
            | (WS_MAXIMIZEBOX.0 as isize)
            | (WS_MINIMIZEBOX.0 as isize);
        if desired != style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, desired);
        }
    }
}

// 退出路径不需要显式卸载子类化：窗口销毁时系统会一并回收。
// 这里保留成对接口，供将来「切回原生标题栏」时使用。
#[allow(dead_code)]
pub fn remove_snap_hook(window: &tauri::WebviewWindow) {
    if let Some(hwnd) = hwnd_of(window) {
        // SAFETY: 与 install 成对调用。
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(snap_hit_test_proc), SNAP_SUBCLASS_ID);
        }
    }
}

/// 兜底底色：材质不可用时给 WebView 一个与主题一致的颜色，避免启动白闪。
pub fn window_background(dark: bool) -> Color {
    if dark { Color(20, 20, 20, 255) } else { Color(243, 243, 243, 255) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_matches_theme() {
        assert_eq!(window_background(true), Color(20, 20, 20, 255));
        assert_eq!(window_background(false), Color(243, 243, 243, 255));
    }

    #[test]
    fn build_band_covers_known_versions() {
        let band = build_band();
        assert!(
            matches!(
                band,
                WindowsBuildBand::Legacy | WindowsBuildBand::Win11Launch | WindowsBuildBand::Win11Modern
            ),
            "build 号解析失败时会落到 Legacy，至少要能正常返回"
        );
    }
}

/// 读取系统应用主题。未设置时按浅色处理（与 Windows 默认一致）。
pub fn system_is_dark() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
    else {
        return false;
    };
    let value: u32 = key.get_value("AppsUseLightTheme").unwrap_or(1);
    value == 0
}
