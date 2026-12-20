//! The touch surface is a separate, owned, non-activating native popup.
//! WebView2 never receives a native focus event from a panel tap.
use std::{
    cell::Cell,
    mem::zeroed,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};
use tauri::{Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows_sys::Win32::UI::Input::{GetCurrentInputMessageSource, IMDT_PEN, IMDT_TOUCH};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::{GetStockObject, BLACK_BRUSH},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};
const TRAY: u32 = WM_APP + 0x53;
const UPDATE: u32 = WM_APP + 0x54;
const QUIT: u32 = WM_APP + 0x55;
const RESTORE: u32 = WM_APP + 0x56;
const BUILT: u32 = WM_APP + 0x57;
const RELEASED: u32 = WM_APP + 0x58;
fn wide(dst: &mut [u16], s: &str) {
    let n = dst.len() - 1;
    for (d, c) in dst.iter_mut().take(n).zip(s.encode_utf16()) {
        *d = c
    }
}
unsafe fn tray(h: HWND, action: u32, channel: usize) -> bool {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = std::mem::size_of_val(&d) as u32;
    d.hWnd = h;
    d.uID = 1;
    if action == NIM_ADD {
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = TRAY;
        d.hIcon = LoadIconW(GetModuleHandleW(null_mut()), 32512usize as _);
        if d.hIcon.is_null() {
            d.hIcon = LoadIconW(null_mut(), IDI_APPLICATION)
        }
        wide(&mut d.szTip, "SC Xeneon Companion");
    } else if action == NIM_MODIFY {
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_INFO;
        wide(&mut d.szInfoTitle, "SC Xeneon Companion");
        let msg = if channel == 3 {
            let Some(v) = crate::updates::available_version() else {
                return false;
            };
            match crate::startup::locale() {
                "fr" => format!("Version {v} disponible. Clique pour ouvrir les mises à jour."),
                "de" => format!("Version {v} verfügbar. Klicken, um Updates zu öffnen."),
                "es" => format!("Versión {v} disponible. Haz clic para ver las actualizaciones."),
                "zh-CN" => format!("发现新版本 {v}。点击查看更新。"),
                _ => format!("Version {v} is available. Click to open Updates."),
            }
        } else {
            let name = if channel == 1 { "LIVE" } else { "PTU" };
            match crate::startup::locale() {
                "fr" => format!("Mise à jour du jeu détectée. Actualise le catalogue {name}."),
                "de" => format!("Spielupdate erkannt. Katalog {name} aktualisieren."),
                "es" => format!("Nueva versión del juego. Actualiza el catálogo {name}."),
                "zh-CN" => format!("检测到游戏更新，请更新 {name} 目录。"),
                _ => format!("Game update detected. Update the {name} catalogue."),
            }
        };
        wide(&mut d.szInfo, &msg);
    }
    Shell_NotifyIconW(action, &d) != 0
}
pub fn release_changed() {
    if let Some(app) = APP.get() {
        let event = "window.dispatchEvent(new Event('companion-release'))";
        for label in ["main", "settings"] {
            if let Some(window) = app.get_webview_window(label) {
                let _ = window.eval(event);
            }
        }
    }
}
pub fn notify_update(id: usize) {
    post(UPDATE, id);
}
pub fn quit_existing() {
    unsafe {
        let h = FindWindowW(w!("SCFlightCompanionTouch"), TOUCH_TITLE);
        if !h.is_null() {
            PostMessageW(h, QUIT, 0, 0);
        }
    }
}
unsafe fn tray_menu(h: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let (open, quit) = match crate::startup::locale() {
        "fr" => (w!("Ouvrir"), w!("Quitter")),
        "de" => (w!("Öffnen"), w!("Beenden")),
        "es" => (w!("Abrir"), w!("Salir")),
        "zh-CN" => (w!("打开"), w!("退出")),
        _ => (w!("Open"), w!("Quit")),
    };
    AppendMenuW(menu, MF_STRING, 1, open);
    AppendMenuW(menu, MF_STRING, 2, quit);
    let mut point = zeroed();
    GetCursorPos(&mut point);
    SetForegroundWindow(h);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        h,
        null_mut(),
    );
    DestroyMenu(menu);
    PostMessageW(h, WM_NULL, 0, 0);
    if command == 1 {
        crate::startup::restore_panel()
    } else if command == 2 {
        PostMessageW(h, QUIT, 0, 0);
    }
}
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
static HOST: OnceLock<usize> = OnceLock::new();
static PAGE_READY: AtomicBool = AtomicBool::new(false);
const PRESENT: u32 = WM_APP + 0x52;
const TOUCH_TITLE: windows_sys::core::PCWSTR = w!("SC Xeneon Companion Touch");

fn panel() -> Option<WebviewWindow> {
    APP.get()?.get_webview_window("main")
}
fn post(message: u32, param: usize) {
    if let Some(&handle) = HOST.get() {
        unsafe {
            PostMessageW(handle as HWND, message, param, 0);
        }
    }
}
pub fn visibility(show: bool) {
    post(PRESENT, show as usize);
}
pub fn destroyed() {
    PAGE_READY.store(false, Ordering::Release);
    post(RELEASED, 0);
}
pub fn ready() -> bool {
    PAGE_READY.load(Ordering::Acquire)
}
// Opening a second copy from a shortcut restores the existing panel.
pub fn restore_existing() {
    unsafe {
        let surface = FindWindowW(w!("SCFlightCompanionTouch"), TOUCH_TITLE);
        if !surface.is_null() {
            PostMessageW(surface, RESTORE, 0, 0);
        }
    }
}

unsafe fn sync_surface(owner: HWND, surface: HWND) {
    if IsIconic(owner) != 0 || IsWindowVisible(owner) == 0 {
        ShowWindow(surface, SW_HIDE);
        return;
    }
    let mut r: RECT = zeroed();
    if GetWindowRect(owner, &mut r) != 0 {
        let z = if GetWindowLongPtrW(owner, GWL_EXSTYLE) & WS_EX_TOPMOST as isize != 0 {
            HWND_TOPMOST
        } else {
            HWND_TOP
        };
        SetWindowPos(
            surface,
            z,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}
// Both the WebView owner and its transparent input window are passive. The
// settings window and tray menu deliberately keep normal Windows behaviour.
fn activation_reply(message: u32) -> Option<LRESULT> {
    match message {
        WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as _),
        WM_POINTERACTIVATE => Some(PA_NOACTIVATE as _),
        _ => None,
    }
}

fn promoted_mouse(extra: u32, device: i32) -> bool {
    extra & 0xffffff00 == 0xff515700 || matches!(device, IMDT_TOUCH | IMDT_PEN)
}

unsafe fn from_contact() -> bool {
    let mut source = zeroed();
    GetCurrentInputMessageSource(&mut source);
    promoted_mouse(GetMessageExtraInfo() as u32, source.deviceType)
}

fn may_set_arrow(contact: bool, game_foreground: Option<bool>) -> bool {
    !contact && game_foreground == Some(false)
}

unsafe fn passive_cursor(lp: LPARAM) -> bool {
    // WM_SETCURSOR can be sent before the touch metadata is available. While
    // SC owns the foreground, preserve its pointer, including a hidden one.
    lp as u16 as u32 == HTCLIENT && !may_set_arrow(from_contact(), crate::live::game_foreground())
}

unsafe extern "system" fn owner_proc(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    if let Some(reply) = activation_reply(msg) {
        return reply;
    }
    if msg == WM_SETCURSOR && passive_cursor(lp) {
        return 1;
    }
    if msg == WM_CLOSE {
        visibility(false);
        return 0;
    }
    let result = windows_sys::Win32::UI::Shell::DefSubclassProc(h, msg, wp, lp);
    if msg == WM_SIZE || msg == WM_SHOWWINDOW {
        sync_surface(h, data as HWND)
    }
    result
}

unsafe fn present(surface: HWND, show: bool) {
    let owner = GetWindow(surface, GW_OWNER);
    if owner.is_null() {
        return;
    }
    if !show {
        if let Some(window) = panel() {
            let _ = window.eval("window.cancelPanelPress?.()");
        }
        ShowWindow(surface, SW_HIDE);
    }
    ShowWindow(owner, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
    sync_surface(owner, surface)
}

// While flying or walking, SC confines the mouse to its own monitor. In
// menus the cursor is free again. Never change the clip or the game's focus.
fn mouse_away_from_panel(clip: &RECT, panel: &RECT) -> bool {
    clip.left < clip.right
        && clip.top < clip.bottom
        && panel.left < panel.right
        && panel.top < panel.bottom
        && (clip.right <= panel.left
            || clip.left >= panel.right
            || clip.bottom <= panel.top
            || clip.top >= panel.bottom)
}

unsafe fn protect_touch_cursor(h: HWND) {
    if h.is_null() || crate::live::game_foreground() != Some(true) {
        return;
    }
    let mut clip = zeroed();
    let mut panel = zeroed();
    if GetClipCursor(&mut clip) == 0
        || GetWindowRect(h, &mut panel) == 0
        || !mouse_away_from_panel(&clip, &panel)
    {
        return;
    }
    // A NULL cursor can fall back to the Windows arrow at the next physical
    // mouse movement. Give this input window its own transparent shape.
    let mut cursor = GetWindowLongPtrW(h, GWLP_USERDATA) as HCURSOR;
    if cursor.is_null() {
        let and_mask = [u16::MAX; 64];
        let xor_mask = [0u16; 64];
        cursor = CreateCursor(
            GetModuleHandleW(null_mut()),
            0,
            0,
            32,
            32,
            and_mask.as_ptr().cast(),
            xor_mask.as_ptr().cast(),
        );
        if cursor.is_null() {
            return;
        }
        SetWindowLongPtrW(h, GWLP_USERDATA, cursor as isize);
    }
    SetCursor(cursor);
}

unsafe extern "system" fn input(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if let Some(reply) = activation_reply(msg) {
        return reply;
    }
    if matches!(
        msg,
        WM_POINTERENTER | WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERLEAVE
    ) {
        protect_touch_cursor(h);
    }
    let cancelled = matches!(msg, WM_POINTERUP | WM_POINTERUPDATE)
        && ((wp >> 16) as u32 & POINTER_MESSAGE_FLAG_CANCELED) != 0;
    if cancelled
        || matches!(
            msg,
            WM_CANCELMODE | WM_POINTERCAPTURECHANGED | WM_CAPTURECHANGED
        )
    {
        if let Some(window) = panel() {
            let _ = window.eval("window.cancelPanelPress?.()");
        }
        return 0;
    }
    match msg {
        WM_NCDESTROY => {
            let cursor = SetWindowLongPtrW(h, GWLP_USERDATA, 0) as HCURSOR;
            if !cursor.is_null() {
                if GetCursor() == cursor {
                    SetCursor(null_mut());
                }
                DestroyCursor(cursor);
            }
            DefWindowProcW(h, msg, wp, lp)
        }
        WM_SETCURSOR if lp as u16 as u32 == HTCLIENT => {
            if passive_cursor(lp) {
                protect_touch_cursor(h);
            } else {
                SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            }
            1
        }
        // Keep the entire contact stream on this surface. Passing just the
        // enter/leave messages to DefWindowProc can generate mouse events.
        WM_POINTERENTER | WM_POINTERLEAVE | WM_POINTERHWHEEL => 0,
        WM_POINTERDOWN | WM_POINTERUP | WM_POINTERUPDATE | WM_POINTERWHEEL | WM_LBUTTONDOWN
        | WM_LBUTTONUP | WM_MOUSEMOVE | WM_MOUSEWHEEL => {
            let pointer = matches!(
                msg,
                WM_POINTERDOWN | WM_POINTERUP | WM_POINTERUPDATE | WM_POINTERWHEEL
            );
            let wheel = matches!(msg, WM_MOUSEWHEEL | WM_POINTERWHEEL);
            // Do not feed hover events or a second mouse stream promoted from touch.
            if (msg == WM_MOUSEMOVE && wp & 1 == 0)
                || (msg == WM_POINTERUPDATE
                    && (wp >> 16) as u32 & POINTER_MESSAGE_FLAG_INCONTACT == 0)
                || (!pointer && from_contact())
            {
                return 0;
            }
            let id = if pointer { wp & 0xffff } else { 0 };
            let mut r: RECT = zeroed();
            GetWindowRect(h, &mut r);
            let screen = pointer || wheel;
            let x = (lp as i16 as i32) - if screen { r.left } else { 0 };
            let y = ((lp >> 16) as i16 as i32) - if screen { r.top } else { 0 };
            let (width, height) = (r.right - r.left, r.bottom - r.top);
            if width > 0 && height > 0 {
                if let Some(window) = panel() {
                    let event = if wheel {
                        let delta = (wp >> 16) as i16;
                        format!("panelWheel?.({delta},")
                    } else if matches!(msg, WM_MOUSEMOVE | WM_POINTERUPDATE) {
                        format!("panelMove?.({id},")
                    } else {
                        let down = matches!(msg, WM_LBUTTONDOWN | WM_POINTERDOWN);
                        format!("panelTap?.({id},{down},")
                    };
                    let _ = window.eval(format!("window.{event}{x}/{width},{y}/{height})"));
                }
            }
            0
        }
        WM_CLOSE => {
            visibility(false);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

// This hidden top-level window survives all WebView2 lifetimes. Keep the
// original class and title for shortcut activation and older installers.
unsafe extern "system" fn host_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        RESTORE => {
            crate::startup::restore_panel();
            0
        }
        PRESENT | BUILT | RELEASED => {
            transition(msg, wp);
            0
        }
        WM_CLOSE => {
            visibility(false);
            0
        }
        WM_DESTROY => {
            tray(h, NIM_DELETE, 0);
            DefWindowProcW(h, msg, wp, lp)
        }
        UPDATE => {
            tray(h, NIM_MODIFY, wp);
            0
        }
        TRAY => {
            match lp as u32 {
                WM_LBUTTONUP => crate::startup::restore_panel(),
                WM_RBUTTONUP => tray_menu(h),
                NIN_BALLOONUSERCLICK => {
                    if let Some(app) = APP.get().cloned() {
                        tauri::async_runtime::spawn(async move {
                            let _ = open_settings(app, crate::Channel::Live, true).await;
                        });
                    }
                }
                _ => {}
            }
            0
        }
        m if m >= 0xc000 && m == RegisterWindowMessageW(w!("TaskbarCreated")) => {
            tray(h, NIM_ADD, 0);
            0
        }
        QUIT => {
            tray(h, NIM_DELETE, 0);
            if let Some(app) = APP.get() {
                app.exit(0)
            }
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
pub fn create(app: &tauri::App, autostart: bool) -> Result<(), Box<dyn std::error::Error>> {
    let minimized = crate::startup::initial_minimized(autostart);
    APP.set(app.handle().clone())
        .map_err(|_| "Host already exists")?;
    unsafe {
        let handle = GetModuleHandleW(null_mut());
        let class = w!("SCFlightCompanionTouch");
        let host_class = WNDCLASSW {
            lpfnWndProc: Some(host_proc),
            hInstance: handle,
            lpszClassName: class,
            ..zeroed()
        };
        let input_class = WNDCLASSW {
            lpfnWndProc: Some(input),
            hInstance: handle,
            lpszClassName: w!("SCFlightCompanionInput"),
            hCursor: null_mut(),
            hbrBackground: GetStockObject(BLACK_BRUSH).cast(),
            ..zeroed()
        };
        if RegisterClassW(&host_class) == 0 || RegisterClassW(&input_class) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let host = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            TOUCH_TITLE,
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            handle,
            null_mut(),
        );
        if host.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        HOST.set(host as usize).map_err(|_| "Host already exists")?;
        if !tray(host, NIM_ADD, 0) || !minimized {
            visibility(true);
        }
    }
    Ok(())
}

// All transitions run on the native message thread. Windows creates and
// destroys webviews asynchronously. A new request changes only the desired
// state until the previous transition completes and frees the "main" label.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Sleeping,
    Opening,
    Visible(usize),
    Closing,
}
thread_local! {
    static PHASE: Cell<Phase> = const { Cell::new(Phase::Sleeping) };
    static WANTED: Cell<bool> = const { Cell::new(false) };
}
fn transition(msg: u32, param: usize) {
    match msg {
        PRESENT => WANTED.set(param != 0),
        RELEASED => {
            // Only a wake requested during our own shutdown can reopen it.
            if PHASE.replace(Phase::Sleeping) != Phase::Closing {
                WANTED.set(false);
            }
        }
        BUILT => {
            if PHASE.get() != Phase::Opening {
                return;
            }
            if param == 0 {
                PHASE.set(Phase::Sleeping);
                WANTED.set(false);
                display_error();
                return;
            }
            if WANTED.get() {
                if let Ok(surface) = attach() {
                    PHASE.set(Phase::Visible(surface));
                } else {
                    WANTED.set(false);
                    close_view();
                    display_error();
                    return;
                }
            } else {
                close_view();
                return;
            }
        }
        _ => return,
    }
    match (PHASE.get(), WANTED.get()) {
        (Phase::Sleeping, true) => {
            PHASE.set(Phase::Opening);
            tauri::async_runtime::spawn_blocking(|| {
                post(BUILT, build_panel().is_ok() as usize);
            });
        }
        (Phase::Visible(surface), show) => {
            unsafe {
                present(surface as HWND, show);
            }
            if !show {
                close_view()
            }
        }
        _ => {}
    }
}
fn display_error() {
    unsafe {
        MessageBoxW(
            null_mut(),
            if crate::startup::locale() == "fr" {
                w!("Impossible d’ouvrir le tableau de bord. Réessaie depuis la zone de notification.")
            } else {
                w!("Could not open the dashboard. Try again from the system tray.")
            },
            w!("SC Xeneon Companion"),
            MB_OK | MB_ICONERROR,
        );
    }
}
fn close_view() {
    PHASE.set(Phase::Closing);
    PAGE_READY.store(false, Ordering::Release);
    if panel().is_none_or(|window| window.destroy().is_err()) {
        PHASE.set(Phase::Sleeping);
    }
}
fn build_panel() -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(
        APP.get().unwrap(),
        "main",
        WebviewUrl::App("index.html".into()),
    )
    .title("SC Xeneon Companion")
    .visible(false)
    .focused(false)
    .focusable(false)
    .decorations(false)
    .resizable(false)
    .shadow(false)
    .skip_taskbar(false)
    .devtools(false)
    .background_color(tauri::window::Color(4, 13, 22, 255))
    .on_page_load(|_, payload| {
        PAGE_READY.store(
            matches!(payload.event(), tauri::webview::PageLoadEvent::Finished),
            Ordering::Release,
        )
    })
    .build()
}
fn attach() -> Result<usize, Box<dyn std::error::Error>> {
    let win = panel().ok_or("Panel unavailable")?;
    let app = win.app_handle();
    let primary = app.primary_monitor()?.ok_or("No primary monitor")?;
    let secondary = app.available_monitors()?.into_iter().find(|m| {
        m.size().width == 2560 && m.size().height == 720 && m.position() != primary.position()
    });
    let (left, top, width, height, z) = if let Some(m) = secondary {
        (m.position().x, m.position().y, 2560, 720, HWND_TOPMOST)
    } else {
        let w = (primary.size().width as i32 - 60).clamp(320, 1920);
        let h = w * 720 / 2560;
        (
            primary.position().x + (primary.size().width as i32 - w) / 2,
            primary.position().y + 50,
            w,
            h,
            HWND_TOP,
        )
    };
    let owner = win.hwnd()?.0 as HWND;
    unsafe {
        let handle = GetModuleHandleW(null_mut());
        let style = GetWindowLongPtrW(owner, GWL_EXSTYLE);
        SetWindowLongPtrW(
            owner,
            GWL_EXSTYLE,
            style | WS_EX_NOACTIVATE as isize | WS_EX_APPWINDOW as isize,
        );
        let surface = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("SCFlightCompanionInput"),
            TOUCH_TITLE,
            WS_POPUP,
            left,
            top,
            width,
            height,
            owner,
            null_mut(),
            handle,
            null_mut(),
        );
        if surface.is_null() || SetLayeredWindowAttributes(surface, 0, 1, LWA_ALPHA) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        if SetWindowPos(owner, z, left, top, width, height, SWP_NOACTIVATE) == 0
            || windows_sys::Win32::UI::Shell::SetWindowSubclass(
                owner,
                Some(owner_proc),
                1,
                surface as usize,
            ) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(surface as usize)
    }
}
#[tauri::command]
pub async fn settings(
    app: tauri::AppHandle,
    channel: crate::catalog::Channel,
) -> Result<(), &'static str> {
    open_settings(app, channel, false).await
}
async fn open_settings(
    app: tauri::AppHandle,
    channel: crate::catalog::Channel,
    updates: bool,
) -> Result<(), &'static str> {
    if let Some(w) = app.get_webview_window("settings") {
        if updates {
            let _ = w.eval("window.dispatchEvent(new Event('open-updates'))");
        }
        let _ = w.set_focus();
        return Ok(());
    }
    let page = if updates { "-updates" } else { "" };
    let w = WebviewWindowBuilder::new(
        &app,
        "settings",
        WebviewUrl::App(format!("index.html#{}{page}", channel.name()).into()),
    )
    .title(crate::startup::settings_title())
    .inner_size(570., 646.)
    .resizable(false)
    .devtools(false)
    .background_color(tauri::window::Color(4, 13, 22, 255))
    .build()
    .map_err(|_| "Unable to open settings")?;
    if let Ok(Some(m)) = app.primary_monitor() {
        if let Ok(size) = w.outer_size() {
            let _ = w.set_position(tauri::PhysicalPosition::new(
                m.position().x + (m.size().width as i32 - size.width as i32) / 2,
                m.position().y + (m.size().height as i32 - size.height as i32) / 2,
            ));
        }
    }
    let _ = w.set_focus();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::{IMDT_MOUSE, IMDT_UNAVAILABLE};

    #[test]
    fn duplicate_wakes_and_hides_are_coalesced_while_opening() {
        PHASE.set(Phase::Opening);
        for requested in [true, true, false, true, false] {
            transition(PRESENT, requested as usize);
            assert_eq!(PHASE.get(), Phase::Opening);
            assert_eq!(WANTED.get(), requested);
        }
        // The build completed after a hide. No surface should be attached.
        transition(BUILT, 1);
        assert_eq!(PHASE.get(), Phase::Sleeping);
        assert!(!ready());
    }

    #[test]
    fn wait_for_destruction_before_reusing_the_main_window_label() {
        PHASE.set(Phase::Closing);
        transition(PRESENT, 1);
        assert_eq!(PHASE.get(), Phase::Closing);
        assert!(WANTED.get());
        transition(PRESENT, 0);
        transition(RELEASED, 0);
        assert_eq!(PHASE.get(), Phase::Sleeping);
        assert!(!WANTED.get());
        transition(PRESENT, 0);
        assert_eq!(PHASE.get(), Phase::Sleeping);
    }

    #[test]
    fn cursor_protection_requires_a_separate_confined_mouse_area() {
        let panel = RECT {
            left: 200,
            top: 1080,
            right: 2760,
            bottom: 1800,
        };
        let game = RECT {
            left: 0,
            top: 0,
            right: 3440,
            bottom: 1080,
        };
        assert!(mouse_away_from_panel(&game, &panel));
        assert!(mouse_away_from_panel(
            &game,
            &RECT {
                left: -2560,
                right: 0,
                top: 10,
                bottom: 730
            }
        ));
        // Menu, normal desktop, single screen, invalid clip and partial overlap.
        assert!(!mouse_away_from_panel(
            &RECT {
                bottom: 1800,
                ..game
            },
            &panel
        ));
        assert!(!mouse_away_from_panel(&game, &game));
        assert!(!mouse_away_from_panel(&RECT::default(), &panel));
        assert!(!mouse_away_from_panel(&game, &RECT { top: 1079, ..panel }));
    }

    #[test]
    fn panel_does_not_force_arrow_over_the_game() {
        for focus in [Some(true), None, Some(false)] {
            assert!(!may_set_arrow(true, focus));
        }
        // A sent WM_SETCURSOR may have no device information.
        assert!(!may_set_arrow(false, Some(true)));
        assert!(!may_set_arrow(false, None));
        assert!(may_set_arrow(false, Some(false)));
    }

    #[test]
    fn distinguish_real_mouse_from_promoted_contact() {
        assert!(promoted_mouse(0xff515780, IMDT_UNAVAILABLE));
        assert!(promoted_mouse(0xff515700, IMDT_MOUSE));
        assert!(promoted_mouse(0, IMDT_TOUCH));
        assert!(promoted_mouse(0, IMDT_PEN));
        assert!(!promoted_mouse(0, IMDT_MOUSE));
        assert!(!promoted_mouse(0, IMDT_UNAVAILABLE));
    }

    #[test]
    fn panel_refuses_activation_for_both_input_streams() {
        assert_eq!(
            activation_reply(WM_POINTERACTIVATE),
            Some(PA_NOACTIVATE as _)
        );
        assert_eq!(activation_reply(WM_MOUSEACTIVATE), Some(MA_NOACTIVATE as _));
        assert_eq!(activation_reply(WM_ACTIVATE), None);
        // Dispatch locally without creating a foreground window or touching the game.
        unsafe {
            for msg in [WM_POINTERACTIVATE, WM_MOUSEACTIVATE] {
                let reply = activation_reply(msg).unwrap();
                assert_eq!(input(null_mut(), msg, 0, 0), reply);
                assert_eq!(owner_proc(null_mut(), msg, 0, 0, 0, 0), reply);
            }
            for msg in [WM_POINTERENTER, WM_POINTERLEAVE, WM_POINTERHWHEEL] {
                assert_eq!(input(null_mut(), msg, 0, 0), 0);
            }
        }
    }
}
