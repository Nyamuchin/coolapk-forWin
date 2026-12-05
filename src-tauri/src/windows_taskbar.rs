//! Windows 任务栏集成：未读数角标、进度条、JumpList 跳转列表。
//!
//! 这三项都是「桌面应用才有的东西」，Web 前端做不到：
//! - 角标走 `ITaskbarList3::SetOverlayIcon`，要在内存里用 GDI 画一张带数字的图标；
//! - 进度条走 `SetProgressValue` / `SetProgressState`，下载时覆盖在任务栏图标上；
//! - JumpList 走 `ICustomDestinationList`，右键任务栏图标时列出常用入口。
//!
//! 角标图标按当前 DPI 现画，不在仓库里存一堆 png：数字 1~99 与「99+」宽度不同，
//! 预生成图片要么模糊要么数量爆炸。GDI 现画的成本是每次切未读数约 1ms，可以忽略。
//!
//! 所有 COM 对象都在调用线程内创建、用完即弃：`ITaskbarList3` 与 `HICON` 都不是 `Send`，
//! 缓存到全局 `static` 会编译不过；而这两个接口的创建成本在微秒级，
//! 它们本来就只在「未读数变了」「下载进度变了」这种低频时机被调用。
#![cfg(windows)]

use std::sync::Mutex;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, CreateBitmap,
    CreateCompatibleDC,
    CreateDIBSection, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteDC,
    DeleteObject, DrawTextW, Ellipse, FF_DONTCARE, FW_BOLD, GetDC, OUT_DEFAULT_PRECIS, ReleaseDC,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Controls::{
    HIMAGELIST, ILC_COLOR32, ImageList_Create, ImageList_Destroy, ImageList_ReplaceIcon,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::{
    DefSubclassProc, DestinationList, EnumerableObjectCollection, ICustomDestinationList,
    IShellLinkW, ITaskbarList3, SetWindowSubclass, ShellLink, TBPF_NOPROGRESS, TBPF_NORMAL,
    THB_FLAGS, THB_ICON, THB_TOOLTIP, THBF_ENABLED, THBN_CLICKED, THUMBBUTTON, THUMBBUTTONMASK,
    TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO, WM_COMMAND,
};
use windows::core::{HSTRING, Interface};

fn wide(value: &str) -> HSTRING {
    HSTRING::from(value)
}

/// 取任务栏对象。COM 初始化失败不算错误：非 COM 线程上 SetOverlayIcon 也常常能成。
fn taskbar() -> Option<ITaskbarList3> {
    unsafe {
        // 允许重复初始化：调用线程可能已经初始化过（返回 RPC_E_CHANGED_MODE 也照常往下走）。
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let instance: ITaskbarList3 =
            CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok()?;
        instance.HrInit().ok()?;
        Some(instance)
    }
}

/// 把 32 位 ARGB 位图画成图标。
fn icon_from_argb(width: i32, height: i32, pixels: &[u8]) -> Option<HICON> {
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let memory = CreateCompatibleDC(Some(screen));
        let _ = ReleaseDC(None, screen);
        if memory.is_invalid() {
            return None;
        }

        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        // 负高度表示自上而下的 DIB，和我们的像素数组顺序一致。
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB.0;

        let mut color_bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color = match CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut color_bits, None, 0) {
            Ok(bitmap) => bitmap,
            Err(_) => {
                let _ = DeleteDC(memory);
                return None;
            }
        };
        if color_bits.is_null() {
            let _ = DeleteObject(color.into());
            let _ = DeleteDC(memory);
            return None;
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), color_bits as *mut u8, pixels.len());

        // 掩码位图全 0：32 位图标的透明度由 alpha 通道决定，掩码只做兼容兜底。
        // 早期版本按 alpha 反推掩码位，结果掩码与 alpha 互相打架，任务栏上出现条纹。
        let stride = ((width + 31) / 32 * 4) as usize;
        let mask_bytes = vec![0u8; stride * height as usize];
        let mask = CreateBitmap(width, height, 1, 1, Some(mask_bytes.as_ptr() as *const std::ffi::c_void));
        if mask.is_invalid() {
            let _ = DeleteObject(color.into());
            let _ = DeleteDC(memory);
            return None;
        }

        let icon_info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&icon_info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        let _ = DeleteDC(memory);
        icon
    }
}

/// 画一张「红色圆底 + 白色数字」的角标图标。
fn render_badge(count: u32, size: i32) -> Option<HICON> {
    let size = size.clamp(16, 64);
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let text = if count > 99 { "99+".to_string() } else { count.to_string() };

    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let memory = CreateCompatibleDC(Some(screen));
        let _ = ReleaseDC(None, screen);
        if memory.is_invalid() {
            return None;
        }

        // 先在 32 位 DIB 上用 GDI 画圆和文字，再把像素交给 CreateIconIndirect。
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size;
        info.bmiHeader.biHeight = -size;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB.0;

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) => bitmap,
            Err(_) => {
                let _ = DeleteDC(memory);
                return None;
            }
        };
        if bits.is_null() {
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            return None;
        }

        let previous = SelectObject(memory, bitmap.into());
        // 酷安的品牌红：和通知小红点、点赞红保持一致。
        let brush = CreateSolidBrush(COLORREF(0x0038_4DE3));
        let old_brush = SelectObject(memory, brush.into());
        let _ = SetBkMode(memory, TRANSPARENT);
        let _ = Ellipse(memory, 0, 0, size, size + 1);
        let _ = SelectObject(memory, old_brush);
        let _ = DeleteObject(brush.into());

        // 「99+」要小一号才塞得进圆里。
        let height = if text.len() > 2 { (size as f32 * 0.52) as i32 } else { (size as f32 * 0.66) as i32 };
        let font = CreateFontW(
            height,
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 as u32) | (FF_DONTCARE.0 as u32),
            &wide("Segoe UI"),
        );
        let old_font = SelectObject(memory, font.into());
        let _ = SetTextColor(memory, COLORREF(0x00FF_FFFF));
        // DrawTextW 的垂直居中按整行高度算，小字号下会略微偏上，这里手动下移一像素。
        let mut rect = RECT { left: 0, top: 1, right: size, bottom: size + 1 };
        let mut label: Vec<u16> = text.encode_utf16().collect();
        let _ = DrawTextW(memory, &mut label, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let _ = SelectObject(memory, old_font);
        let _ = DeleteObject(font.into());
        let _ = SelectObject(memory, previous);

        std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), pixels.len());
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
    }

    // GDI 绘图只写颜色通道，alpha 始终是 0；这里按「画过的像素」补不透明，
    // 否则整个图标会被当成全透明，任务栏上什么也看不到。
    for pixel in pixels.chunks_exact_mut(4) {
        if pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0 {
            pixel[3] = 255;
        }
    }

    icon_from_argb(size, size, &pixels)
}

fn hwnd_of(window: &tauri::WebviewWindow) -> Option<HWND> {
    let hwnd = window.hwnd().ok()?;
    Some(HWND(hwnd.0))
}

/// 更新任务栏角标。`count` 为 `None` 或 0 时清除。
pub fn set_badge(window: &tauri::WebviewWindow, count: Option<u32>) -> Result<(), String> {
    let Some(hwnd) = hwnd_of(window) else { return Ok(()) };
    let Some(taskbar) = taskbar() else { return Ok(()) };

    let count = count.filter(|value| *value > 0);
    let icon = match count {
        Some(value) => {
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            let scale = if dpi > 96 { dpi as f32 / 96.0 } else { 1.0 };
            let size = (16.0 * scale).round().max(16.0) as i32;
            render_badge(value, size)
        }
        None => None,
    };

    let description = match count {
        Some(value) => wide(&format!("{value} 条未读")),
        None => wide(""),
    };
    unsafe {
        let _ = taskbar.SetOverlayIcon(hwnd, icon.unwrap_or_default(), &description);
    }
    if let Some(icon) = icon {
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }
    Ok(())
}

/// 设置任务栏进度条。`total` 为 0 时清除。
pub fn set_progress(window: &tauri::WebviewWindow, completed: u64, total: u64) -> Result<(), String> {
    let Some(hwnd) = hwnd_of(window) else { return Ok(()) };
    let Some(taskbar) = taskbar() else { return Ok(()) };
    unsafe {
        if total == 0 {
            let _ = taskbar.SetProgressState(hwnd, TBPF_NOPROGRESS);
        } else {
            let _ = taskbar.SetProgressState(hwnd, TBPF_NORMAL);
            let _ = taskbar.SetProgressValue(hwnd, completed.min(total), total);
        }
    }
    Ok(())
}

/// JumpList 里的一个任务入口。
struct TaskLink {
    title: &'static str,
    arguments: String,
    description: &'static str,
}

/// 未打包运行时给进程一个显式 AppUserModelID。
///
/// 任务栏的 JumpList 与「固定到任务栏」都按 AUMID 归档；没有 AUMID 的进程
/// 调 `ICustomDestinationList::CommitList` 会直接失败（实测 0x80070057）。
/// 打包运行时身份由 MSIX 清单给出，此时**不能**覆盖，否则通知会落到另一个 AUMID 上。
pub fn ensure_app_user_model_id() {
    if crate::windows_tile::has_package_identity() {
        return;
    }
    unsafe {
        let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&wide(
            "com.coolapk.windows.CoolapkDesktop",
        ));
    }
}

/// 重建右键任务栏图标时的跳转列表。
///
/// 任务用 `exe --route=<路径>` 的形式：进程启动时由 `route_from_args` 解析，
/// 已经在运行时则由单实例插件把参数转发给主窗口。
pub fn apply_jump_list() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let exe = exe.to_string_lossy().to_string();
    let tasks = [
        TaskLink { title: "发动态", arguments: "--route=/publish".into(), description: "打开动态发布" },
        TaskLink { title: "搜索", arguments: "--route=/search".into(), description: "打开搜索" },
        TaskLink { title: "消息", arguments: "--route=/messages".into(), description: "查看私信" },
        TaskLink { title: "收藏", arguments: "--route=/favorites".into(), description: "打开收藏夹" },
    ];

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let list: ICustomDestinationList =
            CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| format!("创建跳转列表失败：{error}"))?;
        let mut max_slots = 0u32;
        // 第二个参数回传「本次不允许出现的项」，我们不需要，但 BeginList 要求给出。
        let _removed: IObjectArray = list
            .BeginList(&mut max_slots)
            .map_err(|error| format!("开始写入失败：{error}"))?;

        let collection: IObjectCollection =
            CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| format!("创建任务集合失败：{error}"))?;
        for task in &tasks {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| format!("创建快捷方式失败：{error}"))?;
            link.SetPath(&wide(&exe)).map_err(|error| format!("设置程序路径失败：{error}"))?;
            link.SetArguments(&wide(&task.arguments)).map_err(|error| format!("设置参数失败：{error}"))?;
            link.SetDescription(&wide(task.description)).map_err(|error| format!("设置描述失败：{error}"))?;
            link.SetIconLocation(&wide(&exe), 0).map_err(|error| format!("设置图标失败：{error}"))?;
            let _ = task.title;
            collection.AddObject(&link).map_err(|error| format!("加入任务失败：{error}"))?;
        }
        let items: IObjectArray = collection.cast().map_err(|error| format!("转换任务集合失败：{error}"))?;
        list.AddUserTasks(&items).map_err(|error| format!("写入任务失败：{error}"))?;
        list.CommitList().map_err(|error| format!("提交失败：{error}"))?;
    }
    Ok(())
}

/// 从命令行参数里取 `--route=<路径>`，供 JumpList 任务直接落到指定页面。
pub fn route_from_args<I: IntoIterator<Item = String>>(args: I) -> Option<String> {
    for arg in args {
        if let Some(route) = arg.strip_prefix("--route=") {
            let route = route.trim();
            if route.starts_with('/') {
                return Some(route.to_string());
            }
        }
    }
    None
}

// ---- 缩略图工具栏 ----

/// 缩略图工具栏的三个按钮：刷新、搜索、发动态。
///
/// 图标用 `Segoe MDL2 Assets` 的字形现画：这套字体是 Windows 10/11 自带的，
/// 比手画矢量图形省事，而且和系统其它按钮的笔画粗细一致。
const THUMB_BUTTONS: [(u32, char, &str, &str); 3] = [
    (1, '\u{E72C}', "刷新", "refresh"),
    (2, '\u{E721}', "搜索", "search"),
    (3, '\u{E70F}', "发动态", "publish"),
];

const THUMB_SUBCLASS_ID: usize = 0xCAFE_0002;

/// 缩略图工具栏的图片列表。窗口存活期间必须一直有效，
/// 这里刻意不销毁：进程退出时系统会回收，提前释放会让悬停预览画出黑块。
static THUMB_IMAGES: Mutex<Option<HIMAGELIST>> = Mutex::new(None);
/// 点按钮时要往前端发事件，事件 API 需要 AppHandle。
static THUMB_APP: Mutex<Option<tauri::AppHandle>> = Mutex::new(None);

extern "system" fn thumb_command_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    unsafe {
        let result = DefSubclassProc(hwnd, msg, wparam, lparam);
        if msg != WM_COMMAND {
            return result;
        }
        // 高 16 位是通知码，THBN_CLICKED 表示用户点了缩略图工具栏上的按钮。
        let notification = ((wparam.0 >> 16) & 0xFFFF) as u32;
        if notification != THBN_CLICKED {
            return result;
        }
        let button = (wparam.0 & 0xFFFF) as u32;
        let Some((_, _, _, action)) = THUMB_BUTTONS.iter().find(|(id, ..)| *id == button) else {
            return result;
        };
        let action = action.to_string();
        let app = THUMB_APP.lock().ok().and_then(|slot| slot.clone());
        if let Some(app) = app {
            use tauri::{Emitter, Manager};
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
            let _ = app.emit_to("main", "taskbar:action", action);
        }
        result
    }
}

/// 画一个 MDL2 字形图标（白色前景、透明背景）。
fn render_glyph(glyph: char, size: i32) -> Option<HICON> {
    let size = size.clamp(16, 64);
    let mut pixels = vec![0u8; (size * size * 4) as usize];

    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let memory = CreateCompatibleDC(Some(screen));
        let _ = ReleaseDC(None, screen);
        if memory.is_invalid() {
            return None;
        }

        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size;
        info.bmiHeader.biHeight = -size;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB.0;

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) => bitmap,
            Err(_) => {
                let _ = DeleteDC(memory);
                return None;
            }
        };
        if bits.is_null() {
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            return None;
        }

        let previous = SelectObject(memory, bitmap.into());
        // 字形高度取 0.82 倍：MDL2 字形的行高比实际笔画高，撑满会顶到边。
        let font = CreateFontW(
            (size as f32 * 0.82) as i32,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 as u32) | (FF_DONTCARE.0 as u32),
            &wide("Segoe MDL2 Assets"),
        );
        let old_font = SelectObject(memory, font.into());
        let _ = SetBkMode(memory, TRANSPARENT);
        let _ = SetTextColor(memory, COLORREF(0x00FF_FFFF));
        let mut rect = RECT { left: 0, top: 0, right: size, bottom: size };
        let mut label: Vec<u16> = glyph.to_string().encode_utf16().collect();
        let _ = DrawTextW(memory, &mut label, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let _ = SelectObject(memory, old_font);
        let _ = DeleteObject(font.into());
        let _ = SelectObject(memory, previous);

        std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), pixels.len());
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
    }

    // 与角标同理：GDI 只写颜色通道，alpha 要按「画过没有」补。
    for pixel in pixels.chunks_exact_mut(4) {
        if pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0 {
            pixel[3] = 255;
        }
    }
    icon_from_argb(size, size, &pixels)
}

/// 安装缩略图工具栏：鼠标悬停任务栏图标时，预览下方出现刷新 / 搜索 / 发动态。
///
/// 必须在主线程、窗口创建完成后调用。失败不致命：部分系统设置下
/// `ThumbBarAddButtons` 会返回失败（例如任务栏被第三方工具接管），此时只是少三个按钮。
pub fn install_thumbnail_toolbar(window: &tauri::WebviewWindow, app: tauri::AppHandle) {
    let Some(hwnd) = hwnd_of(window) else { return };
    let Some(taskbar) = taskbar() else { return };
    if let Ok(mut slot) = THUMB_APP.lock() {
        *slot = Some(app);
    }

    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi > 96 { dpi as f32 / 96.0 } else { 1.0 };
        let size = (16.0 * scale).round().max(16.0) as i32;

        let images = ImageList_Create(size, size, ILC_COLOR32, THUMB_BUTTONS.len() as i32, 1);
        if images.is_invalid() {
            log::warn!("缩略图工具栏：图片列表创建失败");
            return;
        }
        for (_, glyph, _, _) in THUMB_BUTTONS {
            let Some(icon) = render_glyph(glyph, size) else { continue };
            ImageList_ReplaceIcon(images, -1, icon);
            let _ = DestroyIcon(icon);
        }
        if let Err(error) = taskbar.ThumbBarSetImageList(hwnd, images) {
            log::warn!("缩略图工具栏：设置图片列表失败：{error}");
            let _ = ImageList_Destroy(Some(images));
            return;
        }
        if let Ok(mut slot) = THUMB_IMAGES.lock() {
            *slot = Some(images);
        }

        let buttons: Vec<THUMBBUTTON> = THUMB_BUTTONS
            .iter()
            .enumerate()
            .map(|(index, (id, _, tip, _))| {
                let mut sz_tip = [0u16; 260];
                for (slot, unit) in sz_tip.iter_mut().zip(tip.encode_utf16()) {
                    *slot = unit;
                }
                THUMBBUTTON {
                    dwMask: THUMBBUTTONMASK(THB_ICON.0 | THB_TOOLTIP.0 | THB_FLAGS.0),
                    iId: *id,
                    iBitmap: index as u32,
                    hIcon: HICON::default(),
                    szTip: sz_tip,
                    dwFlags: THBF_ENABLED,
                }
            })
            .collect();
        if let Err(error) = taskbar.ThumbBarAddButtons(hwnd, &buttons) {
            log::warn!("缩略图工具栏：添加按钮失败：{error}");
            return;
        }
        let _ = SetWindowSubclass(hwnd, Some(thumb_command_proc), THUMB_SUBCLASS_ID, 0);
        log::info!("缩略图工具栏已安装：刷新 / 搜索 / 发动态");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_route_argument() {
        let args = ["coolapk_desktop.exe".to_string(), "--route=/messages".to_string()];
        assert_eq!(route_from_args(args).as_deref(), Some("/messages"));
    }

    #[test]
    fn ignores_relative_or_missing_routes() {
        assert_eq!(route_from_args(["--route=messages".to_string()]), None);
        assert_eq!(route_from_args(["--other".to_string()]), None);
        assert_eq!(route_from_args(Vec::new()), None);
    }

    #[test]
    fn thumbnail_buttons_are_distinct() {
        // 按钮 id 与动作名都不能重复，否则点哪一个都触发同一个动作。
        let mut ids: Vec<u32> = THUMB_BUTTONS.iter().map(|(id, ..)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), THUMB_BUTTONS.len());
        let mut actions: Vec<&str> = THUMB_BUTTONS.iter().map(|(_, _, _, action)| *action).collect();
        actions.sort_unstable();
        actions.dedup();
        assert_eq!(actions.len(), THUMB_BUTTONS.len());
    }
}
