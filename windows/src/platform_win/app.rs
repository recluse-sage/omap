//! Win32 window, event loop, and UI state for Omap.
//!
//! Omap draws its whole interface into one top-level window: a single
//! `App` value lives behind `GWLP_USERDATA`, receives every window message,
//! and hands the rendering off to `paint.rs`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, InvalidateRect, ScreenToClient, UpdateWindow, HBRUSH, HDC, PAINTSTRUCT,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi,
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE,
    VK_F1, VK_F5, VK_HOME, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW, GetWindowLongPtrW, KillTimer,
    LoadCursorW, LoadIconW,
    MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW, TrackPopupMenu, TranslateMessage,
    CREATESTRUCTW, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HCURSOR, HICON, HTCLIENT, IDC_ARROW, IDC_HAND,
    IDI_APPLICATION, LR_DEFAULTCOLOR, MB_ICONERROR, MB_OK, MF_STRING, MINMAXINFO, MSG, SM_CXICON, SM_CXSCREEN,
    SM_CXSMICON, SM_CYSCREEN, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
    WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN,
    WM_CHAR, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE,
    WM_NCDESTROY, WM_NULL, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSEXW,
    WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW,
};

use crate::core::format::{format_count, format_duration_ms, format_size};
use crate::core::fs::FileSystem;
use crate::core::model::{NodeId, ScanTree};
use crate::core::scan::{ScanOutcome, ScanStats};
use crate::core::view::{build_rows, sort_rows, Row, SortColumn, SortDir, SortState};
use crate::platform_win::fs_win::WinFs;
use crate::platform_win::paint::{
    self, compute_layout, compute_tiles, px, rect_contains, rect_h, rect_w, tree_chevron_zone, BtnId, Fonts, Hover,
    Layout, LayoutInput, NavState, PaintState, Palette, Phase, TreeRow,
};
use crate::platform_win::{shell, theme};

const WINDOW_CLASS: PCWSTR = w!("OmapMainWindow");
const TIMER_SCAN: usize = 1;
/// `WM_MOUSELEAVE` (0x02A3) is not exposed by the windows-rs metadata.
const WM_MOUSELEAVE: u32 = 0x02A3;
const MIN_WINDOW_W: f64 = 760.0;
const MIN_WINDOW_H: f64 = 520.0;
const INITIAL_WINDOW_W: f64 = 1060.0;
const INITIAL_WINDOW_H: f64 = 720.0;
/// Opened by the Support heart button and the F1 shortcut.
const SUPPORT_URL: &str = "https://omap.selimabdulsalam.com/#support";
const CMD_REVEAL: u32 = 1;
const CMD_RECYCLE: u32 = 2;
const MAX_TREE_ROWS: usize = 100_000;

/// Embedded application icon (16..256 px PNG-compressed entries).
const ICON_BYTES: &[u8] = include_bytes!("../../assets/omap.ico");

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Open the Omap window and run the message loop until it closes.
pub fn run() {
    unsafe {
        // Per-monitor V2 DPI awareness; ignore failure (older Windows builds).
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // The shell integration (folder picker, Recycle Bin, URL open) uses COM.
    let com_initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
    let result = unsafe { run_app() };
    if com_initialized {
        unsafe { CoUninitialize() };
    }
    if let Err(err) = result {
        let text = HSTRING::from(format!("Omap couldn't start.\n\n{}", err));
        unsafe {
            let _ = MessageBoxW(None, &text, w!("Omap"), MB_OK | MB_ICONERROR);
        }
    }
}

unsafe fn run_app() -> Result<(), String> {
    let hmodule = GetModuleHandleW(None).map_err(|e| format!("{e}"))?;
    let hinstance = HINSTANCE(hmodule.0);
    let arrow = LoadCursorW(None, IDC_ARROW).map_err(|e| format!("{e}"))?;
    let hand = LoadCursorW(None, IDC_HAND).unwrap_or(arrow);

    let sys_dpi = {
        let d = GetDpiForSystem();
        if d == 0 {
            96
        } else {
            d
        }
    };

    // Window icons: our embedded .ico when possible, the stock application
    // icon as a fallback. Only icons we created are destroyed on exit.
    let mut owned_icons: Vec<HICON> = Vec::new();
    let big_sz = GetSystemMetricsForDpi(SM_CXICON, sys_dpi).max(32);
    let small_sz = GetSystemMetricsForDpi(SM_CXSMICON, sys_dpi).max(16);
    let icon_big = match icon_from_ico(ICON_BYTES, big_sz) {
        Some(icon) => {
            owned_icons.push(icon);
            icon
        }
        None => LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
    };
    let icon_small = match icon_from_ico(ICON_BYTES, small_sz) {
        Some(icon) => {
            owned_icons.push(icon);
            icon
        }
        None => icon_big,
    };

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: icon_big,
        hCursor: arrow,
        hbrBackground: HBRUSH::default(),
        lpszMenuName: PCWSTR::null(),
        lpszClassName: WINDOW_CLASS,
        hIconSm: icon_small,
    };
    if RegisterClassExW(&wc) == 0 {
        return Err("couldn't register the window class".to_string());
    }

    // Initial geometry: ~1060x720 logical pixels, clamped to the work area
    // and centered on the primary monitor.
    let mut work = RECT::default();
    let have_work = SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        Some(&mut work as *mut RECT as *mut core::ffi::c_void),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    )
    .is_ok()
        && work.right > work.left
        && work.bottom > work.top;
    if !have_work {
        let sw = GetSystemMetricsForDpi(SM_CXSCREEN, sys_dpi).max(1);
        let sh = GetSystemMetricsForDpi(SM_CYSCREEN, sys_dpi).max(1);
        work = RECT { left: 0, top: 0, right: sw, bottom: sh };
    }
    let work_w = (work.right - work.left).max(1);
    let work_h = (work.bottom - work.top).max(1);
    let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
    let ex_style = WINDOW_EX_STYLE(0);
    let want_w = px(sys_dpi, INITIAL_WINDOW_W)
        .min(work_w - px(sys_dpi, 32.0))
        .max(px(sys_dpi, MIN_WINDOW_W).min(work_w));
    let want_h = px(sys_dpi, INITIAL_WINDOW_H)
        .min(work_h - px(sys_dpi, 32.0))
        .max(px(sys_dpi, MIN_WINDOW_H).min(work_h));
    let mut frame = RECT { left: 0, top: 0, right: want_w.max(1), bottom: want_h.max(1) };
    let _ = AdjustWindowRectExForDpi(&mut frame, style, false, ex_style, sys_dpi);
    let mut outer_w = (frame.right - frame.left).max(1);
    let mut outer_h = (frame.bottom - frame.top).max(1);
    // Keep the frame (title bar and borders included) inside the work area.
    if outer_w > work_w || outer_h > work_h {
        let cw = (want_w - (outer_w - work_w).max(0)).max(px(sys_dpi, 560.0).min(want_w)).max(1);
        let ch = (want_h - (outer_h - work_h).max(0)).max(px(sys_dpi, 400.0).min(want_h)).max(1);
        let mut fitted = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let _ = AdjustWindowRectExForDpi(&mut fitted, style, false, ex_style, sys_dpi);
        outer_w = (fitted.right - fitted.left).max(1);
        outer_h = (fitted.bottom - fitted.top).max(1);
    }
    let x = work.left + ((work_w - outer_w) / 2).max(0);
    let y = work.top + ((work_h - outer_h) / 2).max(0);

    let dark = theme::is_dark_mode();
    let drive_label = shell::system_drive().map(|p| drive_display_label(&p));
    let app = App::new(sys_dpi, dark, arrow, hand, owned_icons, drive_label);
    let app_ptr = Box::into_raw(app);

    let hwnd = match CreateWindowExW(
        ex_style,
        WINDOW_CLASS,
        w!("Omap"),
        style,
        x,
        y,
        outer_w,
        outer_h,
        None,
        None,
        Some(hinstance),
        Some(app_ptr as *const core::ffi::c_void),
    ) {
        Ok(hwnd) => hwnd,
        Err(err) => {
            // If WM_NCCREATE ran, WM_NCDESTROY already freed `app_ptr`; if it
            // did not, leaking is still safer than risking a double free on a
            // failed startup path that immediately exits the process.
            return Err(format!("{err}"));
        }
    };

    DragAcceptFiles(hwnd, true);
    (*app_ptr).on_window_created();
    theme::apply_window_theme(hwnd, (*app_ptr).dark);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = UpdateWindow(hwnd);

    let mut msg = MSG::default();
    loop {
        let ret = GetMessageW(&mut msg, None, 0, 0);
        if ret.0 <= 0 {
            break;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Ok(())
}

/// Build a window icon from an in-memory `.ico` image, choosing the entry
/// closest to `size` pixels.
unsafe fn icon_from_ico(bytes: &[u8], size: i32) -> Option<HICON> {
    if bytes.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    if count == 0 || bytes.len() < 6 + count * 16 {
        return None;
    }
    let mut best: Option<(i32, usize, usize)> = None;
    for i in 0..count {
        let base = 6 + i * 16;
        let Some(entry) = bytes.get(base..base + 16) else {
            continue;
        };
        let w = if entry[0] == 0 { 256 } else { entry[0] as i32 };
        let h = if entry[1] == 0 { 256 } else { entry[1] as i32 };
        if w <= 0 || w != h {
            continue;
        }
        let len = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let off = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let Some(end) = off.checked_add(len) else {
            continue;
        };
        if len == 0 || end > bytes.len() {
            continue;
        }
        // Closest size wins; on a tie prefer the larger image.
        let score = (w - size).abs() * 2 + if w < size { 1 } else { 0 };
        if best.map_or(true, |(best_score, _, _)| score < best_score) {
            best = Some((score, off, len));
        }
    }
    let (_, off, len) = best?;
    let image = bytes.get(off..off + len)?;
    CreateIconFromResourceEx(image, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR).ok()
}

fn drive_display_label(path: &Path) -> String {
    let text = path.display().to_string();
    let trimmed = text.trim_end_matches(['\\', '/']);
    let mut chars = trimmed.chars();
    if let (Some(letter), Some(':'), None) = (chars.next(), chars.next(), chars.next()) {
        if letter.is_ascii_alphabetic() {
            return format!("Local Disk ({}:)", letter.to_ascii_uppercase());
        }
    }
    if trimmed.is_empty() {
        "System Drive".to_string()
    } else {
        trimmed.to_string()
    }
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam.0 as *const CREATESTRUCTW;
        if !cs.is_null() {
            let ptr = (*cs).lpCreateParams as *mut App;
            if !ptr.is_null() {
                (*ptr).hwnd = hwnd;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let result = DefWindowProcW(hwnd, msg, wparam, lparam);
        drop(Box::from_raw(ptr));
        return result;
    }
    match (*ptr).handle_message(msg, wparam, lparam) {
        Some(result) => result,
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn lo16(v: usize) -> i32 {
    (v & 0xFFFF) as u16 as i16 as i32
}

fn hi16(v: usize) -> i32 {
    ((v >> 16) & 0xFFFF) as u16 as i16 as i32
}

unsafe fn wide_starts_with(ptr: *const u16, needle: &str) -> bool {
    if ptr.is_null() {
        return false;
    }
    let mut i = 0usize;
    for unit in needle.encode_utf16() {
        let c = *ptr.add(i);
        if c == 0 || c != unit {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FocusPane {
    Tree,
    Table,
}

struct ActiveScan {
    cancel: Arc<AtomicBool>,
    stats: Arc<ScanStats>,
    rx: Receiver<ScanOutcome>,
    started: Instant,
    root: PathBuf,
}

pub struct App {
    hwnd: HWND,
    arrow: HCURSOR,
    hand: HCURSOR,
    owned_icons: Vec<HICON>,
    dpi: u32,
    dark: bool,
    palette: Palette,
    fonts: Fonts,
    client_w: i32,
    client_h: i32,
    mouse_pos: (i32, i32),
    mouse_tracked: bool,
    hover: Hover,

    phase: Phase,
    tree: Option<ScanTree>,
    root_path: Option<PathBuf>,
    current_folder: NodeId,
    expanded: HashSet<NodeId>,
    tree_visible: Vec<TreeRow>,
    selected_node: Option<NodeId>,
    rows: Vec<Row>,
    sort: SortState,
    selected_row: Option<usize>,
    sidebar_scroll: i32,
    table_scroll: i32,
    history: Vec<NodeId>,
    history_index: usize,
    focus: FocusPane,
    error_msg: Option<String>,
    load_error: Option<String>,
    drive_label: Option<String>,

    scan_job: Option<ActiveScan>,
    stop_requested: bool,
}

impl App {
    fn new(
        dpi: u32,
        dark: bool,
        arrow: HCURSOR,
        hand: HCURSOR,
        owned_icons: Vec<HICON>,
        drive_label: Option<String>,
    ) -> Box<App> {
        let dpi = dpi.max(48);
        Box::new(App {
            hwnd: HWND::default(),
            arrow,
            hand,
            owned_icons,
            dpi,
            dark,
            palette: Palette::new(dark),
            fonts: Fonts::new(dpi),
            client_w: 0,
            client_h: 0,
            mouse_pos: (-1, -1),
            mouse_tracked: false,
            hover: Hover::None,
            phase: Phase::Welcome,
            tree: None,
            root_path: None,
            current_folder: 0,
            expanded: HashSet::new(),
            tree_visible: Vec::new(),
            selected_node: None,
            rows: Vec::new(),
            sort: SortState::default(),
            selected_row: None,
            sidebar_scroll: 0,
            table_scroll: 0,
            history: Vec::new(),
            history_index: 0,
            focus: FocusPane::Table,
            error_msg: None,
            load_error: None,
            drive_label,
            scan_job: None,
            stop_requested: false,
        })
    }

    /// Sync DPI, client size, and hover state once the HWND exists.
    unsafe fn on_window_created(&mut self) {
        let dpi = GetDpiForWindow(self.hwnd);
        if dpi >= 48 && dpi != self.dpi {
            self.dpi = dpi;
            self.rebuild_fonts();
        }
        let mut rc = RECT::default();
        if GetClientRect(self.hwnd, &mut rc).is_ok() {
            self.client_w = rect_w(rc);
            self.client_h = rect_h(rc);
        }
        self.hover = Hover::None;
        self.mouse_pos = (-1, -1);
        let _ = InvalidateRect(Some(self.hwnd), None, false);
    }

    fn rebuild_fonts(&mut self) {
        // Assigning drops the old `Fonts`, deleting its GDI handles.
        self.fonts = Fonts::new(self.dpi);
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn refresh_theme(&mut self) {
        let dark = theme::is_dark_mode();
        self.dark = dark;
        self.palette = Palette::new(dark);
        theme::apply_window_theme(self.hwnd, dark);
    }

    fn effective_phase(&self) -> Phase {
        match self.phase {
            Phase::Ready if self.tree.is_none() => Phase::Welcome,
            other => other,
        }
    }

    fn layout_for(&self, w: i32, h: i32) -> Layout {
        let phase = self.effective_phase();
        let input = LayoutInput {
            w,
            h,
            dpi: self.dpi,
            phase,
            has_error: phase == Phase::Welcome && self.error_msg.is_some(),
            drive_label: self.drive_label.as_deref(),
        };
        compute_layout(&input)
    }

    fn nav_state(&self) -> NavState {
        let ready = self.effective_phase() == Phase::Ready && self.tree.is_some();
        if !ready {
            return NavState::default();
        }
        let can_back = self.history_index > 0;
        let can_forward = self.history_index + 1 < self.history.len();
        let can_up = self
            .tree
            .as_ref()
            .and_then(|t| t.node(self.current_folder))
            .and_then(|n| n.parent)
            .is_some();
        NavState { can_back, can_forward, can_up }
    }

    fn btn_enabled(&self, id: BtnId) -> bool {
        let phase = self.effective_phase();
        paint::button_enabled(
            id,
            phase,
            self.tree.is_some(),
            self.root_path.is_some(),
            self.selected_row.is_some(),
            self.phase == Phase::Scanning && self.stop_requested,
            self.nav_state(),
        )
    }

    // -----------------------------------------------------------------------
    // Message handling
    // -----------------------------------------------------------------------

    fn handle_message(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let lp = lparam.0 as usize;
        match msg {
            WM_ERASEBKGND => Some(LRESULT(1)),

            WM_SIZE => {
                self.client_w = (lp & 0xFFFF) as i32;
                self.client_h = ((lp >> 16) & 0xFFFF) as i32;
                self.clamp_scrolls();
                self.invalidate();
                Some(LRESULT(0))
            }

            WM_GETMINMAXINFO => {
                let mmi = lp as *mut MINMAXINFO;
                if !mmi.is_null() {
                    unsafe {
                        let mm = &mut *mmi;
                        mm.ptMinTrackSize.x = px(self.dpi, MIN_WINDOW_W);
                        mm.ptMinTrackSize.y = px(self.dpi, MIN_WINDOW_H);
                    }
                }
                Some(LRESULT(0))
            }

            WM_DPICHANGED => {
                let new_dpi = ((wparam.0 >> 16) & 0xFFFF) as u32;
                let suggested = lp as *const RECT;
                if !suggested.is_null() {
                    unsafe {
                        let r = *suggested;
                        let _ = SetWindowPos(
                            self.hwnd,
                            None,
                            r.left,
                            r.top,
                            (r.right - r.left).max(1),
                            (r.bottom - r.top).max(1),
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
                if new_dpi >= 48 && new_dpi != self.dpi {
                    self.dpi = new_dpi;
                    self.rebuild_fonts();
                }
                self.clamp_scrolls();
                self.hover = Hover::None;
                self.invalidate();
                Some(LRESULT(0))
            }

            WM_SETTINGCHANGE => {
                let ptr = lp as *const u16;
                if !unsafe { wide_starts_with(ptr, "ImmersiveColorSet") } {
                    return None;
                }
                self.refresh_theme();
                self.invalidate();
                Some(LRESULT(0))
            }

            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                unsafe {
                    let hdc = BeginPaint(self.hwnd, &mut ps);
                    if !hdc.0.is_null() {
                        let mut rc = RECT::default();
                        if GetClientRect(self.hwnd, &mut rc).is_ok() {
                            let w = rect_w(rc);
                            let h = rect_h(rc);
                            if w > 0 && h > 0 {
                                self.paint_to(hdc, w, h);
                            }
                        }
                        let _ = EndPaint(self.hwnd, &ps);
                    }
                }
                Some(LRESULT(0))
            }

            WM_CLOSE => {
                if let Some(job) = &self.scan_job {
                    job.cancel.store(true, Ordering::Release);
                }
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
                Some(LRESULT(0))
            }

            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                Some(LRESULT(0))
            }

            WM_TIMER => {
                if wparam.0 == TIMER_SCAN {
                    self.poll_scan();
                    self.invalidate();
                    Some(LRESULT(0))
                } else {
                    None
                }
            }

            WM_DROPFILES => {
                let hdrop = HDROP(wparam.0 as *mut core::ffi::c_void);
                let dropped = unsafe { first_dropped_path(hdrop) };
                if let Some(path) = dropped {
                    if path.is_dir() {
                        self.start_scan(path);
                    }
                }
                Some(LRESULT(0))
            }

            WM_MOUSEMOVE => {
                let (x, y) = (lo16(lp), hi16(lp));
                self.on_mouse_move(x, y);
                Some(LRESULT(0))
            }

            WM_MOUSELEAVE => {
                self.mouse_tracked = false;
                if self.hover != Hover::None {
                    self.hover = Hover::None;
                    self.invalidate();
                }
                Some(LRESULT(0))
            }

            // Swallow character translations (Tab, Ctrl+O, ...) so Windows
            // doesn't beep or treat them as text input.
            WM_CHAR => Some(LRESULT(0)),

            WM_SETCURSOR => {
                if (lp & 0xFFFF) as u32 == HTCLIENT {
                    let cursor = if self.hover != Hover::None { self.hand } else { self.arrow };
                    unsafe {
                        SetCursor(Some(cursor));
                    }
                    Some(LRESULT(1))
                } else {
                    None
                }
            }

            WM_LBUTTONDOWN => {
                let (x, y) = (lo16(lp), hi16(lp));
                self.mouse_pos = (x, y);
                self.on_click(x, y);
                Some(LRESULT(0))
            }

            WM_LBUTTONDBLCLK => {
                let (x, y) = (lo16(lp), hi16(lp));
                self.on_double_click(x, y);
                Some(LRESULT(0))
            }

            WM_RBUTTONUP => {
                let (x, y) = (lo16(lp), hi16(lp));
                self.on_right_click(x, y);
                Some(LRESULT(0))
            }

            WM_MOUSEWHEEL => {
                let delta = (((wparam.0 >> 16) & 0xFFFF) as u16 as i16) as i32;
                let mut pt = POINT { x: lo16(lp), y: hi16(lp) };
                unsafe {
                    let _ = ScreenToClient(self.hwnd, &mut pt);
                }
                self.on_wheel(pt.x, pt.y, delta);
                Some(LRESULT(0))
            }

            WM_KEYDOWN => {
                self.on_key_down((wparam.0 & 0xFFFF) as u16);
                Some(LRESULT(0))
            }

            _ => None,
        }
    }

    // -----------------------------------------------------------------------
    // Painting
    // -----------------------------------------------------------------------

    fn paint_to(&self, hdc: HDC, w: i32, h: i32) {
        let phase = self.effective_phase();
        let layout = self.layout_for(w, h);
        let (status_left, status_right) = self.status_texts();

        let mut scan_path = String::new();
        let mut scan_files = 0u64;
        let mut scan_folders = 0u64;
        let mut scan_bytes = 0u64;
        let mut scan_cancelling = false;
        let mut scan_elapsed_ms = 0u64;
        if self.phase == Phase::Scanning {
            if let Some(job) = &self.scan_job {
                let snap = job.stats.snapshot();
                scan_path = job.root.display().to_string();
                scan_files = snap.files;
                scan_folders = snap.folders;
                scan_bytes = snap.bytes;
                scan_cancelling = self.stop_requested || snap.cancelled;
                scan_elapsed_ms = job.started.elapsed().as_millis() as u64;
            }
        }

        let state = PaintState {
            w,
            h,
            dpi: self.dpi,
            palette: &self.palette,
            fonts: &self.fonts,
            phase,
            tree: self.tree.as_ref(),
            tree_visible: &self.tree_visible,
            current_folder: self.current_folder,
            selected_node: self.selected_node,
            rows: &self.rows,
            sort: self.sort,
            selected_row: self.selected_row,
            hover: self.hover,
            sidebar_scroll: self.sidebar_scroll,
            table_scroll: self.table_scroll,
            status_left: &status_left,
            status_right: &status_right,
            error_msg: self.error_msg.as_deref(),
            scan_path: &scan_path,
            scan_files,
            scan_folders,
            scan_bytes,
            scan_cancelling,
            scan_elapsed_ms,
            drive_label: self.drive_label.as_deref(),
            load_error: self.load_error.as_deref(),
            nav: self.nav_state(),
        };
        paint::paint(hdc, &state, &layout);
    }

    fn status_texts(&self) -> (String, String) {
        match self.phase {
            Phase::Welcome => {
                let left = match &self.error_msg {
                    Some(err) => err.clone(),
                    None => "Choose a folder to scan".to_string(),
                };
                (left, String::new())
            }
            Phase::Scanning => {
                if let Some(job) = &self.scan_job {
                    let snap = job.stats.snapshot();
                    let mut text = format!("Scanning… {} files · {}", format_count(snap.files), format_size(snap.bytes));
                    if self.stop_requested || snap.cancelled {
                        text.push_str(" · Stopping…");
                    }
                    (text, job.root.display().to_string())
                } else {
                    ("Scanning…".to_string(), String::new())
                }
            }
            Phase::Ready => {
                if let Some(tree) = &self.tree {
                    let root = tree.root();
                    let summary = &tree.summary;
                    let mut text = format!(
                        "{} · {} files · {} folders · {}",
                        format_size(root.size),
                        format_count(summary.files),
                        format_count(summary.folders),
                        format_duration_ms(summary.elapsed_ms)
                    );
                    if summary.errors > 0 {
                        text.push_str(&format!(" · {} unreadable", format_count(summary.errors)));
                    }
                    let right = tree.path(self.current_folder).map(|p| p.display().to_string()).unwrap_or_default();
                    (text, right)
                } else {
                    ("Choose a folder to scan".to_string(), String::new())
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Scanning
    // -----------------------------------------------------------------------

    fn cancel_active_scan(&mut self) {
        if let Some(job) = self.scan_job.take() {
            job.cancel.store(true, Ordering::Release);
        }
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_SCAN);
        }
    }

    fn start_scan(&mut self, path: PathBuf) {
        if !path.is_dir() {
            shell::error_box(self.hwnd, "That folder can't be scanned", "It doesn't exist or it isn't a folder.");
            return;
        }
        self.cancel_active_scan();

        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());
        let (tx, rx) = mpsc::channel::<ScanOutcome>();
        let scan_root = path.clone();
        let worker_cancel = cancel.clone();
        let worker_stats = stats.clone();
        let workers = crate::core::scan::default_worker_count();
        let spawned = std::thread::Builder::new()
            .name("omap-scan".to_string())
            .spawn(move || {
                let fs: Arc<dyn FileSystem> = Arc::new(WinFs::new());
                let outcome = crate::core::scan::scan(&scan_root, fs, worker_cancel, worker_stats, workers);
                // If the receiver was dropped (new scan / window closed) this
                // simply fails and the worker exits.
                let _ = tx.send(outcome);
            });
        if let Err(err) = spawned {
            shell::error_box(self.hwnd, "Couldn't start the scan", &err.to_string());
            return;
        }
        // The join handle is dropped on purpose: the worker reports through
        // the channel and the UI never blocks waiting for it.

        self.scan_job = Some(ActiveScan { cancel, stats, rx, started: Instant::now(), root: path });
        self.stop_requested = false;
        self.phase = Phase::Scanning;
        self.tree = None;
        self.root_path = None;
        self.expanded.clear();
        self.tree_visible.clear();
        self.rows.clear();
        self.selected_node = None;
        self.selected_row = None;
        self.current_folder = 0;
        self.sidebar_scroll = 0;
        self.table_scroll = 0;
        self.history.clear();
        self.history_index = 0;
        self.focus = FocusPane::Table;
        self.error_msg = None;
        self.load_error = None;
        self.hover = Hover::None;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_SCAN);
            let _ = SetTimer(Some(self.hwnd), TIMER_SCAN, 100, None);
        }
        self.invalidate();
    }

    fn request_stop(&mut self) {
        if self.phase != Phase::Scanning || self.stop_requested {
            return;
        }
        if let Some(job) = &self.scan_job {
            self.stop_requested = true;
            job.cancel.store(true, Ordering::Release);
            self.hover = Hover::None;
            self.invalidate();
        }
    }

    /// Called from the scan timer: poll live stats and pick up the outcome.
    fn poll_scan(&mut self) {
        let Some(job) = self.scan_job.as_ref() else {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_SCAN);
            }
            return;
        };
        let outcome = match job.rx.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(ScanOutcome::Failed("The scan stopped unexpectedly.".to_string()))
            }
        };
        let Some(outcome) = outcome else {
            return;
        };

        self.scan_job = None;
        self.stop_requested = false;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_SCAN);
        }

        match outcome {
            ScanOutcome::Completed(tree) => self.show_tree(tree),
            ScanOutcome::Cancelled => {
                self.reset_to_welcome(Some("Scan cancelled.".to_string()));
            }
            ScanOutcome::Failed(message) => {
                let detail = message.trim();
                let text = if detail.is_empty() {
                    "Couldn't scan that folder. It may have been moved or isn't readable.".to_string()
                } else {
                    format!("Couldn't scan that folder. {}", detail)
                };
                self.reset_to_welcome(Some(text));
            }
        }
    }

    fn reset_to_welcome(&mut self, error: Option<String>) {
        self.phase = Phase::Welcome;
        self.tree = None;
        self.root_path = None;
        self.expanded.clear();
        self.tree_visible.clear();
        self.rows.clear();
        self.selected_node = None;
        self.selected_row = None;
        self.current_folder = 0;
        self.sidebar_scroll = 0;
        self.table_scroll = 0;
        self.history.clear();
        self.history_index = 0;
        self.load_error = None;
        self.hover = Hover::None;
        self.error_msg = error;
        self.focus = FocusPane::Table;
        self.invalidate();
    }

    fn show_tree(&mut self, tree: ScanTree) {
        let root = tree.root;
        let root_path = tree.root().path.clone();
        self.tree = Some(tree);
        self.root_path = Some(root_path);
        self.phase = Phase::Ready;
        self.error_msg = None;
        self.load_error = None;
        self.expanded.clear();
        self.expanded.insert(root);
        self.current_folder = root;
        self.selected_node = Some(root);
        self.selected_row = None;
        self.sidebar_scroll = 0;
        self.table_scroll = 0;
        self.history.clear();
        self.history.push(root);
        self.history_index = 0;
        self.hover = Hover::None;
        self.focus = FocusPane::Table;
        self.load_folder(root);
        self.rebuild_tree_visible();
        self.ensure_tree_visible(root);
        self.clamp_scrolls();
        self.invalidate();
    }

    // -----------------------------------------------------------------------
    // Folder listing / selection / sorting
    // -----------------------------------------------------------------------

    fn load_folder(&mut self, folder: NodeId) {
        let Some(tree) = self.tree.as_ref() else {
            return;
        };
        let Some(node) = tree.node(folder) else {
            return;
        };
        let path = node.path.clone();
        let files = match WinFs::new().list_files(&path, &AtomicBool::new(false)) {
            Ok(files) => {
                self.load_error = None;
                files
            }
            Err(_) => {
                self.load_error = Some("Couldn't list the files in this folder.".to_string());
                Vec::new()
            }
        };
        let Some(tree) = self.tree.as_ref() else {
            return;
        };
        let mut rows = build_rows(tree, folder, &files);
        sort_rows(&mut rows, self.sort);
        self.rows = rows;
        self.selected_row = None;
        self.hover = Hover::None;
        self.clamp_scrolls();
    }

    fn record_history(&mut self, id: NodeId) {
        if self.history_index < self.history.len() && self.history[self.history_index] == id {
            return;
        }
        if self.history_index + 1 < self.history.len() {
            self.history.truncate(self.history_index + 1);
        }
        self.history.push(id);
        if self.history.len() > 200 {
            let drop = self.history.len() - 200;
            self.history.drain(0..drop);
        }
        self.history_index = self.history.len() - 1;
    }

    fn history_node_attached(&self, id: NodeId) -> bool {
        let Some(tree) = self.tree.as_ref() else {
            return false;
        };
        let mut cur = Some(id);
        let mut guard = 0usize;
        while let Some(node_id) = cur {
            if node_id == tree.root {
                return true;
            }
            cur = tree.node(node_id).and_then(|n| n.parent);
            guard += 1;
            if guard > MAX_TREE_ROWS {
                break;
            }
        }
        false
    }

    fn apply_history_folder(&mut self, id: NodeId) {
        if self.history_node_attached(id) {
            self.select_folder_inner(id, false);
        }
    }

    fn navigate_back(&mut self) {
        if self.effective_phase() != Phase::Ready || self.history_index == 0 {
            return;
        }
        let mut pos = self.history_index;
        while pos > 0 {
            pos -= 1;
            if let Some(&id) = self.history.get(pos) {
                if self.history_node_attached(id) {
                    self.history_index = pos;
                    self.apply_history_folder(id);
                    return;
                }
            }
        }
    }

    fn navigate_forward(&mut self) {
        if self.effective_phase() != Phase::Ready {
            return;
        }
        let mut pos = self.history_index + 1;
        while pos < self.history.len() {
            let id = self.history[pos];
            if self.history_node_attached(id) {
                self.history_index = pos;
                self.apply_history_folder(id);
                return;
            }
            pos += 1;
        }
    }

    fn navigate_up(&mut self) {
        if self.effective_phase() != Phase::Ready {
            return;
        }
        let Some(parent) = self
            .tree
            .as_ref()
            .and_then(|t| t.node(self.current_folder))
            .and_then(|n| n.parent)
        else {
            return;
        };
        self.select_folder(parent);
    }

    fn select_folder(&mut self, id: NodeId) {
        self.select_folder_inner(id, true);
    }

    fn select_folder_inner(&mut self, id: NodeId, record_history: bool) {
        let Some(parent) = self.tree.as_ref().and_then(|t| t.node(id)).map(|n| n.parent) else {
            return;
        };
        if record_history {
            self.record_history(id);
        }
        // Keep every ancestor expanded so the selected folder stays visible.
        let mut cur = parent;
        let mut guard = 0usize;
        while let Some(pid) = cur {
            guard += 1;
            if guard > MAX_TREE_ROWS {
                break;
            }
            self.expanded.insert(pid);
            cur = self.tree.as_ref().and_then(|t| t.node(pid)).and_then(|n| n.parent);
        }
        let changed = self.current_folder != id;
        self.current_folder = id;
        self.selected_node = Some(id);
        if changed {
            self.table_scroll = 0;
            self.load_folder(id);
        }
        self.rebuild_tree_visible();
        self.ensure_tree_visible(id);
        self.clamp_scrolls();
        self.invalidate();
    }

    fn rebuild_tree_visible(&mut self) {
        self.tree_visible.clear();
        let Some(tree) = self.tree.as_ref() else {
            return;
        };
        let mut stack: Vec<(NodeId, usize)> = vec![(tree.root, 0)];
        while let Some((id, depth)) = stack.pop() {
            let Some(node) = tree.node(id) else {
                continue;
            };
            let has_children = !node.children.is_empty();
            let expanded = has_children && self.expanded.contains(&id);
            self.tree_visible.push(TreeRow { id, depth, has_children, expanded });
            if expanded {
                for &child in node.children.iter().rev() {
                    if tree.node(child).is_some() {
                        stack.push((child, depth + 1));
                    }
                }
            }
            if self.tree_visible.len() >= MAX_TREE_ROWS {
                break;
            }
        }
    }

    fn toggle_expanded(&mut self, id: NodeId) {
        let has_children = self
            .tree
            .as_ref()
            .and_then(|t| t.node(id))
            .map_or(false, |n| !n.children.is_empty());
        if !has_children {
            return;
        }
        if !self.expanded.remove(&id) {
            self.expanded.insert(id);
        }
        self.rebuild_tree_visible();
        self.hover = Hover::None;
        self.clamp_scrolls();
        self.invalidate();
    }

    fn set_sort(&mut self, column: SortColumn) {
        let default_dir = match column {
            SortColumn::Name => SortDir::Asc,
            SortColumn::Size | SortColumn::Percent | SortColumn::Items => SortDir::Desc,
        };
        if self.sort.column == column {
            self.sort.dir = match self.sort.dir {
                SortDir::Asc => SortDir::Desc,
                SortDir::Desc => SortDir::Asc,
            };
        } else {
            self.sort = SortState { column, dir: default_dir };
        }
        // Keep the selected row selected across the re-sort by identity.
        let anchor = self
            .selected_row
            .and_then(|i| self.rows.get(i))
            .map(|r| (r.node_id, r.path.clone()));
        sort_rows(&mut self.rows, self.sort);
        self.selected_row = anchor.and_then(|(node_id, path)| {
            self.rows.iter().position(|r| r.node_id == node_id && r.path == path)
        });
        if let Some(idx) = self.selected_row {
            self.ensure_row_visible(idx);
        }
        let layout = self.layout_for(self.client_w, self.client_h);
        let max_scroll = self.table_max_scroll(&layout);
        self.table_scroll = self.table_scroll.clamp(0, max_scroll);
        self.hover = Hover::None;
        self.invalidate();
    }

    fn current_dir(&self) -> Option<PathBuf> {
        if let Some(tree) = &self.tree {
            if let Some(p) = tree.path(self.current_folder) {
                return Some(p.to_path_buf());
            }
        }
        self.root_path.clone()
    }

    // -----------------------------------------------------------------------
    // Scroll helpers
    // -----------------------------------------------------------------------

    fn tree_max_scroll(&self, layout: &Layout) -> i32 {
        let row_h = px(self.dpi, 27.0).max(1);
        let content = self.tree_visible.len() as i32 * row_h;
        (content - rect_h(layout.tree_viewport)).max(0)
    }

    fn table_max_scroll(&self, layout: &Layout) -> i32 {
        let row_h = px(self.dpi, 28.0).max(1);
        let content = self.rows.len() as i32 * row_h;
        (content - rect_h(layout.table_viewport)).max(0)
    }

    fn clamp_scrolls(&mut self) {
        let layout = self.layout_for(self.client_w, self.client_h);
        let tree_max = self.tree_max_scroll(&layout);
        let table_max = self.table_max_scroll(&layout);
        self.sidebar_scroll = self.sidebar_scroll.clamp(0, tree_max);
        self.table_scroll = self.table_scroll.clamp(0, table_max);
    }

    fn ensure_tree_visible(&mut self, id: NodeId) {
        let Some(pos) = self.tree_visible.iter().position(|r| r.id == id) else {
            return;
        };
        let layout = self.layout_for(self.client_w, self.client_h);
        let vp_h = rect_h(layout.tree_viewport);
        if vp_h <= 0 {
            return;
        }
        let row_h = px(self.dpi, 27.0).max(1);
        let top = pos as i32 * row_h;
        let bottom = top + row_h;
        let mut scroll = self.sidebar_scroll;
        if top < scroll {
            scroll = top;
        } else if bottom > scroll + vp_h {
            scroll = bottom - vp_h;
        }
        let max_scroll = self.tree_max_scroll(&layout);
        self.sidebar_scroll = scroll.clamp(0, max_scroll);
    }

    fn ensure_row_visible(&mut self, idx: usize) {
        let layout = self.layout_for(self.client_w, self.client_h);
        let vp_h = rect_h(layout.table_viewport);
        if vp_h <= 0 {
            return;
        }
        let row_h = px(self.dpi, 28.0).max(1);
        let top = idx as i32 * row_h;
        let bottom = top + row_h;
        let mut scroll = self.table_scroll;
        if top < scroll {
            scroll = top;
        } else if bottom > scroll + vp_h {
            scroll = bottom - vp_h;
        }
        let max_scroll = self.table_max_scroll(&layout);
        self.table_scroll = scroll.clamp(0, max_scroll);
    }

    // -----------------------------------------------------------------------
    // Hit testing
    // -----------------------------------------------------------------------

    fn tree_row_at(&self, layout: &Layout, x: i32, y: i32) -> Option<usize> {
        let vp = layout.tree_viewport;
        if !rect_contains(vp, x, y) {
            return None;
        }
        let row_h = px(self.dpi, 27.0).max(1);
        let scroll = self.sidebar_scroll.clamp(0, self.tree_max_scroll(layout));
        let rel = y - vp.top + scroll;
        if rel < 0 {
            return None;
        }
        let idx = (rel / row_h) as usize;
        if idx < self.tree_visible.len() {
            Some(idx)
        } else {
            None
        }
    }

    fn table_row_at(&self, layout: &Layout, x: i32, y: i32) -> Option<usize> {
        let vp = layout.table_viewport;
        if !rect_contains(vp, x, y) {
            return None;
        }
        let row_h = px(self.dpi, 28.0).max(1);
        let scroll = self.table_scroll.clamp(0, self.table_max_scroll(layout));
        let rel = y - vp.top + scroll;
        if rel < 0 {
            return None;
        }
        let idx = (rel / row_h) as usize;
        if idx < self.rows.len() {
            Some(idx)
        } else {
            None
        }
    }

    fn tile_at(&self, layout: &Layout, x: i32, y: i32) -> Option<usize> {
        if !rect_contains(layout.treemap_viewport, x, y) {
            return None;
        }
        let tiles = compute_tiles(&self.rows, layout.treemap_viewport);
        for tile in &tiles {
            if rect_contains(tile.rect, x, y) {
                return tile.row_index;
            }
        }
        None
    }

    fn hit_test(&self, layout: &Layout, x: i32, y: i32) -> Hover {
        // The Support heart sits in the top-right corner on every screen.
        if rect_contains(layout.support_button, x, y) && self.btn_enabled(BtnId::Support) {
            return Hover::Button(BtnId::Support);
        }
        match self.effective_phase() {
            Phase::Welcome => {
                for b in &layout.welcome_buttons {
                    if rect_contains(b.rect, x, y) {
                        return Hover::Button(b.id);
                    }
                }
                Hover::None
            }
            Phase::Scanning => {
                if rect_contains(layout.scan.stop, x, y) && self.btn_enabled(BtnId::Stop) {
                    Hover::Button(BtnId::Stop)
                } else {
                    Hover::None
                }
            }
            Phase::Ready => {
                for b in &layout.toolbar_buttons {
                    if rect_contains(b.rect, x, y) && self.btn_enabled(b.id) {
                        return Hover::Button(b.id);
                    }
                }
                let header = layout.table_header;
                if y >= header.top && y < header.bottom {
                    let cols = layout.columns;
                    if x >= cols.name.left && x < cols.name.right {
                        return Hover::Header(SortColumn::Name);
                    }
                    if x >= cols.size.left && x < cols.size.right {
                        return Hover::Header(SortColumn::Size);
                    }
                    if x >= cols.pct.left && x < cols.pct.right {
                        return Hover::Header(SortColumn::Percent);
                    }
                    if x >= cols.items.left && x < cols.items.right {
                        return Hover::Header(SortColumn::Items);
                    }
                }
                if let Some(idx) = self.tree_row_at(layout, x, y) {
                    return Hover::TreeRow(idx);
                }
                if let Some(idx) = self.table_row_at(layout, x, y) {
                    return Hover::TableRow(idx);
                }
                if let Some(idx) = self.tile_at(layout, x, y) {
                    return Hover::Tile(idx);
                }
                Hover::None
            }
        }
    }

    // -----------------------------------------------------------------------
    // Mouse
    // -----------------------------------------------------------------------

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        self.mouse_pos = (x, y);
        let layout = self.layout_for(self.client_w, self.client_h);
        let new_hover = self.hit_test(&layout, x, y);
        if new_hover != self.hover {
            self.hover = new_hover;
            self.invalidate();
        }
        // Update the cursor immediately; WM_SETCURSOR alone would lag one move.
        let cursor = if self.hover != Hover::None { self.hand } else { self.arrow };
        unsafe {
            SetCursor(Some(cursor));
        }
        if !self.mouse_tracked {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            if unsafe { TrackMouseEvent(&mut tme) }.is_ok() {
                self.mouse_tracked = true;
            }
        }
    }

    fn on_click(&mut self, x: i32, y: i32) {
        let layout = self.layout_for(self.client_w, self.client_h);
        match self.hit_test(&layout, x, y) {
            Hover::Button(id) => self.on_button(id),
            Hover::Header(col) => self.set_sort(col),
            Hover::TableRow(idx) | Hover::Tile(idx) => {
                self.focus = FocusPane::Table;
                if self.selected_row != Some(idx) {
                    self.selected_row = Some(idx);
                    self.invalidate();
                }
            }
            Hover::TreeRow(idx) => {
                let Some(row) = self.tree_visible.get(idx).copied() else {
                    return;
                };
                let (zx0, zx1) = tree_chevron_zone(&layout, self.dpi, row.depth);
                if row.has_children && x >= zx0 && x < zx1 {
                    self.toggle_expanded(row.id);
                } else {
                    self.focus = FocusPane::Tree;
                    self.select_folder(row.id);
                }
            }
            Hover::None => {}
        }
    }

    fn on_double_click(&mut self, x: i32, y: i32) {
        let layout = self.layout_for(self.client_w, self.client_h);
        match self.hit_test(&layout, x, y) {
            Hover::TableRow(idx) | Hover::Tile(idx) => {
                self.focus = FocusPane::Table;
                self.selected_row = Some(idx);
                self.activate_row(idx);
            }
            Hover::TreeRow(idx) => {
                let Some(row) = self.tree_visible.get(idx).copied() else {
                    return;
                };
                self.focus = FocusPane::Tree;
                // The first click already toggled; a double-click always leaves
                // the folder expanded and selects it.
                if row.has_children && !self.expanded.contains(&row.id) {
                    self.expanded.insert(row.id);
                    self.rebuild_tree_visible();
                    self.clamp_scrolls();
                }
                self.select_folder(row.id);
            }
            _ => {}
        }
    }

    fn on_right_click(&mut self, x: i32, y: i32) {
        if self.effective_phase() != Phase::Ready || self.tree.is_none() {
            return;
        }
        let layout = self.layout_for(self.client_w, self.client_h);
        let row = self.table_row_at(&layout, x, y).or_else(|| self.tile_at(&layout, x, y));
        let Some(idx) = row else {
            return;
        };
        self.selected_row = Some(idx);
        self.focus = FocusPane::Table;
        self.invalidate();

        let mut pt = POINT { x, y };
        unsafe {
            if ClientToScreen(self.hwnd, &mut pt).0 == 0 {
                return;
            }
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(menu, MF_STRING, CMD_REVEAL as usize, w!("Reveal in Explorer"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_RECYCLE as usize, w!("Move to Recycle Bin…"));
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_TOPALIGN | TPM_LEFTALIGN,
                pt.x,
                pt.y,
                Some(0),
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            match cmd.0 as u32 {
                CMD_REVEAL => self.action_reveal(),
                CMD_RECYCLE => self.action_recycle(),
                _ => {}
            }
        }
    }

    fn on_wheel(&mut self, x: i32, y: i32, delta: i32) {
        if self.effective_phase() != Phase::Ready || delta == 0 {
            return;
        }
        let layout = self.layout_for(self.client_w, self.client_h);
        let notches = delta as f64 / 120.0;
        let over_sidebar = x >= layout.sidebar.left && x < layout.sidebar.right && y >= layout.sidebar.top && y < layout.sidebar.bottom;
        if over_sidebar {
            let step = (px(self.dpi, 27.0) as f64 * 3.0 * notches).round() as i32;
            let max = self.tree_max_scroll(&layout);
            let next = (self.sidebar_scroll - step).clamp(0, max);
            if next != self.sidebar_scroll {
                self.sidebar_scroll = next;
                self.hover = self.hit_test(&layout, self.mouse_pos.0, self.mouse_pos.1);
                self.invalidate();
            }
        } else if x >= layout.table.left && x < layout.table.right.max(layout.treemap.right) && y >= layout.toolbar.bottom && y < layout.status.top {
            // The table and the treemap share the same row selection, so the
            // wheel scrolls the table list over both panes.
            let step = (px(self.dpi, 28.0) as f64 * 3.0 * notches).round() as i32;
            let max = self.table_max_scroll(&layout);
            let next = (self.table_scroll - step).clamp(0, max);
            if next != self.table_scroll {
                self.table_scroll = next;
                self.hover = self.hit_test(&layout, self.mouse_pos.0, self.mouse_pos.1);
                self.invalidate();
            }
        }
    }

    fn activate_row(&mut self, idx: usize) {
        let Some(row) = self.rows.get(idx) else {
            return;
        };
        if row.is_dir {
            if let Some(node_id) = row.node_id {
                self.focus = FocusPane::Table;
                self.select_folder(node_id);
                return;
            }
        }
        let path = row.path.clone();
        if let Err(err) = shell::reveal_in_explorer(&path) {
            shell::error_box(self.hwnd, "Couldn't reveal in Explorer", &err);
        }
    }

    // -----------------------------------------------------------------------
    // Buttons and actions
    // -----------------------------------------------------------------------

    fn on_button(&mut self, id: BtnId) {
        if !self.btn_enabled(id) {
            return;
        }
        match id {
            BtnId::ChooseFolder => self.action_choose_folder(),
            BtnId::Rescan => self.action_rescan(),
            BtnId::Stop => self.request_stop(),
            BtnId::Reveal => self.action_reveal(),
            BtnId::Recycle => self.action_recycle(),
            BtnId::HomeFolder => match shell::home_dir() {
                Some(path) if path.is_dir() => self.start_scan(path),
                _ => shell::error_box(self.hwnd, "Omap", "Couldn't find your home folder."),
            },
            BtnId::SystemDrive => match shell::system_drive() {
                Some(path) if path.is_dir() => self.start_scan(path),
                _ => shell::error_box(self.hwnd, "Omap", "Couldn't find the system drive."),
            },
            BtnId::NavBack => self.navigate_back(),
            BtnId::NavForward => self.navigate_forward(),
            BtnId::NavUp => self.navigate_up(),
            BtnId::Support => self.action_support(),
        }
    }

    /// Open the Support Omap page in the user's default browser.
    fn action_support(&mut self) {
        shell::open_url(self.hwnd, SUPPORT_URL);
    }

    fn action_choose_folder(&mut self) {
        let initial = self.current_dir();
        if let Some(path) = shell::pick_folder(self.hwnd, initial.as_deref()) {
            if path.is_dir() {
                self.start_scan(path);
            } else {
                shell::error_box(self.hwnd, "That folder can't be scanned", "It doesn't exist or it isn't a folder.");
            }
        }
    }

    fn action_rescan(&mut self) {
        if self.phase != Phase::Ready {
            return;
        }
        let Some(root) = self.root_path.clone() else {
            return;
        };
        if !root.is_dir() {
            shell::error_box(self.hwnd, "That folder can't be scanned", "It doesn't exist or it isn't a folder.");
            return;
        }
        self.start_scan(root);
    }

    fn action_reveal(&mut self) {
        if self.effective_phase() != Phase::Ready {
            return;
        }
        let target = self
            .selected_row
            .and_then(|i| self.rows.get(i))
            .map(|r| r.path.clone())
            .or_else(|| self.current_dir());
        let Some(target) = target else {
            return;
        };
        if let Err(err) = shell::reveal_in_explorer(&target) {
            shell::error_box(self.hwnd, "Couldn't reveal in Explorer", &err);
        }
    }

    fn action_recycle(&mut self) {
        if self.effective_phase() != Phase::Ready {
            return;
        }
        let Some(idx) = self.selected_row else {
            return;
        };
        let Some(row) = self.rows.get(idx).cloned() else {
            return;
        };
        let fs = WinFs::new();
        if fs.is_protected_root(&row.path) {
            let text = format!(
                "\"{}\" is a protected location and can't be moved to the Recycle Bin.",
                row.name
            );
            shell::error_box(self.hwnd, "Protected location", &text);
            return;
        }
        let prompt = format!("Move \"{}\" to the Recycle Bin?", row.name);
        if !shell::confirm(self.hwnd, "Move to Recycle Bin", &prompt) {
            return;
        }
        match shell::recycle_path(self.hwnd, &row.path) {
            Ok(()) => self.after_recycle(&row),
            Err(err) => {
                shell::error_box(self.hwnd, "Couldn't move it to the Recycle Bin", &err);
                // If the shell removed the item despite reporting an error,
                // refresh the listing so the tree doesn't keep a stale row.
                if !row.path.exists() {
                    self.after_recycle(&row);
                }
            }
        }
    }

    /// Update the in-memory tree and current folder listing after `row` was
    /// successfully moved to the Recycle Bin.
    fn after_recycle(&mut self, row: &Row) {
        let current = self.current_folder;
        if let Some(tree) = self.tree.as_mut() {
            if tree.node(current).is_none() {
                return;
            }
            if row.is_dir {
                if let Some(node_id) = row.node_id {
                    let valid = node_id != current && node_id != tree.root && tree.node(node_id).is_some();
                    if valid {
                        self.expanded.remove(&node_id);
                        let (files, folders) = subtree_counts(tree, node_id);
                        let parent = tree.node(node_id).and_then(|n| n.parent);
                        let mut removed = false;
                        if let Some(pid) = parent {
                            if let Some(p) = tree.nodes.get_mut(pid) {
                                let before = p.children.len();
                                p.children.retain(|&c| c != node_id);
                                removed = p.children.len() != before;
                            }
                        }
                        if removed {
                            // Subtract the rolled-up size from every ancestor.
                            let mut cur = parent;
                            let mut guard = 0usize;
                            while let Some(pid) = cur {
                                guard += 1;
                                if guard > MAX_TREE_ROWS {
                                    break;
                                }
                                let Some(p) = tree.nodes.get_mut(pid) else {
                                    break;
                                };
                                p.size = p.size.saturating_sub(row.size);
                                cur = p.parent;
                            }
                            tree.summary.files = tree.summary.files.saturating_sub(files);
                            tree.summary.folders = tree.summary.folders.saturating_sub(folders);
                        }
                    }
                }
            } else {
                // Direct file of the current folder: shrink the folder and all
                // of its ancestors and update the direct file count.
                let mut cur = Some(current);
                let mut guard = 0usize;
                while let Some(pid) = cur {
                    guard += 1;
                    if guard > MAX_TREE_ROWS {
                        break;
                    }
                    let Some(p) = tree.nodes.get_mut(pid) else {
                        break;
                    };
                    p.size = p.size.saturating_sub(row.size);
                    cur = p.parent;
                }
                if let Some(node) = tree.nodes.get_mut(current) {
                    node.direct_files = node.direct_files.saturating_sub(1);
                }
                tree.summary.files = tree.summary.files.saturating_sub(1);
            }
        }
        self.load_folder(current);
        self.rebuild_tree_visible();
        self.clamp_scrolls();
        self.selected_row = None;
        self.focus = FocusPane::Table;
        self.invalidate();
    }

    // -----------------------------------------------------------------------
    // Keyboard
    // -----------------------------------------------------------------------

    fn on_key_down(&mut self, vk: u16) {
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 };
        let alt = unsafe { GetKeyState(VK_MENU.0 as i32) < 0 };
        if alt && self.effective_phase() == Phase::Ready {
            if vk == VK_LEFT.0 {
                self.navigate_back();
                return;
            }
            if vk == VK_RIGHT.0 {
                self.navigate_forward();
                return;
            }
            if vk == VK_UP.0 {
                self.navigate_up();
                return;
            }
        }
        if ctrl && vk == b'O' as u16 {
            self.action_choose_folder();
            return;
        }
        if ctrl && vk == b'R' as u16 {
            self.action_rescan();
            return;
        }
        if ctrl && vk == VK_RETURN.0 {
            self.action_reveal();
            return;
        }
        if vk == VK_F1.0 {
            self.action_support();
            return;
        }
        if vk == VK_F5.0 {
            self.action_rescan();
            return;
        }
        if vk == VK_ESCAPE.0 {
            self.request_stop();
            return;
        }
        if self.effective_phase() != Phase::Ready {
            return;
        }
        if vk == VK_DELETE.0 {
            // Only acts on the selected table row, and only while the table
            // (not the folder tree) has keyboard focus.
            if self.focus == FocusPane::Table {
                self.action_recycle();
            }
            return;
        }
        if vk == VK_TAB.0 {
            self.focus = match self.focus {
                FocusPane::Table => FocusPane::Tree,
                FocusPane::Tree => FocusPane::Table,
            };
            if self.focus == FocusPane::Table && self.selected_row.is_none() && !self.rows.is_empty() {
                self.selected_row = Some(0);
                self.ensure_row_visible(0);
            }
            if self.focus == FocusPane::Tree {
                if let Some(id) = self.selected_node {
                    self.ensure_tree_visible(id);
                }
            }
            self.invalidate();
            return;
        }
        match self.focus {
            FocusPane::Table => self.nav_table(vk),
            FocusPane::Tree => self.nav_tree(vk),
        }
    }

    fn nav_table(&mut self, vk: u16) {
        if self.rows.is_empty() {
            return;
        }
        if vk == VK_RETURN.0 {
            if let Some(idx) = self.selected_row {
                self.focus = FocusPane::Table;
                self.activate_row(idx);
            }
            return;
        }
        let last = self.rows.len() - 1;
        let cur = self.selected_row;
        let page = {
            let layout = self.layout_for(self.client_w, self.client_h);
            let row_h = px(self.dpi, 28.0).max(1);
            (rect_h(layout.table_viewport) / row_h).max(1) as usize
        };
        let next = if vk == VK_DOWN.0 {
            cur.map(|i| (i + 1).min(last)).unwrap_or(0)
        } else if vk == VK_UP.0 {
            cur.map(|i| i.saturating_sub(1)).unwrap_or(last)
        } else if vk == VK_HOME.0 {
            0
        } else if vk == VK_END.0 {
            last
        } else if vk == VK_PRIOR.0 {
            cur.map(|i| i.saturating_sub(page)).unwrap_or(0)
        } else if vk == VK_NEXT.0 {
            cur.map(|i| (i + page).min(last)).unwrap_or(0)
        } else {
            return;
        };
        self.selected_row = Some(next);
        self.ensure_row_visible(next);
        self.invalidate();
    }

    fn nav_tree(&mut self, vk: u16) {
        if self.tree_visible.is_empty() {
            return;
        }
        let cur_pos = self
            .selected_node
            .and_then(|id| self.tree_visible.iter().position(|r| r.id == id));
        let cur_idx = cur_pos.unwrap_or(0).min(self.tree_visible.len() - 1);
        let last = self.tree_visible.len() - 1;

        if vk == VK_DOWN.0 {
            let i = if cur_pos.is_some() { (cur_idx + 1).min(last) } else { 0 };
            if let Some(row) = self.tree_visible.get(i).copied() {
                self.focus = FocusPane::Tree;
                self.select_folder(row.id);
            }
        } else if vk == VK_UP.0 {
            let i = if cur_pos.is_some() { cur_idx.saturating_sub(1) } else { last };
            if let Some(row) = self.tree_visible.get(i).copied() {
                self.focus = FocusPane::Tree;
                self.select_folder(row.id);
            }
        } else if vk == VK_HOME.0 {
            if let Some(row) = self.tree_visible.first().copied() {
                self.focus = FocusPane::Tree;
                self.select_folder(row.id);
            }
        } else if vk == VK_END.0 {
            if let Some(row) = self.tree_visible.last().copied() {
                self.focus = FocusPane::Tree;
                self.select_folder(row.id);
            }
        } else if vk == VK_RIGHT.0 {
            if let Some(row) = self.tree_visible.get(cur_idx).copied() {
                if row.has_children && !row.expanded {
                    self.expanded.insert(row.id);
                    self.rebuild_tree_visible();
                    self.hover = Hover::None;
                    self.clamp_scrolls();
                    self.invalidate();
                } else if row.expanded {
                    if let Some(child) = self.tree_visible.get(cur_idx + 1).copied() {
                        if child.depth > row.depth {
                            self.focus = FocusPane::Tree;
                            self.select_folder(child.id);
                        }
                    }
                }
            }
        } else if vk == VK_LEFT.0 {
            if let Some(row) = self.tree_visible.get(cur_idx).copied() {
                if row.has_children && row.expanded {
                    self.expanded.remove(&row.id);
                    self.rebuild_tree_visible();
                    self.hover = Hover::None;
                    self.clamp_scrolls();
                    self.invalidate();
                } else if let Some(parent_id) = self
                    .tree
                    .as_ref()
                    .and_then(|t| t.node(row.id))
                    .and_then(|n| n.parent)
                {
                    self.focus = FocusPane::Tree;
                    self.select_folder(parent_id);
                }
            }
        } else if vk == VK_RETURN.0 || vk == VK_SPACE.0 {
            if let Some(row) = self.tree_visible.get(cur_idx).copied() {
                self.focus = FocusPane::Tree;
                self.select_folder(row.id);
            }
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(job) = self.scan_job.take() {
            job.cancel.store(true, Ordering::Release);
        }
        for icon in self.owned_icons.drain(..) {
            unsafe {
                let _ = DestroyIcon(icon);
            }
        }
        // `Fonts` deletes its GDI handles in its own `Drop`.
    }
}

/// Total number of files and folders (including `id` itself) under a node.
fn subtree_counts(tree: &ScanTree, id: NodeId) -> (u64, u64) {
    let mut files = 0u64;
    let mut folders = 0u64;
    let mut stack: Vec<NodeId> = vec![id];
    let mut guard = 0usize;
    while let Some(nid) = stack.pop() {
        guard += 1;
        if guard > MAX_TREE_ROWS {
            break;
        }
        let Some(node) = tree.node(nid) else {
            continue;
        };
        folders = folders.saturating_add(1);
        files = files.saturating_add(node.direct_files);
        for &child in &node.children {
            stack.push(child);
        }
    }
    (files, folders)
}

/// Read the first path from a `WM_DROPFILES` handle and release the drop data.
unsafe fn first_dropped_path(hdrop: HDROP) -> Option<PathBuf> {
    let mut path = None;
    if DragQueryFileW(hdrop, 0xFFFF_FFFF, None) > 0 {
        let len = DragQueryFileW(hdrop, 0, None) as usize;
        if len > 0 {
            let mut buf = vec![0u16; len + 1];
            let copied = DragQueryFileW(hdrop, 0, Some(&mut buf)) as usize;
            if copied > 0 {
                buf.truncate(copied.min(buf.len()));
                path = Some(PathBuf::from(String::from_utf16_lossy(&buf)));
            }
        }
    }
    DragFinish(hdrop);
    path
}
