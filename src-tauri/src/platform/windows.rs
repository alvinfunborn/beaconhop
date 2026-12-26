use crate::model::*;
use std::{cell::Cell, ffi::c_void, mem::size_of, thread, time::Duration};
use windows::{
    core::{BOOL, GUID, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, Threading::*},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
};
thread_local! {static COM:Cell<bool>=const{Cell::new(false)};}
fn init_com() {
    COM.with(|c| {
        if !c.replace(true) {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
        }
    });
}
fn desktop_manager() -> Option<IVirtualDesktopManager> {
    init_com();
    unsafe {
        CoCreateInstance(
            &GUID::from_u128(0xaa509086_5ca9_4c25_8f95_589d3c07b48a),
            None,
            CLSCTX_ALL,
        )
        .ok()
    }
}
fn id(hwnd: HWND, pid: u32) -> String {
    format!("win:{pid}:{}", hwnd.0 as usize)
}
unsafe fn title(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    let mut text = vec![0u16; (len + 1).max(1) as usize];
    let n = GetWindowTextW(hwnd, &mut text);
    String::from_utf16_lossy(&text[..n.max(0) as usize])
}
unsafe fn app_path(pid: u32) -> String {
    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return String::new();
    };
    let mut buffer = vec![0u16; 32768];
    let mut size = buffer.len() as u32;
    let result = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_WIN32,
        PWSTR(buffer.as_mut_ptr()),
        &mut size,
    );
    let _ = CloseHandle(process);
    if result.is_ok() {
        String::from_utf16_lossy(&buffer[..size as usize])
    } else {
        String::new()
    }
}
thread_local! { static ICONS: std::cell::RefCell<std::collections::HashMap<u32, Option<String>>> = std::cell::RefCell::new(std::collections::HashMap::new()); }
unsafe fn app_icon(hwnd: HWND, pid: u32) -> Option<String> {
    ICONS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(icon) = cache.get(&pid) {
            return icon.clone();
        }
        let icon = capture_icon(hwnd);
        if cache.len() >= 256 {
            cache.clear();
        }
        cache.insert(pid, icon.clone());
        icon
    })
}
unsafe fn capture_icon(hwnd: HWND) -> Option<String> {
    let mut handle = 0usize;
    let _ = SendMessageTimeoutW(
        hwnd,
        WM_GETICON,
        WPARAM(ICON_SMALL2 as usize),
        LPARAM(0),
        SMTO_ABORTIFHUNG,
        30,
        Some(&mut handle),
    );
    if handle == 0 {
        handle = GetClassLongPtrW(hwnd, GCLP_HICONSM);
    }
    if handle == 0 {
        handle = GetClassLongPtrW(hwnd, GCLP_HICON);
    }
    if handle == 0 {
        return None;
    }
    let dc = CreateCompatibleDC(None);
    if dc.is_invalid() {
        return None;
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: 32,
        biHeight: -32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
        let _ = DeleteDC(dc);
        return None;
    };
    let previous = SelectObject(dc, bitmap.into());
    std::ptr::write_bytes(bits as *mut u8, 0, 32 * 32 * 4);
    let drawn = DrawIconEx(
        dc,
        0,
        0,
        HICON(handle as *mut c_void),
        32,
        32,
        0,
        None,
        DI_NORMAL,
    );
    let mut pixels = std::slice::from_raw_parts(bits as *const u8, 32 * 32 * 4).to_vec();
    SelectObject(dc, previous);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(dc);
    if drawn.is_err() {
        return None;
    }
    let has_alpha = pixels.chunks_exact(4).any(|p| p[3] != 0);
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        if !has_alpha {
            pixel[3] = if pixel[..3].iter().any(|c| *c != 0) {
                255
            } else {
                0
            };
        }
    }
    let mut data = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut data, 32, 32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .ok()?
            .write_image_data(&pixels)
            .ok()?;
    }
    use base64::Engine;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(data)
    ))
}
unsafe fn display(monitor: HMONITOR) -> Option<Display> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if !GetMonitorInfoW(monitor, &mut info as *mut _ as *mut MONITORINFO).as_bool() {
        return None;
    }
    let r = info.monitorInfo.rcMonitor;
    let name = String::from_utf16_lossy(
        &info.szDevice[..info
            .szDevice
            .iter()
            .position(|x| *x == 0)
            .unwrap_or(info.szDevice.len())],
    );
    let mut dpi_x = 96;
    let mut dpi_y = 96;
    let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
    Some(Display {
        id: format!("{}", monitor.0 as usize),
        name,
        bounds: Bounds {
            x: r.left as f64,
            y: r.top as f64,
            width: (r.right - r.left) as f64,
            height: (r.bottom - r.top) as f64,
        },
        scale: dpi_x as f64 / 96.,
    })
}
unsafe extern "system" fn monitor_callback(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    param: LPARAM,
) -> BOOL {
    if let Some(d) = display(monitor) {
        (*(param.0 as *mut Vec<Display>)).push(d);
    }
    true.into()
}
struct Inventory {
    windows: Vec<Destination>,
    manager: Option<IVirtualDesktopManager>,
}

fn has_auxiliary_style(style: u32) -> bool {
    let click_through = WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0;
    style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 || style & click_through == click_through
}

fn is_screen_buoy_overlay(name: &str, path: &str) -> bool {
    let Some(index) = name.strip_prefix("overlay_") else {
        return false;
    };
    !index.is_empty()
        && index.bytes().all(|byte| byte.is_ascii_digit())
        && std::path::Path::new(path)
            .file_name()
            .is_some_and(|exe| exe.eq_ignore_ascii_case("screen-buoy.exe"))
}

fn is_cloaked_auxiliary(cloaked: u32, current_desktop: Option<bool>) -> bool {
    // Only a window cloaked by the shell on a known inactive desktop is a target.
    cloaked != 0 && (cloaked != DWM_CLOAKED_SHELL || current_desktop != Some(false))
}

unsafe extern "system" fn window_callback(hwnd: HWND, param: LPARAM) -> BOOL {
    let inventory = &mut *(param.0 as *mut Inventory);
    if !IsWindowVisible(hwnd).as_bool() || hwnd == GetShellWindow() {
        return true.into();
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || pid == std::process::id() {
        return true.into();
    }
    let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    if has_auxiliary_style(style) {
        return true.into();
    }
    if GetWindow(hwnd, GW_OWNER)
        .map(|h| !h.is_invalid())
        .unwrap_or(false)
        && style & WS_EX_APPWINDOW.0 == 0
    {
        return true.into();
    }
    let name = title(hwnd);
    if name.trim().is_empty() {
        return true.into();
    }
    let mut r = RECT::default();
    if GetWindowRect(hwnd, &mut r).is_err() {
        return true.into();
    }
    let minimized = IsIconic(hwnd).as_bool();
    if minimized {
        let mut place = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut place).is_ok() {
            r = place.rcNormalPosition;
        }
    }
    if r.right - r.left < 50 || r.bottom - r.top < 30 {
        return true.into();
    }
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let current = inventory
        .manager
        .as_ref()
        .and_then(|m| m.IsWindowOnCurrentVirtualDesktop(hwnd).ok())
        .map(|b| b.as_bool());
    let desktop = inventory
        .manager
        .as_ref()
        .and_then(|m| m.GetWindowDesktopId(hwnd).ok())
        .map(|g| format!("{g:?}"))
        .unwrap_or_default();
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut _ as *mut c_void,
        size_of::<u32>() as u32,
    );
    if is_cloaked_auxiliary(cloaked, current) {
        return true.into();
    }
    let path = app_path(pid);
    // Debug overlays and windows mid-construction may have no overlay styles yet.
    if is_screen_buoy_overlay(&name, &path) {
        return true.into();
    }
    let app_name = std::path::Path::new(&path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Application".into());
    inventory.windows.push(Destination {
        id: id(hwnd, pid),
        native_id: hwnd.0 as u64,
        pid,
        title: name,
        app_name,
        app_id: path,
        display_id: format!("{}", monitor.0 as usize),
        desktop_id: desktop,
        desktop_name: if current == Some(true) {
            "Current desktop".into()
        } else {
            "Other desktop".into()
        },
        current_desktop: current,
        minimized,
        hidden: false,
        bounds: Bounds {
            x: r.left as f64,
            y: r.top as f64,
            width: (r.right - r.left) as f64,
            height: (r.bottom - r.top) as f64,
        },
        icon: app_icon(hwnd, pid),
        content: None,
        desktop_target: false,
        desktop_label: None,
    });
    true.into()
}
pub fn focused_id() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0
            || pid == std::process::id()
            || hwnd == GetShellWindow()
            || has_auxiliary_style(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32)
        {
            return None;
        }
        let name = title(hwnd);
        if name.starts_with("overlay_") && is_screen_buoy_overlay(&name, &app_path(pid)) {
            return None;
        }
        Some(id(hwnd, pid))
    }
}
pub fn snapshot() -> Result<Snapshot, String> {
    unsafe {
        let mut inventory = Inventory {
            windows: vec![],
            manager: desktop_manager(),
        };
        let mut displays = vec![];
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(monitor_callback),
            LPARAM(&mut displays as *mut _ as isize),
        );
        EnumWindows(
            Some(window_callback),
            LPARAM(&mut inventory as *mut _ as isize),
        )
        .map_err(|e| e.to_string())?;
        // Read actual front-to-back order independently of enumeration or MRU.
        // Bound the traversal: windows can disappear while taking the snapshot.
        let mut z_order = std::collections::HashMap::new();
        let mut next = GetTopWindow(None).ok();
        while let Some(hwnd) = next {
            let key = hwnd.0 as u64;
            if hwnd.is_invalid() || z_order.contains_key(&key) || z_order.len() >= 10000 {
                break;
            }
            z_order.insert(key, z_order.len());
            next = GetWindow(hwnd, GW_HWNDNEXT).ok();
        }
        inventory
            .windows
            .sort_by_key(|w| z_order.get(&w.native_id).copied().unwrap_or(usize::MAX));
        let front = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(front, Some(&mut pid));
        let mut warnings = vec![];
        if inventory.manager.is_none() {
            warnings.push("Windows desktop membership is unavailable. Current-desktop filtering excludes unverified windows.".into());
        }
        Ok(Snapshot {
            desktops: desktop_inventory(),
            windows: inventory.windows,
            displays,
            current_display: format!(
                "{}",
                MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST).0 as usize
            ),
            focused_id: Some(id(front, pid)),
            warnings,
        })
    }
}
fn desktop_inventory() -> Vec<Desktop> {
    let current = winvd::get_current_desktop()
        .and_then(|d| d.get_id())
        .ok()
        .map(|id| format!("{id:?}"));
    winvd::get_desktops()
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let id = format!("{:?}", d.get_id().ok()?);
            let custom_name = d.get_name().ok().filter(|s| !s.is_empty());
            let label = custom_name.is_none().then_some(DesktopLabel {
                number: i + 1,
                full_screen: false,
            });
            let name = custom_name.unwrap_or_else(|| format!("Desktop {}", i + 1));
            Some(Desktop {
                current: current.as_ref() == Some(&id),
                id,
                name,
                display_id: String::new(),
                display_ids: Vec::new(),
                label,
            })
        })
        .collect()
}
pub fn activate_desktop(id: &str) -> Result<(), String> {
    let target = winvd::get_desktops()
        .map_err(|e| format!("Desktop enumeration failed: {e:?}"))?
        .into_iter()
        .find(|d| d.get_id().is_ok_and(|guid| format!("{guid:?}") == id))
        .ok_or("That desktop no longer exists")?;
    switch_to_desktop(target, id)
}

pub fn create_desktop(_display_id: Option<&str>) -> Result<(), String> {
    let desktop = winvd::create_desktop().map_err(|e| format!("Desktop creation failed: {e:?}"))?;
    let id = desktop
        .get_id()
        .map_err(|e| format!("Windows created the desktop but could not identify it: {e:?}"))?;
    switch_to_desktop(desktop, &format!("{id:?}"))
        .map_err(|error| format!("Windows created the desktop but could not switch to it. {error}"))
}

fn switch_to_desktop(target: winvd::Desktop, id: &str) -> Result<(), String> {
    winvd::switch_desktop(target).map_err(|e| format!("Desktop switch failed: {e:?}"))?;
    for _ in 0..40 {
        if winvd::get_current_desktop()
            .and_then(|d| d.get_id())
            .is_ok_and(|guid| format!("{guid:?}") == id)
        {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    Err("Windows did not confirm the selected desktop".into())
}

#[cfg(test)]
#[test]
fn window_filters_preserve_real_app_windows() {
    let overlay = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOPMOST.0 | WS_EX_APPWINDOW.0;
    assert!(has_auxiliary_style(overlay));
    assert!(!has_auxiliary_style(
        WS_EX_LAYERED.0 | WS_EX_TOPMOST.0 | WS_EX_APPWINDOW.0
    ));
    assert!(!has_auxiliary_style(
        WS_EX_TRANSPARENT.0 | WS_EX_APPWINDOW.0
    ));
    assert!(has_auxiliary_style(WS_EX_TOOLWINDOW.0));
    assert!(has_auxiliary_style(WS_EX_NOACTIVATE.0));
    assert!(is_screen_buoy_overlay(
        "overlay_12",
        r"D:\apps\Screen-Buoy.EXE"
    ));
    assert!(!is_screen_buoy_overlay(
        "Screen Buoy",
        r"D:\apps\screen-buoy.exe"
    ));
    assert!(!is_screen_buoy_overlay("overlay_12", r"D:\apps\other.exe"));
    assert!(!is_cloaked_auxiliary(0, None));
    assert!(!is_cloaked_auxiliary(DWM_CLOAKED_SHELL, Some(false)));
    assert!(is_cloaked_auxiliary(DWM_CLOAKED_SHELL, None));
    assert!(is_cloaked_auxiliary(DWM_CLOAKED_SHELL, Some(true)));
    assert!(is_cloaked_auxiliary(DWM_CLOAKED_APP, Some(false)));
    assert!(is_cloaked_auxiliary(
        DWM_CLOAKED_SHELL | DWM_CLOAKED_INHERITED,
        Some(false)
    ));
}

#[cfg(test)]
#[test]
#[ignore = "Creates one temporary virtual desktop in the interactive Windows session"]
fn switches_to_empty_desktop_and_returns() {
    let original = winvd::get_current_desktop().expect("read current desktop");
    let original_id = format!("{:?}", original.get_id().expect("original desktop ID"));
    let temporary = winvd::create_desktop().expect("create temporary desktop");
    let result = temporary
        .get_id()
        .map_err(|error| format!("temporary desktop ID: {error:?}"))
        .and_then(|id| {
            let temporary_id = format!("{id:?}");
            activate_desktop(&temporary_id)?;
            let listed = desktop_inventory()
                .iter()
                .any(|desktop| desktop.current && desktop.id == temporary_id);
            if !listed {
                return Err("the temporary desktop was not the current inventory entry".into());
            }
            activate_desktop(&original_id)
        });
    let cleanup = winvd::remove_desktop(temporary, original);
    cleanup.expect("remove temporary desktop");
    result.expect("switch to the empty desktop and return");
}

pub fn activate(w: &Destination) -> Result<(), String> {
    unsafe {
        let hwnd = HWND(w.native_id as *mut c_void);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if !IsWindow(Some(hwnd)).as_bool() || pid != w.pid {
            return Err("The selected window has closed.".into());
        }
        if let Some(manager) = desktop_manager() {
            if manager
                .IsWindowOnCurrentVirtualDesktop(hwnd)
                .map(|b| !b.as_bool())
                .unwrap_or(false)
            {
                let desktop =
                    winvd::get_desktop_by_window(windows58::Win32::Foundation::HWND(hwnd.0))
                        .map_err(|e| {
                            format!(
                                "Desktop switching is unavailable on this Windows version: {e:?}"
                            )
                        })?;
                winvd::switch_desktop(desktop)
                    .map_err(|e| format!("Windows could not switch to that desktop: {e:?}"))?;
                for _ in 0..30 {
                    if manager
                        .IsWindowOnCurrentVirtualDesktop(hwnd)
                        .map(|b| b.as_bool())
                        .unwrap_or(false)
                    {
                        break;
                    }
                    thread::sleep(Duration::from_millis(30));
                }
            }
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
        for attempt in 0..25 {
            if GetForegroundWindow() == hwnd {
                return Ok(());
            }
            if attempt == 3 {
                let current = GetCurrentThreadId();
                let foreground = GetWindowThreadProcessId(GetForegroundWindow(), None);
                let attached = foreground != 0
                    && foreground != current
                    && AttachThreadInput(current, foreground, true).as_bool();
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
                if attached {
                    let _ = AttachThreadInput(current, foreground, false);
                }
            }
            thread::sleep(Duration::from_millis(30));
        }
        Err("Windows did not give focus to the selected window. Elevated applications may require the same privilege level.".into())
    }
}
// Bounded WM_PRINT capture: an unresponsive application must not hang the switcher.
// Applications that don't support printing keep their title/icon placeholder.
pub fn thumbnails(windows: &[Destination]) -> HashMap<String, String> {
    windows
        .iter()
        .filter_map(|w| thumbnail(w).map(|image| (w.id.clone(), image)))
        .collect()
}
pub fn thumbnail(w: &Destination) -> Option<String> {
    unsafe {
        let hwnd = HWND(w.native_id as *mut c_void);
        let width = w.bounds.width.min(1920.) as i32;
        let height = w.bounds.height.min(1200.) as i32;
        if width <= 0 || height <= 0 {
            return None;
        }
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(dc, bitmap.into());
        let flags = PRF_CLIENT | PRF_NONCLIENT | PRF_CHILDREN | PRF_ERASEBKGND;
        let mut result = 0usize;
        let printed = SendMessageTimeoutW(
            hwnd,
            WM_PRINT,
            WPARAM(dc.0 as usize),
            LPARAM(flags as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            180,
            Some(&mut result),
        );
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB.0;
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        SelectObject(dc, previous);
        let lines = if printed.0 != 0 {
            GetDIBits(
                dc,
                bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr() as *mut c_void),
                &mut info,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        if lines == 0
            || !pixels
                .chunks_exact(4)
                .any(|p| p[0] != 0 || p[1] != 0 || p[2] != 0)
        {
            return None;
        }
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        let mut data = vec![];
        {
            let mut encoder = png::Encoder::new(&mut data, width as u32, height as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .ok()?
                .write_image_data(&pixels)
                .ok()?;
        }
        use base64::Engine;
        Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(data)
        ))
    }
}
pub fn permissions() -> PermissionStatus {
    PermissionStatus {
        required: false,
        accessibility: true,
        input_monitoring: true,
        screen_recording: true,
        keyboard_hook: crate::input::is_ready(),
        ready: crate::input::is_ready(),
        app_path: std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    }
}
pub fn request_permission(_: &str) -> Result<(), String> {
    Ok(())
}
pub fn show_panel(window: &tauri::WebviewWindow, search: bool) {
    if search {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = tauri::Emitter::emit_to(window, window.label(), "search-focus", ());
    } else if let Ok(hwnd) = window.hwnd() {
        let hwnd = HWND(hwnd.0);
        // Reused panels can move between monitors without taking focus. Raise
        // each panel in the topmost band and invalidate its WebView children.
        if let Err(error) = unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
            )
        } {
            log::warn!("Could not expose panel {}: {error}", window.label());
            return;
        }
        unsafe {
            let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
    }
}

pub fn hide_panel(window: &tauri::WebviewWindow) {
    let panel = window.clone();
    let _ = window.run_on_main_thread(move || {
        // Keep Tao's visibility state for search panels in sync. Hold panels
        // shown natively bypass that state and need a native hide.
        let _ = panel.hide();
        if let Ok(hwnd) = panel.hwnd() {
            unsafe {
                let hwnd = HWND(hwnd.0);
                if IsWindowVisible(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
        }
    });
}

use once_cell::sync::Lazy;
use std::{collections::HashMap, sync::Mutex};
static LIVE_PREVIEWS: Lazy<Mutex<HashMap<String, Vec<isize>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));
pub fn clear_previews() {
    let mut previews = LIVE_PREVIEWS.lock().unwrap();
    unregister_thumbnails(previews.drain().flat_map(|(_, handles)| handles));
}
fn unregister_thumbnails(handles: impl IntoIterator<Item = isize>) {
    for handle in handles {
        unsafe {
            let _ = DwmUnregisterThumbnail(handle);
        }
    }
}
pub fn live_preview(
    panel: &tauri::WebviewWindow,
    key: &str,
    target: &Destination,
    bounds: Option<Bounds>,
    hint_regions: &[Bounds],
    occlusions: &[Bounds],
) -> bool {
    let mut previews = LIVE_PREVIEWS.lock().unwrap();
    let mut handles = previews.remove(key).unwrap_or_default().into_iter();
    let (Some(b), Ok(destination)) = (bounds, panel.hwnd()) else {
        unregister_thumbnails(handles);
        return false;
    };
    let source = HWND(target.native_id as *mut c_void);
    let register = || unsafe { DwmRegisterThumbnail(HWND(destination.0), source).ok() };
    let Some(first) = handles.next().or_else(register) else {
        return false;
    };
    let mut reusable = std::iter::once(first).chain(handles);
    unsafe {
        let Ok(size) = DwmQueryThumbnailSourceSize(first) else {
            unregister_thumbnails(reusable);
            return false;
        };
        let scale = (b.width / size.cx.max(1) as f64).min(b.height / size.cy.max(1) as f64);
        if !scale.is_finite() || scale <= 0. {
            unregister_thumbnails(reusable);
            return false;
        }
        let width = size.cx as f64 * scale;
        let height = size.cy as f64 * scale;
        let fitted = Bounds {
            x: b.x + (b.width - width) / 2.,
            y: b.y + (b.height - height) / 2.,
            width,
            height,
        };
        let pieces = crate::panel::preview_regions(&fitted, hint_regions, occlusions);
        let mut active = Vec::with_capacity(pieces.len());
        for piece in pieces {
            let Some(handle) = reusable.next().or_else(register) else {
                continue;
            };
            let properties = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION
                    | DWM_TNP_RECTSOURCE
                    | DWM_TNP_VISIBLE
                    | DWM_TNP_OPACITY
                    | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT {
                    left: piece.x.round() as i32,
                    top: piece.y.round() as i32,
                    right: (piece.x + piece.width).round() as i32,
                    bottom: (piece.y + piece.height).round() as i32,
                },
                rcSource: RECT {
                    left: ((piece.x - fitted.x) / scale).round() as i32,
                    top: ((piece.y - fitted.y) / scale).round() as i32,
                    right: ((piece.x + piece.width - fitted.x) / scale).round() as i32,
                    bottom: ((piece.y + piece.height - fitted.y) / scale).round() as i32,
                },
                opacity: 255,
                fVisible: true.into(),
                fSourceClientAreaOnly: false.into(),
            };
            if DwmUpdateThumbnailProperties(handle, &properties).is_ok() {
                active.push(handle);
            } else {
                let _ = DwmUnregisterThumbnail(handle);
            }
        }
        unregister_thumbnails(reusable);
        if active.is_empty() {
            return false;
        }
        previews.insert(key.to_owned(), active);
    }
    true
}
