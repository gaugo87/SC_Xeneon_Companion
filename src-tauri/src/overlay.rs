//! Short-lived topmost popup. Never activates or consumes mouse/touch input.
use std::{
    cell::RefCell,
    mem::zeroed,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::{
    w,
    Win32::{
        Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};
struct Message {
    window: HWND,
    game: HWND,
    end: Instant,
    title: String,
    detail: String,
    signature: Option<u32>,
}
thread_local! {static ACTIVE:RefCell<Option<Message>>=const{RefCell::new(None)};}
unsafe fn draw(dc: HDC, mut rect: RECT, y: i32, text: &str, color: u32, height: i32) {
    let font = CreateFontW(
        -height,
        0,
        0,
        0,
        500,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        w!("Bahnschrift"),
    );
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, color);
    rect.top = y;
    rect.left += 22;
    rect.right -= 12;
    let mut line: Vec<u16> = text.encode_utf16().collect();
    DrawTextW(
        dc,
        line.as_mut_ptr(),
        line.len() as i32,
        &mut rect,
        DT_END_ELLIPSIS | DT_NOPREFIX | DT_SINGLELINE,
    );
    SelectObject(dc, old);
    DeleteObject(font);
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_TIMER => {
            let close = ACTIVE.with_borrow(|a| {
                a.as_ref().is_none_or(|m| {
                    m.window != h || m.game != GetForegroundWindow() || m.end <= Instant::now()
                })
            });
            if close {
                DestroyWindow(h);
            }
            0
        }
        WM_DESTROY => {
            ACTIVE.with_borrow_mut(|a| {
                if a.as_ref().is_some_and(|m| m.window == h) {
                    *a = None
                }
            });
            0
        }
        WM_PAINT => {
            let mut paint = zeroed();
            let dc = BeginPaint(h, &mut paint);
            let mut r = zeroed();
            GetClientRect(h, &mut r);
            ACTIVE.with_borrow(|a| {
                if let Some(m) = a.as_ref().filter(|m| m.window == h) {
                    let color = if m.signature.is_some() {
                        0xFFAFE2
                    } else {
                        0xC6EF70
                    };
                    let bg = CreateSolidBrush(0x291709);
                    FillRect(dc, &r, bg);
                    DeleteObject(bg);
                    let bar = CreateSolidBrush(color);
                    let mut edge = r;
                    edge.right = 4;
                    FillRect(dc, &edge, bar);
                    DeleteObject(bar);
                    draw(dc, r, 10, &m.title, color, 23);
                    if let Some(rs) = m.signature {
                        draw(dc, r, 40, &format!("RS {rs}"), 0xF9E4C6, 17);
                        if !m.detail.is_empty() {
                            draw(dc, r, 63, &m.detail, 0xFFD49D, 18);
                        }
                    } else if !m.detail.is_empty() {
                        draw(dc, r, 40, &m.detail, 0xF9E4C6, 18);
                    }
                }
            });
            EndPaint(h, &paint);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}
unsafe fn popup(
    game: crate::windows_host::Game,
    title: String,
    detail: String,
    signature: Option<u32>,
    pos: [f64; 2],
) -> bool {
    let Ok((target, rect)) = crate::scanner::game_window(&game) else {
        return false;
    };
    let mut point = POINT { x: 0, y: 0 };
    if ClientToScreen(target, &mut point) == 0 {
        return false;
    }
    let instance = GetModuleHandleW(std::ptr::null());
    let class = w!("SCFC_RefineryNotice");
    let def = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance,
        lpszClassName: class,
        ..zeroed()
    };
    if RegisterClassW(&def) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return false;
    }
    let width = 420.min(rect.right - 24);
    let height = if signature.is_some() && !detail.is_empty() {
        94
    } else {
        74
    };
    if width < 180 || rect.bottom < height + 24 {
        return false;
    }
    let x = point.x + 12 + ((rect.right - width - 24) as f64 * pos[0].clamp(0., 1.)) as i32;
    let y = point.y + 12 + ((rect.bottom - height - 24) as f64 * pos[1].clamp(0., 1.)) as i32;
    // Keep an unchanged rock visible without destroying and recreating its window.
    // If the webview stops sending confirmations the native timer still clears it.
    if signature.is_some()
        && ACTIVE.with_borrow_mut(|a| {
            let Some(m) = a.as_mut() else { return false };
            if m.game != target
                || m.signature != signature
                || m.title != title
                || m.detail != detail
            {
                return false;
            }
            m.end = Instant::now() + Duration::from_secs(3);
            true
        })
    {
        return true;
    }
    let previous = ACTIVE.with_borrow(|a| a.as_ref().map(|m| m.window));
    if let Some(old) = previous {
        DestroyWindow(old);
    }
    let h = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class,
        w!(""),
        WS_POPUP,
        x,
        y,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        std::ptr::null(),
    );
    if h.is_null() {
        return false;
    }
    ACTIVE.set(Some(Message {
        window: h,
        game: target,
        end: Instant::now() + Duration::from_secs(if signature.is_some() { 3 } else { 5 }),
        title,
        detail,
        signature,
    }));
    if SetLayeredWindowAttributes(h, 0, 238, LWA_ALPHA) == 0 || SetTimer(h, 1, 120, None) == 0 {
        DestroyWindow(h);
        return false;
    }
    ShowWindow(h, SW_SHOWNOACTIVATE);
    true
}
#[tauri::command]
pub fn dismiss_alert(window: tauri::WebviewWindow) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err("Wrong window");
    }
    window
        .run_on_main_thread(|| {
            let handle = ACTIVE.with_borrow(|a| a.as_ref().map(|m| m.window));
            if let Some(h) = handle {
                unsafe {
                    DestroyWindow(h);
                }
            }
        })
        .map_err(|_| "Overlay unavailable")
}
#[tauri::command]
pub async fn show_alert(
    window: tauri::WebviewWindow,
    title: String,
    detail: String,
    signature: Option<u32>,
    pos: [f64; 2],
) -> Result<(), &'static str> {
    if window.label() != "main"
        || title.len() > 300
        || detail.len() > 300
        || title.chars().chain(detail.chars()).any(char::is_control)
    {
        return Err("Invalid notice");
    }
    let (game, _) = crate::live::scan_context(signature.is_some()).ok_or("No game")?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let _ = tx.send(unsafe { popup(game, title, detail, signature, pos) });
        })
        .map_err(|_| "Overlay unavailable")?;
    if rx.await.unwrap_or(false) {
        Ok(())
    } else {
        Err("Overlay unavailable")
    }
}
