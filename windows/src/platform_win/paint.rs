//! GDI drawing, palette, fonts, and layout for the Omap main window.
//!
//! Everything in the window is custom drawn into a memory bitmap and blitted
//! to the screen, so the layout helpers here are the single source of truth
//! for both painting and hit testing.

use windows::core::w;
use windows::Win32::Foundation::{COLORREF, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateRoundRectRgn,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, ExtSelectClipRgn, FillRect,
    GetStockObject, GetTextExtentPoint32W, GradientFill, IntersectClipRect, LineTo, MoveToEx,
    Polygon, Polyline, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkMode, SetTextColor,
    BACKGROUND_MODE, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_PATH_ELLIPSIS,
    DT_RIGHT, DT_SINGLELINE, DT_TOP, DT_VCENTER, FF_DONTCARE, FW_BOLD, FW_NORMAL, FW_SEMIBOLD,
    GRADIENT_FILL_RECT_V, GRADIENT_RECT, HBITMAP, HDC, HFONT, HGDIOBJ, NULL_BRUSH, NULL_PEN,
    OUT_DEFAULT_PRECIS, PS_SOLID, RGN_AND, SRCCOPY, TRANSPARENT, TRIVERTEX,
};
use crate::core::format::{format_count, format_percent, format_size};
use crate::core::model::{NodeId, ScanTree};
use crate::core::squarify::{squarify, Rect};
use crate::core::view::{Row, SortColumn, SortDir, SortState};

// ---------------------------------------------------------------------------
// Text format flags (DrawTextW)
// ---------------------------------------------------------------------------

const TF_LEFT: u32 = DT_LEFT.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_NOPREFIX.0;
const TF_RIGHT: u32 = DT_RIGHT.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_NOPREFIX.0;
const TF_CENTER: u32 = DT_CENTER.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_NOPREFIX.0;
const TF_PATH_RIGHT: u32 = DT_RIGHT.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_NOPREFIX.0 | DT_PATH_ELLIPSIS.0;
const TF_TOP_LEFT_ELLIPSIS: u32 = DT_LEFT.0 | DT_TOP.0 | DT_SINGLELINE.0 | DT_NOPREFIX.0 | DT_END_ELLIPSIS.0;
const DT_END: u32 = DT_END_ELLIPSIS.0;

/// Maximum number of individually drawn treemap tiles before the rest are
/// folded into one "smaller items" tile.
pub const MAX_TILES: usize = 48;
const TILE_PALETTE_LEN: usize = 8;

// ---------------------------------------------------------------------------
// Logical pixel helpers
// ---------------------------------------------------------------------------

/// Convert a logical (96 DPI) pixel value to device pixels for `dpi`.
pub fn px(dpi: u32, logical: f64) -> i32 {
    (logical * dpi.max(48) as f64 / 96.0).round() as i32
}

pub fn rect_xywh(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w.max(0), bottom: y + h.max(0) }
}

pub fn rect_w(r: RECT) -> i32 {
    (r.right - r.left).max(0)
}

pub fn rect_h(r: RECT) -> i32 {
    (r.bottom - r.top).max(0)
}

pub fn inset(r: RECT, dx: i32, dy: i32) -> RECT {
    RECT { left: r.left + dx, top: r.top + dy, right: (r.right - dx).max(r.left + dx), bottom: (r.bottom - dy).max(r.top + dy) }
}

pub fn rect_contains(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

/// Colours stored as 0xRRGGBB; converted to `COLORREF` when drawing.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: u32,
    pub panel: u32,
    pub surface: u32,
    pub surface_alt: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub faint: u32,
    pub hover: u32,
    pub selected: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_fg: u32,
    pub danger: u32,
    pub error_bg: u32,
    pub button_bg: u32,
    pub button_hover: u32,
    pub button_border: u32,
    pub button_disabled_bg: u32,
    pub button_disabled_border: u32,
    pub disabled_fg: u32,
    pub header_hover: u32,
    pub track: u32,
    pub thumb: u32,
    pub folder: u32,
    pub folder_back: u32,
    pub file_page: u32,
    pub file_edge: u32,
    pub heart: u32,
    pub icon_button_hover: u32,
    pub scan_bar_bg: u32,
    pub tiles: [u32; TILE_PALETTE_LEN],
    pub tile_smaller: u32,
    pub tile_text: u32,
    pub tile_text_dim: u32,
    pub tile_ring: u32,
}

impl Palette {
    pub fn new(dark: bool) -> Palette {
        if dark {
            Palette {
                dark: true,
                bg: 0x1F1F1F,
                panel: 0x272727,
                surface: 0x2B2B2B,
                surface_alt: 0x323232,
                border: 0x3A3A3A,
                text: 0xF3F3F3,
                muted: 0xB0B0B0,
                faint: 0x8A8A8A,
                hover: 0x333333,
                selected: 0x2D4A63,
                accent: 0x4CC2FF,
                accent_hover: 0x6FD0FF,
                accent_fg: 0x061B24,
                danger: 0xFF99A4,
                error_bg: 0x3A2426,
                button_bg: 0x2D2D2D,
                button_hover: 0x383838,
                button_border: 0x444444,
                button_disabled_bg: 0x262626,
                button_disabled_border: 0x303030,
                disabled_fg: 0x6B6B6B,
                header_hover: 0x343434,
                track: 0x222222,
                thumb: 0x4E4E4E,
                folder: 0xF2B450,
                folder_back: 0xD9972B,
                file_page: 0x3D434C,
                file_edge: 0x8A93A0,
                heart: 0xFF6B81,
                icon_button_hover: 0x363636,
                scan_bar_bg: 0x333333,
                tiles: [0x0A84FF, 0xF08A0C, 0x2FB653, 0xE5484D, 0xA85CE0, 0x0E9AB5, 0x5B67E0, 0xE0407A],
                tile_smaller: 0x4A4A50,
                tile_text: 0xFFFFFF,
                tile_text_dim: 0xF2F2F2,
                tile_ring: 0xFFFFFF,
            }
        } else {
            Palette {
                dark: false,
                bg: 0xF3F3F3,
                panel: 0xFAFAFA,
                surface: 0xFFFFFF,
                surface_alt: 0xF0F0F0,
                border: 0xDCDCDC,
                text: 0x1A1A1A,
                muted: 0x5E5E5E,
                faint: 0x7A7A7A,
                hover: 0xEBEBEB,
                selected: 0xD6E9F8,
                accent: 0x0F6CBD,
                accent_hover: 0x1A7AD0,
                accent_fg: 0xFFFFFF,
                danger: 0xB42318,
                error_bg: 0xFBE9E7,
                button_bg: 0xFFFFFF,
                button_hover: 0xECECEC,
                button_border: 0xCFCFCF,
                button_disabled_bg: 0xF6F6F6,
                button_disabled_border: 0xE4E4E4,
                disabled_fg: 0xA2A2A2,
                header_hover: 0xF0F0F0,
                track: 0xEDEDED,
                thumb: 0xC2C2C2,
                folder: 0xE9A33A,
                folder_back: 0xCF8A22,
                file_page: 0xFFFFFF,
                file_edge: 0xA9B0BA,
                heart: 0xE02D4F,
                icon_button_hover: 0xE3E3E3,
                scan_bar_bg: 0xE4E4E4,
                tiles: [0x0A84FF, 0xE8770A, 0x2DA44E, 0xE5354F, 0x9B4DE0, 0x0E8FA8, 0x4F5BD5, 0xD63384],
                tile_smaller: 0x9B9BA3,
                tile_text: 0xFFFFFF,
                tile_text_dim: 0xF5F5F5,
                tile_ring: 0xFFFFFF,
            }
        }
    }
}

fn cref(v: u32) -> COLORREF {
    COLORREF(((v & 0xFF) << 16) | (v & 0xFF00) | ((v >> 16) & 0xFF))
}

fn mix(a: u32, b: u32, t: f64) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| -> u32 {
        let ca = ((a >> shift) & 0xFF) as f64;
        let cb = ((b >> shift) & 0xFF) as f64;
        ((ca + (cb - ca) * t).round() as u32).min(255) << shift
    };
    ch(16) | ch(8) | ch(0)
}

// ---------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------

/// Font set for one DPI. Deleting the handles happens in `Drop`.
pub struct Fonts {
    pub normal: HFONT,
    pub semibold: HFONT,
    pub small: HFONT,
    pub small_semibold: HFONT,
    pub heading: HFONT,
    pub title: HFONT,
    pub tagline: HFONT,
}

fn make_font(size_px: f64, weight: u32, dpi: u32) -> HFONT {
    let height = -((size_px * dpi.max(48) as f64 / 96.0).round().max(1.0) as i32);
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Segoe UI"),
        )
    }
}

impl Fonts {
    pub fn new(dpi: u32) -> Fonts {
        let dpi = dpi.max(48);
        Fonts {
            normal: make_font(13.0, FW_NORMAL.0, dpi),
            semibold: make_font(13.0, FW_SEMIBOLD.0, dpi),
            small: make_font(12.0, FW_NORMAL.0, dpi),
            small_semibold: make_font(11.5, FW_SEMIBOLD.0, dpi),
            heading: make_font(16.0, FW_SEMIBOLD.0, dpi),
            title: make_font(34.0, FW_BOLD.0, dpi),
            tagline: make_font(16.0, FW_NORMAL.0, dpi),
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        let handles = [self.normal, self.semibold, self.small, self.small_semibold, self.heading, self.title, self.tagline];
        for font in handles {
            if !font.0.is_null() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(font.0));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// GDI wrapper
// ---------------------------------------------------------------------------

/// Thin, safe wrappers around the handful of GDI calls the UI needs. Every
/// helper creates its own GDI objects, selects them, draws, restores the old
/// objects and deletes what it created.
#[derive(Clone, Copy)]
pub struct Gfx {
    pub hdc: HDC,
}

impl Gfx {
    fn with_fill_stroke(&self, fill: Option<u32>, border: Option<(u32, i32)>, draw: impl FnOnce(HDC)) {
        if self.hdc.0.is_null() {
            return;
        }
        unsafe {
            let (brush, brush_owned) = match fill {
                Some(color) => {
                    let b = CreateSolidBrush(cref(color));
                    (HGDIOBJ(b.0), true)
                }
                None => (GetStockObject(NULL_BRUSH), false),
            };
            let (pen, pen_owned) = match border {
                Some((color, width)) => {
                    let p = CreatePen(PS_SOLID, width.max(1), cref(color));
                    (HGDIOBJ(p.0), true)
                }
                None => (GetStockObject(NULL_PEN), false),
            };
            if !brush.0.is_null() && !pen.0.is_null() {
                let old_brush = SelectObject(self.hdc, brush);
                let old_pen = SelectObject(self.hdc, pen);
                draw(self.hdc);
                SelectObject(self.hdc, old_brush);
                SelectObject(self.hdc, old_pen);
            }
            if brush_owned && !brush.0.is_null() {
                let _ = DeleteObject(brush);
            }
            if pen_owned && !pen.0.is_null() {
                let _ = DeleteObject(pen);
            }
        }
    }

    pub fn rect(&self, r: RECT, color: u32) {
        if r.right <= r.left || r.bottom <= r.top || self.hdc.0.is_null() {
            return;
        }
        unsafe {
            let brush = CreateSolidBrush(cref(color));
            if brush.0.is_null() {
                return;
            }
            let _ = FillRect(self.hdc, &r, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
    }

    pub fn round_rect(&self, r: RECT, radius: i32, fill: Option<u32>, border: Option<(u32, i32)>) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        let max_radius = ((r.right - r.left).min(r.bottom - r.top)) / 2;
        let radius = radius.clamp(0, max_radius.max(0));
        self.with_fill_stroke(fill, border, |hdc| unsafe {
            let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
        });
    }

    pub fn ellipse(&self, r: RECT, fill: Option<u32>, border: Option<(u32, i32)>) {
        if r.right <= r.left || r.bottom <= r.top {
            return;
        }
        self.with_fill_stroke(fill, border, |hdc| unsafe {
            let _ = Ellipse(hdc, r.left, r.top, r.right, r.bottom);
        });
    }

    pub fn line(&self, x1: i32, y1: i32, x2: i32, y2: i32, color: u32, width: i32) {
        if self.hdc.0.is_null() {
            return;
        }
        unsafe {
            let pen = CreatePen(PS_SOLID, width.max(1), cref(color));
            if pen.0.is_null() {
                return;
            }
            let old = SelectObject(self.hdc, HGDIOBJ(pen.0));
            let _ = MoveToEx(self.hdc, x1, y1, None);
            let _ = LineTo(self.hdc, x2, y2);
            SelectObject(self.hdc, old);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }

    /// Filled polygon (no outline).
    pub fn poly(&self, pts: &[POINT], color: u32) {
        if pts.len() < 3 || self.hdc.0.is_null() {
            return;
        }
        unsafe {
            let brush = CreateSolidBrush(cref(color));
            if brush.0.is_null() {
                return;
            }
            let old_brush = SelectObject(self.hdc, HGDIOBJ(brush.0));
            let null_pen = GetStockObject(NULL_PEN);
            let old_pen = SelectObject(self.hdc, null_pen);
            let _ = Polygon(self.hdc, pts);
            SelectObject(self.hdc, old_pen);
            SelectObject(self.hdc, old_brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
    }

    /// Open polyline stroke.
    pub fn polyline(&self, pts: &[POINT], color: u32, width: i32) {
        if pts.len() < 2 || self.hdc.0.is_null() {
            return;
        }
        unsafe {
            let pen = CreatePen(PS_SOLID, width.max(1), cref(color));
            if pen.0.is_null() {
                return;
            }
            let old = SelectObject(self.hdc, HGDIOBJ(pen.0));
            let _ = Polyline(self.hdc, pts);
            SelectObject(self.hdc, old);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }

    /// Draw single- or multi-line text clipped to `r`.
    pub fn text(&self, text: &str, mut r: RECT, font: HFONT, color: u32, flags: u32) -> i32 {
        if text.is_empty() || r.right <= r.left || r.bottom <= r.top || self.hdc.0.is_null() {
            return 0;
        }
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let old_font = SelectObject(self.hdc, HGDIOBJ(font.0));
            let old_color = SetTextColor(self.hdc, cref(color));
            let old_mode = SetBkMode(self.hdc, TRANSPARENT);
            let result = DrawTextW(self.hdc, &mut wide, &mut r, DRAW_TEXT_FORMAT(flags));
            SetBkMode(self.hdc, BACKGROUND_MODE(old_mode as u32));
            SetTextColor(self.hdc, old_color);
            SelectObject(self.hdc, old_font);
            result
        }
    }

    /// Width in device pixels of `text` rendered with `font`.
    pub fn text_width(&self, text: &str, font: HFONT) -> i32 {
        let wide: Vec<u16> = text.encode_utf16().collect();
        if wide.is_empty() || self.hdc.0.is_null() {
            return 0;
        }
        unsafe {
            let old_font = SelectObject(self.hdc, HGDIOBJ(font.0));
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(self.hdc, &wide, &mut size);
            SelectObject(self.hdc, old_font);
            size.cx.max(0)
        }
    }

    /// Save the DC state (clip region, selected objects, colours). Returns 0 on failure.
    pub fn save(&self) -> i32 {
        if self.hdc.0.is_null() {
            0
        } else {
            unsafe { SaveDC(self.hdc) }
        }
    }

    pub fn restore(&self, saved: i32) {
        if saved != 0 && !self.hdc.0.is_null() {
            unsafe {
                let _ = RestoreDC(self.hdc, saved);
            }
        }
    }

    /// Intersect the current clip region with `r` (combine with `save`/`restore`).
    pub fn clip(&self, r: RECT) {
        if self.hdc.0.is_null() {
            return;
        }
        unsafe {
            let _ = IntersectClipRect(self.hdc, r.left, r.top, r.right, r.bottom);
        }
    }
}

// ---------------------------------------------------------------------------
// Double buffering
// ---------------------------------------------------------------------------

/// Off-screen bitmap + memory DC for flicker-free painting. Restores and
/// deletes its GDI objects on drop.
pub struct BackBuffer {
    target: HDC,
    mem: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    w: i32,
    h: i32,
}

impl BackBuffer {
    pub fn new(target: HDC, w: i32, h: i32) -> Option<BackBuffer> {
        if w <= 0 || h <= 0 || target.0.is_null() {
            return None;
        }
        unsafe {
            let mem = CreateCompatibleDC(Some(target));
            if mem.0.is_null() {
                return None;
            }
            let bmp = CreateCompatibleBitmap(target, w, h);
            if bmp.0.is_null() {
                let _ = DeleteDC(mem);
                return None;
            }
            let old_bmp = SelectObject(mem, HGDIOBJ(bmp.0));
            Some(BackBuffer { target, mem, bmp, old_bmp, w, h })
        }
    }

    pub fn blit(&self) {
        unsafe {
            let _ = BitBlt(self.target, 0, 0, self.w, self.h, Some(self.mem), 0, 0, SRCCOPY);
        }
    }
}

impl Drop for BackBuffer {
    fn drop(&mut self) {
        unsafe {
            if !self.mem.0.is_null() {
                SelectObject(self.mem, self.old_bmp);
                let _ = DeleteDC(self.mem);
            }
            if !self.bmp.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// UI state enums / structs shared with the controller
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Welcome,
    Scanning,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BtnId {
    #[default]
    ChooseFolder,
    Rescan,
    Stop,
    Reveal,
    Recycle,
    HomeFolder,
    SystemDrive,
    /// Heart button: opens the Support Omap page in the default browser.
    Support,
    /// Folder history navigation.
    NavBack,
    NavForward,
    NavUp,
}

/// Folder history availability, shared by hit testing and painting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavState {
    pub can_back: bool,
    pub can_forward: bool,
    pub can_up: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hover {
    #[default]
    None,
    Button(BtnId),
    Header(SortColumn),
    TableRow(usize),
    TreeRow(usize),
    Tile(usize),
}

/// One visible row of the folder tree (pre-order over expanded nodes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub id: NodeId,
    pub depth: usize,
    pub has_children: bool,
    pub expanded: bool,
}

/// Whether a button performs its action in the given state.
pub fn button_enabled(
    id: BtnId,
    phase: Phase,
    has_tree: bool,
    has_root: bool,
    has_selection: bool,
    stopping: bool,
    nav: NavState,
) -> bool {
    match id {
        BtnId::ChooseFolder | BtnId::Support => true,
        BtnId::HomeFolder | BtnId::SystemDrive => phase == Phase::Welcome,
        BtnId::Rescan => phase == Phase::Ready && has_root,
        BtnId::Stop => phase == Phase::Scanning && !stopping,
        BtnId::Reveal => phase == Phase::Ready && has_tree,
        BtnId::Recycle => phase == Phase::Ready && has_tree && has_selection,
        BtnId::NavBack => phase == Phase::Ready && nav.can_back,
        BtnId::NavForward => phase == Phase::Ready && nav.can_forward,
        BtnId::NavUp => phase == Phase::Ready && nav.can_up,
    }
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
pub struct LayoutButton {
    pub id: BtnId,
    pub rect: RECT,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WelcomeLayout {
    pub mark: RECT,
    pub title: RECT,
    pub tagline: RECT,
    pub subtitle: RECT,
    pub error: RECT,
    pub hint: RECT,
    pub license: RECT,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScanLayout {
    pub mark: RECT,
    pub title: RECT,
    pub path: RECT,
    pub counts: RECT,
    pub bytes: RECT,
    pub bar: RECT,
    pub stop: RECT,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Columns {
    pub name: RECT,
    pub size: RECT,
    pub pct: RECT,
    pub items: RECT,
}

#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub w: i32,
    pub h: i32,
    pub dpi: u32,
    pub phase: Phase,
    pub status: RECT,
    /// Icon-only Support heart button, top-right on every screen.
    pub support_button: RECT,
    pub toolbar: RECT,
    pub toolbar_sep: RECT,
    pub toolbar_buttons: Vec<LayoutButton>,
    pub welcome_buttons: Vec<LayoutButton>,
    pub welcome: WelcomeLayout,
    pub scan: ScanLayout,
    pub sidebar: RECT,
    pub tree_viewport: RECT,
    pub table: RECT,
    pub table_header: RECT,
    pub table_viewport: RECT,
    pub columns: Columns,
    pub treemap: RECT,
    pub treemap_header: RECT,
    pub treemap_viewport: RECT,
}

pub struct LayoutInput<'a> {
    pub w: i32,
    pub h: i32,
    pub dpi: u32,
    pub phase: Phase,
    pub has_error: bool,
    pub drive_label: Option<&'a str>,
}

pub fn compute_layout(inp: &LayoutInput) -> Layout {
    let dpi = inp.dpi.max(48);
    let w = inp.w.max(1);
    let h = inp.h.max(1);
    let mut layout = Layout { w, h, dpi, phase: inp.phase, ..Layout::default() };
    layout.status = RECT { left: 0, top: (h - px(dpi, 28.0)).max(0), right: w, bottom: h };
    // The Support heart lives in the top-right corner of every screen; in the
    // Ready phase it lines up with the toolbar buttons.
    let support_sz = px(dpi, 32.0);
    let support_margin = px(dpi, 12.0);
    layout.support_button = rect_xywh(
        (w - support_margin - support_sz).max(support_margin),
        px(dpi, 9.0),
        support_sz,
        support_sz,
    );
    match inp.phase {
        Phase::Welcome => layout_welcome(&mut layout, inp),
        Phase::Scanning => layout_scanning(&mut layout),
        Phase::Ready => layout_ready(&mut layout),
    }
    layout
}

fn layout_welcome(layout: &mut Layout, inp: &LayoutInput) {
    let dpi = layout.dpi;
    let w = layout.w;
    let p = |v: f64| px(dpi, v);
    let cx = w / 2;

    // Licence line pinned above the status bar (plain text, not interactive).
    let status_top = layout.status.top;
    let license_h = p(16.0);
    let license_top = status_top - p(14.0) - license_h;
    let license = RECT { left: p(16.0), top: license_top, right: (w - p(16.0)).max(p(16.0)), bottom: license_top + license_h };
    let region_bottom = (license_top - p(10.0)).max(0);

    // Buttons: wrap into a column on narrow windows.
    let btn_h = p(42.0);
    let gap = p(10.0);
    let mut specs: Vec<(BtnId, i32)> = vec![(BtnId::ChooseFolder, p(188.0)), (BtnId::HomeFolder, p(154.0))];
    if inp.drive_label.is_some() {
        specs.push((BtnId::SystemDrive, p(176.0)));
    }
    let row_w: i32 = specs.iter().map(|s| s.1).sum::<i32>() + gap * (specs.len() as i32 - 1).max(0);
    let stack = w - p(56.0) < row_w;
    let buttons_h = if stack {
        specs.len() as i32 * btn_h + gap * (specs.len() as i32 - 1).max(0)
    } else {
        btn_h
    };

    let mark_sz = p(76.0);
    let title_h = p(46.0);
    let tag_h = p(24.0);
    let sub_h = p(20.0);
    let hint_h = p(18.0);
    let err_h = p(30.0);
    let g_mark = p(18.0);
    let g_tag = p(8.0);
    let g_err = if inp.has_error { p(16.0) + err_h } else { 0 };
    let g_buttons = p(26.0);
    let g_hint = p(14.0);
    let total = mark_sz + g_mark + title_h + tag_h + g_tag + sub_h + g_err + g_buttons + buttons_h + g_hint + hint_h;
    let mut y = ((region_bottom - total) / 2).max(0);

    let mut wl = WelcomeLayout::default();
    wl.mark = rect_xywh(cx - mark_sz / 2, y, mark_sz, mark_sz);
    y += mark_sz + g_mark;
    wl.title = RECT { left: p(24.0), top: y, right: (w - p(24.0)).max(p(24.0)), bottom: y + title_h };
    y += title_h;
    wl.tagline = RECT { left: p(24.0), top: y, right: (w - p(24.0)).max(p(24.0)), bottom: y + tag_h };
    y += tag_h + g_tag;
    wl.subtitle = RECT { left: p(24.0), top: y, right: (w - p(24.0)).max(p(24.0)), bottom: y + sub_h };
    y += sub_h;
    if inp.has_error {
        y += p(16.0);
        let ew = p(520.0).min((w - p(40.0)).max(p(160.0))).max(p(160.0));
        wl.error = rect_xywh(cx - ew / 2, y, ew, err_h);
        y += err_h;
    }
    y += g_buttons;

    let mut buttons = Vec::with_capacity(specs.len());
    if stack {
        let col_w = specs.iter().map(|s| s.1).max().unwrap_or(0).min((w - p(32.0)).max(p(80.0)));
        let bx = cx - col_w / 2;
        for (i, (id, bw)) in specs.iter().enumerate() {
            let bw = (*bw).min(col_w);
            let left = bx + (col_w - bw) / 2;
            buttons.push(LayoutButton { id: *id, rect: rect_xywh(left, y, bw, btn_h) });
            if i + 1 < specs.len() {
                y += btn_h + gap;
            }
        }
        y += btn_h;
    } else {
        let mut bx = cx - row_w / 2;
        for (id, bw) in &specs {
            buttons.push(LayoutButton { id: *id, rect: rect_xywh(bx, y, *bw, btn_h) });
            bx += *bw + gap;
        }
        y += btn_h;
    }
    y += g_hint;
    wl.hint = RECT { left: p(24.0), top: y, right: (w - p(24.0)).max(p(24.0)), bottom: y + hint_h };
    wl.license = license;
    layout.welcome_buttons = buttons;
    layout.welcome = wl;
}

fn layout_scanning(layout: &mut Layout) {
    let dpi = layout.dpi;
    let w = layout.w;
    let p = |v: f64| px(dpi, v);
    let cx = w / 2;
    let mark_sz = p(60.0);
    let title_h = p(28.0);
    let path_h = p(20.0);
    let counts_h = p(26.0);
    let bytes_h = p(18.0);
    let bar_h = p(6.0);
    let btn_h = p(38.0);
    let g_mark = p(16.0);
    let g_title = p(2.0);
    let g_path = p(16.0);
    let g_counts = p(2.0);
    let g_bytes = p(18.0);
    let g_bar = p(22.0);
    let total = mark_sz + g_mark + title_h + g_title + path_h + g_path + counts_h + g_counts + bytes_h + g_bytes + bar_h + g_bar + btn_h;
    let avail = layout.status.top.max(0);
    let mut y = ((avail - total) / 2).max(0);

    let mut sl = ScanLayout::default();
    sl.mark = rect_xywh(cx - mark_sz / 2, y, mark_sz, mark_sz);
    y += mark_sz + g_mark;
    sl.title = RECT { left: p(24.0), top: y, right: (w - p(24.0)).max(p(24.0)), bottom: y + title_h };
    y += title_h + g_title;
    let path_w = p(620.0).min((w - p(48.0)).max(p(120.0)));
    sl.path = rect_xywh(cx - path_w / 2, y, path_w, path_h);
    y += path_h + g_path;
    let counts_w = p(480.0).min((w - p(48.0)).max(p(120.0)));
    sl.counts = rect_xywh(cx - counts_w / 2, y, counts_w, counts_h);
    y += counts_h + g_counts;
    let bytes_w = p(380.0).min((w - p(48.0)).max(p(120.0)));
    sl.bytes = rect_xywh(cx - bytes_w / 2, y, bytes_w, bytes_h);
    y += bytes_h + g_bytes;
    let bar_w = p(380.0).min((w - p(80.0)).max(p(120.0)));
    sl.bar = rect_xywh(cx - bar_w / 2, y, bar_w, bar_h);
    y += bar_h + g_bar;
    let stop_w = p(108.0);
    sl.stop = rect_xywh(cx - stop_w / 2, y, stop_w, btn_h);
    layout.scan = sl;
}

fn layout_ready(layout: &mut Layout) {
    let dpi = layout.dpi;
    let w = layout.w;
    let p = |v: f64| px(dpi, v);

    // Toolbar ---------------------------------------------------------------
    let tb_h = p(50.0);
    layout.toolbar = RECT { left: 0, top: 0, right: w, bottom: tb_h };
    let bh = p(32.0);
    let by = (tb_h - bh) / 2;
    let gap = p(6.0);
    let mut x = p(14.0) + p(24.0) + p(8.0) + p(56.0) + p(8.0);
    // Compact icon-only folder history buttons.
    let nav_sz = bh;
    for id in [BtnId::NavBack, BtnId::NavForward, BtnId::NavUp] {
        layout.toolbar_buttons.push(LayoutButton { id, rect: rect_xywh(x, by, nav_sz, bh) });
        x += nav_sz + p(4.0);
    }
    x += p(2.0);
    for (id, wl) in [(BtnId::ChooseFolder, 112.0), (BtnId::Rescan, 86.0), (BtnId::Stop, 68.0)] {
        let bw = p(wl);
        layout.toolbar_buttons.push(LayoutButton { id, rect: rect_xywh(x, by, bw, bh) });
        x += bw + gap;
    }
    x -= gap;
    let sep_gap = p(9.0);
    let sep_w = p(1.0).max(1);
    x += sep_gap;
    layout.toolbar_sep = RECT { left: x, top: p(10.0), right: x + sep_w, bottom: tb_h - p(10.0) };
    x += sep_w + sep_gap;
    for (id, wl) in [(BtnId::Reveal, 82.0), (BtnId::Recycle, 88.0)] {
        let bw = p(wl);
        layout.toolbar_buttons.push(LayoutButton { id, rect: rect_xywh(x, by, bw, bh) });
        x += bw + gap;
    }

    // Content area -----------------------------------------------------------
    let m = p(12.0);
    let top = tb_h + p(8.0);
    let bottom = (layout.status.top - p(10.0)).max(top);
    let content = RECT { left: m, top, right: (w - m).max(m), bottom };
    let cw = rect_w(content);
    let ch = rect_h(content);

    let sb_w = (((cw as f64) * 0.24).round() as i32).clamp(p(230.0), p(320.0)).min(cw);
    layout.sidebar = rect_xywh(content.left, content.top, sb_w, ch);
    let tree_header_h = p(32.0);
    let vp_top = layout.sidebar.top + 1 + tree_header_h;
    layout.tree_viewport = RECT {
        left: layout.sidebar.left + 1,
        top: vp_top,
        right: (layout.sidebar.right - 1).max(layout.sidebar.left + 2),
        bottom: (layout.sidebar.bottom - 1 - p(4.0)).max(vp_top),
    };

    let rx = layout.sidebar.right + m;
    let rw = rect_w(content) - sb_w - m;
    let rw = rw.max(0);
    let gap_y = p(12.0);
    let avail_h = (ch - gap_y).max(0);
    let min_table = p(140.0).min(avail_h);
    let max_table = (avail_h - p(120.0)).max(min_table);
    let table_h = (((avail_h as f64) * 0.56).round() as i32).clamp(min_table, max_table);
    layout.table = rect_xywh(rx, content.top, rw, table_h);
    layout.treemap = rect_xywh(rx, layout.table.bottom + gap_y, rw, avail_h - table_h);

    // Table internals ----------------------------------------------------------
    let th = p(32.0);
    let inner_left = layout.table.left + 1;
    let inner_right = (layout.table.right - 1).max(inner_left);
    layout.table_header = RECT { left: inner_left, top: layout.table.top + 1, right: inner_right, bottom: layout.table.top + 1 + th };
    layout.table_viewport = RECT {
        left: inner_left,
        top: layout.table_header.bottom,
        right: inner_right,
        bottom: (layout.table.bottom - 1).max(layout.table_header.bottom),
    };
    let pad = p(10.0);
    // Right padding leaves room for the slim scrollbar inside the table panel.
    let pad_right = p(16.0);
    let x0 = layout.table_header.left + pad;
    let x1 = (layout.table_header.right - pad_right).max(x0);
    let usable = (x1 - x0).max(0);
    let mut size_w = p(104.0);
    let mut pct_w = p(148.0);
    let mut items_w = p(74.0);
    let fixed = size_w + pct_w + items_w;
    let min_name = p(96.0).min(usable / 2);
    if usable < min_name + fixed && fixed > 0 {
        let room = ((usable - min_name).max(0) as f64 / fixed as f64).clamp(0.0, 1.0);
        size_w = ((size_w as f64) * room).round() as i32;
        pct_w = ((pct_w as f64) * room).round() as i32;
        items_w = ((items_w as f64) * room).round() as i32;
    }
    let name_w = (usable - size_w - pct_w - items_w).max(0);
    let cs = x0 + name_w;
    let cp = cs + size_w;
    let ci = cp + pct_w;
    let htop = layout.table_header.top;
    let hbot = layout.table_header.bottom;
    layout.columns = Columns {
        name: RECT { left: x0, top: htop, right: cs, bottom: hbot },
        size: RECT { left: cs, top: htop, right: cp, bottom: hbot },
        pct: RECT { left: cp, top: htop, right: ci, bottom: hbot },
        items: RECT { left: ci, top: htop, right: x1.max(ci), bottom: hbot },
    };

    // Treemap internals --------------------------------------------------------
    let tmh = p(28.0);
    let tm_left = layout.treemap.left + 1;
    let tm_right = (layout.treemap.right - 1).max(tm_left);
    layout.treemap_header = RECT { left: tm_left, top: layout.treemap.top + 1, right: tm_right, bottom: layout.treemap.top + 1 + tmh };
    let ipad = p(10.0);
    let vp_left = tm_left + ipad;
    let vp_right = (tm_right - ipad).max(vp_left);
    let vp_bottom = (layout.treemap.bottom - 1 - ipad).max(layout.treemap_header.bottom);
    layout.treemap_viewport = RECT { left: vp_left, top: layout.treemap_header.bottom, right: vp_right, bottom: vp_bottom };
}

/// Horizontal hit zone (in client coordinates) that toggles a tree row's
/// chevron for a node at `depth`. Sits between the indent and the folder icon.
pub fn tree_chevron_zone(layout: &Layout, dpi: u32, depth: usize) -> (i32, i32) {
    let left = layout.tree_viewport.left + px(dpi, 8.0) + depth as i32 * px(dpi, 14.0);
    (left, left + px(dpi, 15.0))
}

// ---------------------------------------------------------------------------
// Treemap tiles
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct TileHit {
    /// Outer rect in client coordinates (includes the 1px gap around tiles).
    pub rect: RECT,
    /// Index into the table `rows`; `None` for the aggregated "smaller items" tile.
    pub row_index: Option<usize>,
    pub name: String,
    pub size: u64,
    /// Number of table rows represented by this tile.
    pub count: u64,
    pub color_index: usize,
}

/// Squarified treemap tiles for the current folder rows inside `viewport`.
/// Rows are placed largest first regardless of the table's sort order; only
/// the top `MAX_TILES` get individual tiles and the remainder is aggregated.
pub fn compute_tiles(rows: &[Row], viewport: RECT) -> Vec<TileHit> {
    let vw = rect_w(viewport);
    let vh = rect_h(viewport);
    if vw <= 2 || vh <= 2 || rows.is_empty() {
        return Vec::new();
    }
    let mut order: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.size > 0)
        .map(|(i, _)| i)
        .collect();
    if order.is_empty() {
        return Vec::new();
    }
    order.sort_by(|&a, &b| rows[b].size.cmp(&rows[a].size).then_with(|| rows[a].name.cmp(&rows[b].name)));

    let take = order.len().min(MAX_TILES);
    let mut tiles: Vec<TileHit> = Vec::with_capacity(take + 1);
    let mut areas: Vec<f64> = Vec::with_capacity(take + 1);
    for (slot, &row_index) in order[..take].iter().enumerate() {
        let row = &rows[row_index];
        tiles.push(TileHit {
            rect: RECT::default(),
            row_index: Some(row_index),
            name: row.name.clone(),
            size: row.size,
            count: 1,
            color_index: slot,
        });
        areas.push(row.size as f64);
    }
    if order.len() > take {
        let mut sum: u64 = 0;
        let mut count: u64 = 0;
        for &row_index in &order[take..] {
            sum = sum.saturating_add(rows[row_index].size);
            count += 1;
        }
        if sum > 0 && count > 0 {
            let slot = tiles.len();
            tiles.push(TileHit {
                rect: RECT::default(),
                row_index: None,
                name: "smaller items".to_string(),
                size: sum,
                count,
                color_index: slot,
            });
            areas.push(sum as f64);
        }
    }

    let bounds = Rect::new(viewport.left as f64, viewport.top as f64, vw as f64, vh as f64);
    let rects = squarify(&areas, bounds);
    if rects.len() != tiles.len() {
        return Vec::new();
    }
    for (tile, r) in tiles.iter_mut().zip(rects.into_iter()) {
        if !r.x.is_finite() || !r.y.is_finite() || !r.w.is_finite() || !r.h.is_finite() || r.w <= 0.0 || r.h <= 0.0 {
            continue;
        }
        let l = (r.x.round() as i32).max(viewport.left);
        let t = (r.y.round() as i32).max(viewport.top);
        let rr = ((r.x + r.w).round() as i32).min(viewport.right);
        let bb = ((r.y + r.h).round() as i32).min(viewport.bottom);
        tile.rect = RECT { left: l, top: t, right: rr.max(l), bottom: bb.max(t) };
    }
    tiles.retain(|t| t.rect.right > t.rect.left && t.rect.bottom > t.rect.top);
    tiles
}

// ---------------------------------------------------------------------------
// Paint state and entry point
// ---------------------------------------------------------------------------

pub struct PaintState<'a> {
    pub w: i32,
    pub h: i32,
    pub dpi: u32,
    pub palette: &'a Palette,
    pub fonts: &'a Fonts,
    pub phase: Phase,
    pub tree: Option<&'a ScanTree>,
    pub tree_visible: &'a [TreeRow],
    pub current_folder: NodeId,
    pub selected_node: Option<NodeId>,
    pub rows: &'a [Row],
    pub sort: SortState,
    pub selected_row: Option<usize>,
    pub hover: Hover,
    pub sidebar_scroll: i32,
    pub table_scroll: i32,
    pub status_left: &'a str,
    pub status_right: &'a str,
    pub error_msg: Option<&'a str>,
    pub scan_path: &'a str,
    pub scan_files: u64,
    pub scan_folders: u64,
    pub scan_bytes: u64,
    pub scan_cancelling: bool,
    pub scan_elapsed_ms: u64,
    pub drive_label: Option<&'a str>,
    pub load_error: Option<&'a str>,
    pub nav: NavState,
}

/// Paint the whole window into `target` using double buffering when possible.
pub fn paint(target: HDC, state: &PaintState, layout: &Layout) {
    if let Some(buf) = BackBuffer::new(target, state.w, state.h) {
        let g = Gfx { hdc: buf.mem };
        draw_all(&g, state, layout);
        buf.blit();
    } else {
        let g = Gfx { hdc: target };
        draw_all(&g, state, layout);
    }
}

fn draw_all(g: &Gfx, st: &PaintState, layout: &Layout) {
    g.rect(rect_xywh(0, 0, st.w, st.h), st.palette.bg);
    match st.phase {
        Phase::Welcome => draw_welcome(g, st, layout),
        Phase::Scanning => draw_scanning(g, st, layout),
        Phase::Ready => {
            if let Some(tree) = st.tree {
                draw_ready(g, st, layout, tree);
            } else {
                draw_welcome(g, st, layout);
            }
        }
    }
    draw_support_button(g, st, layout);
    draw_status(g, st, layout);
}

// ---------------------------------------------------------------------------
// Status bar
// ---------------------------------------------------------------------------

fn draw_status(g: &Gfx, st: &PaintState, layout: &Layout) {
    let status = layout.status;
    if rect_h(status) <= 0 || rect_w(status) <= 0 {
        return;
    }
    let dpi = st.dpi;
    let pal = st.palette;
    let pad = px(dpi, 14.0);
    let half = rect_w(status) * 55 / 100;
    let left = RECT { left: status.left + pad, top: status.top, right: status.left + half, bottom: status.bottom };
    g.text(st.status_left, left, st.fonts.small, pal.muted, TF_LEFT | DT_END);
    let right = RECT { left: left.right + px(dpi, 8.0), top: status.top, right: (status.right - pad).max(left.right + px(dpi, 8.0)), bottom: status.bottom };
    g.text(st.status_right, right, st.fonts.small, pal.faint, TF_PATH_RIGHT);
}

// ---------------------------------------------------------------------------
// App mark (the rounded blue treemap glyph)
// ---------------------------------------------------------------------------

/// Draw the Omap mark (blue gradient rounded square with white treemap blocks).
pub fn draw_mark(g: &Gfx, r: RECT, _dpi: u32) {
    let w = rect_w(r);
    let h = rect_h(r);
    if w <= 0 || h <= 0 {
        return;
    }
    let size = w.min(h);
    let x = r.left + (w - size) / 2;
    let y = r.top + (h - size) / 2;
    let radius = (((size as f64) * 0.22).round() as i32).max(1).min((size / 2).max(1));

    // Gradient fill clipped to a rounded square.
    let mut painted = false;
    if !g.hdc.0.is_null() {
        unsafe {
            let saved = SaveDC(g.hdc);
            if saved != 0 {
                let rgn = CreateRoundRectRgn(x, y, x + size + 1, y + size + 1, radius * 2, radius * 2);
                if !rgn.0.is_null() {
                    let _ = ExtSelectClipRgn(g.hdc, Some(rgn), RGN_AND);
                    let verts = [
                        TRIVERTEX { x, y, Red: 0x5A00, Green: 0xB600, Blue: 0xFF00, Alpha: 0 },
                        TRIVERTEX { x: x + size, y: y + size, Red: 0x0A00, Green: 0x6900, Blue: 0xFF00, Alpha: 0 },
                    ];
                    let mesh = GRADIENT_RECT { UpperLeft: 0, LowerRight: 1 };
                    let _ = GradientFill(g.hdc, &verts, &mesh as *const GRADIENT_RECT as *const core::ffi::c_void, 1, GRADIENT_FILL_RECT_V);
                    let _ = RestoreDC(g.hdc, saved);
                    let _ = DeleteObject(HGDIOBJ(rgn.0));
                    painted = true;
                } else {
                    let _ = RestoreDC(g.hdc, saved);
                }
            }
        }
    }
    if !painted {
        g.round_rect(rect_xywh(x, y, size, size), radius, Some(0x1B86FF), None);
    }

    let block = |fx: f64, fy: f64, fw: f64, fh: f64| -> RECT {
        let l = x + (fx * size as f64).round() as i32;
        let t = y + (fy * size as f64).round() as i32;
        let rr = x + ((fx + fw) * size as f64).round() as i32;
        let bb = y + ((fy + fh) * size as f64).round() as i32;
        RECT { left: l, top: t, right: rr.max(l + 1), bottom: bb.max(t + 1) }
    };
    let br = |f: f64| -> i32 { ((f * size as f64).round() as i32).max(1) };
    // Large left block, smaller right column blocks (matches assets/omap.ico).
    g.round_rect(block(0.235, 0.24, 0.30, 0.50), br(0.035), Some(0xFFFFFF), None);
    g.round_rect(block(0.565, 0.24, 0.205, 0.26), br(0.032), Some(0xD3E8FF), None);
    g.round_rect(block(0.565, 0.54, 0.09, 0.195), br(0.026), Some(0x7FC2FF), None);
    g.round_rect(block(0.68, 0.54, 0.09, 0.195), br(0.026), Some(0xFFFFFF), None);
}

// ---------------------------------------------------------------------------
// Welcome
// ---------------------------------------------------------------------------

fn draw_welcome(g: &Gfx, st: &PaintState, layout: &Layout) {
    let pal = st.palette;
    let f = st.fonts;
    let dpi = st.dpi;
    let wl = &layout.welcome;

    draw_mark(g, wl.mark, dpi);
    g.text("Omap", wl.title, f.title, pal.text, TF_CENTER);
    g.text("See where your disk space went.", wl.tagline, f.tagline, pal.muted, TF_CENTER);
    g.text(
        "A tiny native Windows disk space analyzer. Tree, list, and treemap in one window.",
        wl.subtitle,
        f.small,
        pal.faint,
        TF_CENTER | DT_END,
    );

    if let Some(err) = st.error_msg {
        let r = wl.error;
        if rect_w(r) > 0 && rect_h(r) > 0 {
            g.round_rect(r, px(dpi, 8.0), Some(pal.error_bg), Some((mix(pal.error_bg, pal.danger, 0.45), 1)));
            let text_rect = inset(r, px(dpi, 12.0), 0);
            g.text(err, text_rect, f.small, pal.danger, TF_CENTER | DT_END);
        }
    }

    for b in &layout.welcome_buttons {
        let primary = b.id == BtnId::ChooseFolder;
        let hovered = st.hover == Hover::Button(b.id);
        let label = welcome_button_label(b.id, st.drive_label);
        draw_button(g, st, b.id, &label, b.rect, true, hovered, primary);
    }

    g.text("or drag a folder onto this window · F1 to support Omap", wl.hint, f.small, pal.faint, TF_CENTER);
    g.text("Free and open source · MIT licence", wl.license, f.small, pal.faint, TF_CENTER);
}

// ---------------------------------------------------------------------------
// Scanning
// ---------------------------------------------------------------------------

fn draw_scanning(g: &Gfx, st: &PaintState, layout: &Layout) {
    let pal = st.palette;
    let f = st.fonts;
    let dpi = st.dpi;
    let sl = &layout.scan;

    draw_mark(g, sl.mark, dpi);
    let title = if st.scan_cancelling { "Stopping…" } else { "Scanning…" };
    g.text(title, sl.title, f.heading, pal.text, TF_CENTER);
    g.text(st.scan_path, sl.path, f.small, pal.muted, TF_CENTER | DT_PATH_ELLIPSIS.0);
    let counts = format!("{} files · {} folders", format_count(st.scan_files), format_count(st.scan_folders));
    g.text(&counts, sl.counts, f.heading, pal.text, TF_CENTER);
    let bytes = format!("{} scanned", format_size(st.scan_bytes));
    g.text(&bytes, sl.bytes, f.small, pal.faint, TF_CENTER);

    // Indeterminate progress bar with a smoothly sliding accent segment.
    let bar = sl.bar;
    let bar_w = rect_w(bar);
    let bar_h = rect_h(bar);
    if bar_w > 0 && bar_h > 0 {
        let radius = (bar_h / 2).max(1);
        g.round_rect(bar, radius, Some(pal.scan_bar_bg), Some((pal.border, 1)));
        let inner_w = bar_w - 2;
        let seg_max = inner_w.max(1);
        let seg_min = px(dpi, 18.0).min(seg_max);
        let seg_w = (((bar_w as f64) * 0.30).round() as i32).clamp(seg_min, seg_max);
        let travel = (inner_w - seg_w).max(0);
        let t = ((st.scan_elapsed_ms % 1700) as f64) / 1700.0;
        let tri = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
        let eased = tri * tri * (3.0 - 2.0 * tri);
        let seg_x = bar.left + 1 + (eased * travel as f64).round() as i32;
        let seg = RECT { left: seg_x, top: bar.top + 1, right: seg_x + seg_w, bottom: bar.bottom - 1 };
        let seg_radius = ((rect_h(seg)) / 2).max(1);
        g.round_rect(seg, seg_radius, Some(pal.accent), None);
    }

    let stop_hover = st.hover == Hover::Button(BtnId::Stop);
    let stop_enabled = !st.scan_cancelling;
    draw_button(g, st, BtnId::Stop, "Stop", sl.stop, stop_enabled, stop_hover && stop_enabled, false);
}

// ---------------------------------------------------------------------------
// Ready: toolbar, sidebar, table, treemap
// ---------------------------------------------------------------------------

fn draw_ready(g: &Gfx, st: &PaintState, layout: &Layout, tree: &ScanTree) {
    let dpi = st.dpi;
    let pal = st.palette;
    let f = st.fonts;

    // Toolbar ------------------------------------------------------------------
    let tb = layout.toolbar;
    g.rect(tb, pal.bg);
    g.line(tb.left, tb.bottom - 1, tb.right, tb.bottom - 1, pal.border, 1);

    let mark_sz = px(dpi, 24.0);
    let mark_rect = rect_xywh(tb.left + px(dpi, 14.0), tb.top + (rect_h(tb) - mark_sz) / 2, mark_sz, mark_sz);
    draw_mark(g, mark_rect, dpi);
    let brand = RECT {
        left: mark_rect.right + px(dpi, 8.0),
        top: tb.top,
        right: mark_rect.right + px(dpi, 64.0),
        bottom: tb.bottom,
    };
    g.text("Omap", brand, f.heading, pal.text, TF_LEFT);
    if rect_w(layout.toolbar_sep) > 0 {
        g.rect(layout.toolbar_sep, pal.border);
    }
    for b in &layout.toolbar_buttons {
        let enabled = button_enabled(
            b.id,
            st.phase,
            st.tree.is_some(),
            true,
            st.selected_row.is_some(),
            st.scan_cancelling,
            st.nav,
        );
        let hovered = st.hover == Hover::Button(b.id);
        if matches!(b.id, BtnId::NavBack | BtnId::NavForward | BtnId::NavUp) {
            draw_icon_button(g, st, b.id, b.rect, enabled, hovered && enabled);
        } else {
            draw_button(g, st, b.id, toolbar_button_label(b.id), b.rect, enabled, hovered && enabled, false);
        }
    }

    draw_sidebar(g, st, layout, tree);
    draw_table(g, st, layout);
    draw_treemap(g, st, layout);
}

fn toolbar_button_label(id: BtnId) -> &'static str {
    match id {
        BtnId::ChooseFolder => "Scan Folder",
        BtnId::Rescan => "Rescan",
        BtnId::Stop => "Stop",
        BtnId::Reveal => "Reveal",
        BtnId::Recycle => "Recycle",
        BtnId::HomeFolder => "Home Folder",
        BtnId::SystemDrive => "Local Disk (C:)",
        BtnId::Support => "Support",
        BtnId::NavBack => "Back",
        BtnId::NavForward => "Forward",
        BtnId::NavUp => "Up",
    }
}

fn welcome_button_label(id: BtnId, drive_label: Option<&str>) -> String {
    match id {
        BtnId::ChooseFolder => "Choose Folder…".to_string(),
        BtnId::HomeFolder => "Home Folder".to_string(),
        BtnId::SystemDrive => drive_label.unwrap_or("Local Disk (C:)").to_string(),
        other => toolbar_button_label(other).to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_button(g: &Gfx, st: &PaintState, id: BtnId, label: &str, r: RECT, enabled: bool, hovered: bool, primary: bool) {
    let pal = st.palette;
    let f = st.fonts;
    let dpi = st.dpi;
    if rect_w(r) <= 0 || rect_h(r) <= 0 {
        return;
    }
    let radius = px(dpi, 8.0);
    let (bg, border, fg) = if !enabled {
        (pal.button_disabled_bg, Some(pal.button_disabled_border), pal.disabled_fg)
    } else if primary {
        (if hovered { pal.accent_hover } else { pal.accent }, None, pal.accent_fg)
    } else {
        (if hovered { pal.button_hover } else { pal.button_bg }, Some(pal.button_border), pal.text)
    };
    g.round_rect(r, radius, Some(bg), border.map(|c| (c, 1)));

    let font = f.semibold;
    let icon_sz = px(dpi, 16.0);
    let icon_gap = px(dpi, 7.0);
    let text_w = g.text_width(label, font);
    let content_w = icon_sz + icon_gap + text_w;
    let edge = px(dpi, 4.0);
    let centered = r.left + (rect_w(r) - content_w) / 2;
    let start = centered.clamp(r.left + edge, (r.right - edge - content_w).max(r.left + edge));
    let iy = r.top + (rect_h(r) - icon_sz) / 2;
    draw_icon(g, id, start, iy, icon_sz, fg);
    let text_left = start + icon_sz + icon_gap;
    let tr = RECT { left: text_left, top: r.top, right: (r.right - edge).max(text_left), bottom: r.bottom };
    g.text(label, tr, font, fg, TF_LEFT | DT_END);
}

/// Compact icon-only toolbar button used by folder history navigation.
fn draw_icon_button(g: &Gfx, st: &PaintState, id: BtnId, r: RECT, enabled: bool, hovered: bool) {
    if rect_w(r) <= 0 || rect_h(r) <= 0 {
        return;
    }
    let pal = st.palette;
    let dpi = st.dpi;
    let (bg, border, fg) = if !enabled {
        (pal.button_disabled_bg, Some(pal.button_disabled_border), pal.disabled_fg)
    } else if hovered {
        (pal.button_hover, Some(pal.button_border), pal.text)
    } else {
        (pal.button_bg, Some(pal.button_border), pal.text)
    };
    g.round_rect(r, px(dpi, 8.0), Some(bg), border.map(|c| (c, 1)));
    let icon_sz = px(dpi, 16.0);
    let ix = r.left + (rect_w(r) - icon_sz) / 2;
    let iy = r.top + (rect_h(r) - icon_sz) / 2;
    draw_icon(g, id, ix, iy, icon_sz, fg);
}

/// Small icon-only heart button shown top-right on every screen.
fn draw_support_button(g: &Gfx, st: &PaintState, layout: &Layout) {
    let r = layout.support_button;
    if rect_w(r) <= 0 || rect_h(r) <= 0 {
        return;
    }
    let dpi = st.dpi;
    let pal = st.palette;
    let hovered = st.hover == Hover::Button(BtnId::Support);
    if hovered {
        g.round_rect(r, px(dpi, 8.0), Some(pal.icon_button_hover), None);
    }
    let icon_sz = px(dpi, 16.0);
    let ix = r.left + (rect_w(r) - icon_sz) / 2;
    let iy = r.top + (rect_h(r) - icon_sz) / 2;
    draw_icon(g, BtnId::Support, ix, iy, icon_sz, pal.heart);
}

// ---------------------------------------------------------------------------
// Icons
// ---------------------------------------------------------------------------

struct IconPen<'a> {
    g: &'a Gfx,
    x: i32,
    y: i32,
    s: f64,
    color: u32,
    width: i32,
}

impl<'a> IconPen<'a> {
    fn new(g: &'a Gfx, x: i32, y: i32, size: i32, color: u32) -> IconPen<'a> {
        let s = size.max(8) as f64 / 16.0;
        let width = ((size as f64) * 0.115).round().max(1.0) as i32;
        IconPen { g, x, y, s, color, width }
    }

    fn gx(&self, v: f64) -> i32 {
        self.x + (v * self.s).round() as i32
    }

    fn gy(&self, v: f64) -> i32 {
        self.y + (v * self.s).round() as i32
    }

    fn pt(&self, v: (f64, f64)) -> POINT {
        POINT { x: self.gx(v.0), y: self.gy(v.1) }
    }

    fn line(&self, x1: f64, y1: f64, x2: f64, y2: f64) {
        self.g.line(self.gx(x1), self.gy(y1), self.gx(x2), self.gy(y2), self.color, self.width);
    }

    fn polyline(&self, pts: &[(f64, f64)]) {
        let conv: Vec<POINT> = pts.iter().map(|&p| self.pt(p)).collect();
        self.g.polyline(&conv, self.color, self.width);
    }

    fn poly(&self, pts: &[(f64, f64)]) {
        let conv: Vec<POINT> = pts.iter().map(|&p| self.pt(p)).collect();
        self.g.poly(&conv, self.color);
    }

    fn fill_round(&self, gx: f64, gy: f64, gw: f64, gh: f64, radius: f64) {
        let l = self.gx(gx);
        let t = self.gy(gy);
        let r = self.gx(gx + gw).max(l + 1);
        let b = self.gy(gy + gh).max(t + 1);
        let rad = ((radius * self.s).round() as i32).max(1);
        self.g.round_rect(RECT { left: l, top: t, right: r, bottom: b }, rad, Some(self.color), None);
    }

    fn stroke_round(&self, gx: f64, gy: f64, gw: f64, gh: f64, radius: f64) {
        let l = self.gx(gx);
        let t = self.gy(gy);
        let r = self.gx(gx + gw).max(l + 2);
        let b = self.gy(gy + gh).max(t + 2);
        let rad = ((radius * self.s).round() as i32).max(1);
        self.g.round_rect(RECT { left: l, top: t, right: r, bottom: b }, rad, None, Some((self.color, self.width)));
    }

    fn dot(&self, gx: f64, gy: f64, gr: f64) {
        let l = self.gx(gx - gr);
        let t = self.gy(gy - gr);
        let r = self.gx(gx + gr).max(l + 1);
        let b = self.gy(gy + gr).max(t + 1);
        self.g.ellipse(RECT { left: l, top: t, right: r, bottom: b }, Some(self.color), None);
    }
}

fn draw_icon(g: &Gfx, id: BtnId, x: i32, y: i32, size: i32, color: u32) {
    let ic = IconPen::new(g, x, y, size, color);
    match id {
        BtnId::ChooseFolder => {
            // Folder
            ic.fill_round(1.3, 2.6, 6.8, 4.0, 1.1);
            ic.fill_round(1.3, 4.6, 13.4, 9.1, 1.7);
        }
        BtnId::HomeFolder => {
            // House
            ic.polyline(&[(1.8, 8.3), (8.0, 2.4), (14.2, 8.3)]);
            ic.polyline(&[(3.6, 7.1), (3.6, 13.5), (12.4, 13.5), (12.4, 7.1)]);
            ic.polyline(&[(6.6, 13.4), (6.6, 9.4), (9.4, 9.4), (9.4, 13.4)]);
        }
        BtnId::SystemDrive => {
            // Drive
            ic.stroke_round(1.7, 4.6, 12.6, 7.0, 1.7);
            ic.line(3.5, 10.0, 8.4, 10.0);
            ic.dot(11.4, 9.6, 0.95);
        }
        BtnId::Rescan => {
            // Circular arrow
            let cx = 8.0_f64;
            let cy = 8.0_f64;
            let r = 5.0_f64;
            let start_deg = -20.0_f64;
            let end_deg = 250.0_f64;
            let steps = 16;
            let mut pts: Vec<(f64, f64)> = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = (start_deg + (end_deg - start_deg) * (i as f64 / steps as f64)).to_radians();
                pts.push((cx + r * a.cos(), cy + r * a.sin()));
            }
            ic.polyline(&pts);
            let ae = end_deg.to_radians();
            let ex = cx + r * ae.cos();
            let ey = cy + r * ae.sin();
            let tx = -ae.sin();
            let ty = ae.cos();
            let nx = -ty;
            let ny = tx;
            let half = 1.9_f64;
            let tip = (ex + tx * 2.7, ey + ty * 2.7);
            let c1 = (ex - tx * 0.2 + nx * half, ey - ty * 0.2 + ny * half);
            let c2 = (ex - tx * 0.2 - nx * half, ey - ty * 0.2 - ny * half);
            ic.poly(&[tip, c1, c2]);
        }
        BtnId::Stop => {
            ic.fill_round(4.6, 4.6, 6.8, 6.8, 1.5);
        }
        BtnId::Reveal => {
            // Box with an arrow leaving the top-right corner
            ic.polyline(&[(9.3, 2.9), (4.3, 2.9), (2.9, 4.3), (2.9, 12.2), (3.8, 13.1), (11.8, 13.1), (12.7, 12.2), (12.7, 7.3)]);
            ic.line(7.9, 8.1, 13.2, 2.8);
            ic.polyline(&[(9.4, 2.8), (13.2, 2.8), (13.2, 6.6)]);
        }
        BtnId::Recycle => {
            // Trash can
            ic.line(2.8, 4.3, 13.2, 4.3);
            ic.polyline(&[(6.0, 4.3), (6.0, 3.0), (6.7, 2.4), (9.3, 2.4), (10.0, 3.0), (10.0, 4.3)]);
            ic.polyline(&[(4.2, 4.4), (5.0, 13.2), (5.8, 13.8), (10.2, 13.8), (11.0, 13.2), (11.8, 4.4)]);
            ic.line(6.8, 6.9, 6.8, 11.2);
            ic.line(9.2, 6.9, 9.2, 11.2);
        }
        BtnId::Support => {
            // Thin heart outline from the classic parametric heart curve,
            // fitted to the 16-unit icon grid (x 1.4..14.6, y 3.3..12.8).
            let steps = 44usize;
            let mut pts: Vec<(f64, f64)> = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = (i as f64 / steps as f64) * std::f64::consts::TAU;
                let sin = t.sin();
                let hx = sin * sin * sin;
                let hy = (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) / 17.0;
                pts.push((8.0 + 6.6 * hx, 7.2 - 5.6 * hy));
            }
            ic.polyline(&pts);
        }
        BtnId::NavBack => {
            ic.line(3.2, 8.0, 12.8, 8.0);
            ic.polyline(&[(6.8, 4.4), (3.2, 8.0), (6.8, 11.6)]);
        }
        BtnId::NavForward => {
            ic.line(3.2, 8.0, 12.8, 8.0);
            ic.polyline(&[(9.2, 4.4), (12.8, 8.0), (9.2, 11.6)]);
        }
        BtnId::NavUp => {
            ic.line(8.0, 12.8, 8.0, 3.2);
            ic.polyline(&[(4.4, 6.8), (8.0, 3.2), (11.6, 6.8)]);
        }
    }
}

fn draw_folder_icon(g: &Gfx, x: i32, y: i32, size: i32, pal: &Palette) {
    let s = size.max(8) as f64 / 16.0;
    let r = |gx: f64, gy: f64, gw: f64, gh: f64| -> RECT {
        let l = x + (gx * s).round() as i32;
        let t = y + (gy * s).round() as i32;
        let rr = x + ((gx + gw) * s).round() as i32;
        let bb = y + ((gy + gh) * s).round() as i32;
        RECT { left: l, top: t, right: rr.max(l + 1), bottom: bb.max(t + 1) }
    };
    let small_r = ((1.2 * s).round() as i32).max(1);
    let body_r = ((1.8 * s).round() as i32).max(1);
    g.round_rect(r(1.2, 2.5, 7.4, 4.2), small_r, Some(pal.folder_back), None);
    g.round_rect(r(1.2, 4.6, 13.6, 9.1), body_r, Some(pal.folder), None);
    if size >= 14 {
        let hl = r(3.2, 5.7, 9.8, 0.5);
        g.line(hl.left, hl.top, hl.right, hl.top, mix(pal.folder, 0xFFFFFF, 0.30), 1);
    }
}

fn draw_file_icon(g: &Gfx, x: i32, y: i32, size: i32, pal: &Palette) {
    let s = size.max(8) as f64 / 16.0;
    let r = |gx: f64, gy: f64, gw: f64, gh: f64| -> RECT {
        let l = x + (gx * s).round() as i32;
        let t = y + (gy * s).round() as i32;
        let rr = x + ((gx + gw) * s).round() as i32;
        let bb = y + ((gy + gh) * s).round() as i32;
        RECT { left: l, top: t, right: rr.max(l + 1), bottom: bb.max(t + 1) }
    };
    let pt = |gx: f64, gy: f64| -> POINT { POINT { x: x + (gx * s).round() as i32, y: y + (gy * s).round() as i32 } };
    let page_r = ((1.4 * s).round() as i32).max(1);
    g.round_rect(r(3.2, 1.4, 9.6, 13.2), page_r, Some(pal.file_page), Some((pal.file_edge, 1)));
    // Folded corner.
    let fold = mix(pal.file_edge, pal.file_page, 0.45);
    g.poly(&[pt(9.3, 1.6), pt(12.8, 5.1), pt(9.3, 5.1)], fold);
    // Text lines.
    let line_color = mix(pal.file_edge, pal.file_page, 0.25);
    let l1a = pt(5.3, 7.6);
    let l1b = pt(10.7, 7.6);
    g.line(l1a.x, l1a.y, l1b.x, l1b.y, line_color, 1);
    let l2a = pt(5.3, 10.2);
    let l2b = pt(9.6, 10.2);
    g.line(l2a.x, l2a.y, l2b.x, l2b.y, line_color, 1);
}

fn draw_chevron(g: &Gfx, cx: i32, cy: i32, size: i32, expanded: bool, color: u32) {
    let s = size as f64;
    let pts: [POINT; 3] = if expanded {
        [
            POINT { x: cx - (s * 0.46).round() as i32, y: cy - (s * 0.20).round() as i32 },
            POINT { x: cx + (s * 0.46).round() as i32, y: cy - (s * 0.20).round() as i32 },
            POINT { x: cx, y: cy + (s * 0.32).round() as i32 },
        ]
    } else {
        [
            POINT { x: cx - (s * 0.20).round() as i32, y: cy - (s * 0.46).round() as i32 },
            POINT { x: cx + (s * 0.32).round() as i32, y: cy },
            POINT { x: cx - (s * 0.20).round() as i32, y: cy + (s * 0.46).round() as i32 },
        ]
    };
    g.poly(&pts, color);
}

fn draw_sort_arrow(g: &Gfx, x: i32, cy: i32, w: i32, h: i32, ascending: bool, color: u32) {
    let pts: [POINT; 3] = if ascending {
        [POINT { x, y: cy + h / 2 }, POINT { x: x + w / 2, y: cy - h / 2 }, POINT { x: x + w, y: cy + h / 2 }]
    } else {
        [POINT { x, y: cy - h / 2 }, POINT { x: x + w / 2, y: cy + h / 2 }, POINT { x: x + w, y: cy - h / 2 }]
    };
    g.poly(&pts, color);
}

// ---------------------------------------------------------------------------
// Sidebar (folder tree)
// ---------------------------------------------------------------------------

fn draw_sidebar(g: &Gfx, st: &PaintState, layout: &Layout, tree: &ScanTree) {
    let pal = st.palette;
    let f = st.fonts;
    let dpi = st.dpi;
    let sb = layout.sidebar;
    if rect_w(sb) <= 0 || rect_h(sb) <= 0 {
        return;
    }
    g.round_rect(sb, px(dpi, 10.0), Some(pal.panel), Some((pal.border, 1)));

    let header = RECT {
        left: sb.left + px(dpi, 14.0),
        top: sb.top + px(dpi, 7.0),
        right: (sb.right - px(dpi, 12.0)).max(sb.left + px(dpi, 14.0)),
        bottom: sb.top + px(dpi, 29.0),
    };
    g.text("Folders", header, f.small_semibold, pal.muted, TF_LEFT);

    let vp = layout.tree_viewport;
    let vp_h = rect_h(vp);
    let row_h = px(dpi, 27.0).max(1);
    if vp_h <= 0 || rect_w(vp) <= 0 {
        return;
    }
    let content_h = st.tree_visible.len() as i32 * row_h;
    let max_scroll = (content_h - vp_h).max(0);
    let scroll = st.sidebar_scroll.clamp(0, max_scroll);

    let saved = g.save();
    g.clip(vp);
    for (idx, row) in st.tree_visible.iter().enumerate() {
        let y = vp.top + idx as i32 * row_h - scroll;
        if y + row_h <= vp.top {
            continue;
        }
        if y >= vp.bottom {
            break;
        }
        draw_tree_row(g, st, layout, tree, row, idx, y, row_h);
    }
    g.restore(saved);

    if content_h > vp_h {
        let track = RECT { left: vp.right - px(dpi, 7.0), top: vp.top + px(dpi, 2.0), right: vp.right - px(dpi, 3.0), bottom: vp.bottom - px(dpi, 2.0) };
        draw_scrollbar(g, track, content_h, vp_h, scroll, pal, dpi);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tree_row(g: &Gfx, st: &PaintState, layout: &Layout, tree: &ScanTree, row: &TreeRow, idx: usize, y: i32, row_h: i32) {
    let pal = st.palette;
    let f = st.fonts;
    let dpi = st.dpi;
    let vp = layout.tree_viewport;
    let is_current = st.current_folder == row.id;
    let is_hover = st.hover == Hover::TreeRow(idx);

    let hl = RECT {
        left: vp.left + px(dpi, 4.0),
        top: y + px(dpi, 1.0),
        right: (vp.right - px(dpi, 4.0)).max(vp.left + px(dpi, 4.0)),
        bottom: y + row_h - px(dpi, 1.0),
    };
    if is_current {
        g.round_rect(hl, px(dpi, 6.0), Some(pal.selected), None);
    } else if is_hover {
        g.round_rect(hl, px(dpi, 6.0), Some(pal.hover), None);
    }

    let indent = px(dpi, 8.0) + row.depth as i32 * px(dpi, 14.0);
    let x = vp.left + indent;
    let cy = y + row_h / 2;
    if row.has_children {
        draw_chevron(g, x + px(dpi, 6.0), cy, px(dpi, 8.0), row.expanded, if is_current { pal.text } else { pal.muted });
    }
    let icon_sz = px(dpi, 16.0);
    let icon_x = x + px(dpi, 15.0);
    let icon_y = y + (row_h - icon_sz) / 2;
    draw_folder_icon(g, icon_x, icon_y, icon_sz, pal);

    let Some(node) = tree.node(row.id) else {
        return;
    };
    let right_edge = vp.right - px(dpi, 10.0);
    let size_w = px(dpi, 60.0);
    let size_rect = RECT { left: (right_edge - size_w).max(icon_x), top: y, right: right_edge, bottom: y + row_h };
    let name_left = icon_x + icon_sz + px(dpi, 6.0);
    let name_rect = RECT { left: name_left, top: y, right: (size_rect.left - px(dpi, 6.0)).max(name_left), bottom: y + row_h };
    let name_font = if is_current { f.semibold } else { f.normal };
    g.text(&node.name, name_rect, name_font, pal.text, TF_LEFT | DT_END);
    g.text(&format_size(node.size), size_rect, f.small, if is_current { pal.muted } else { pal.faint }, TF_RIGHT);
}

fn draw_scrollbar(g: &Gfx, track: RECT, content_h: i32, view_h: i32, scroll: i32, pal: &Palette, dpi: u32) {
    let track_h = rect_h(track);
    let track_w = rect_w(track);
    if content_h <= view_h || track_h <= 0 || track_w <= 0 || view_h <= 0 {
        return;
    }
    let max_scroll = (content_h - view_h).max(1);
    let s = scroll.clamp(0, max_scroll);
    g.round_rect(track, track_w / 2, Some(pal.track), None);
    let min_thumb = px(dpi, 26.0).min(track_h);
    let thumb_h = (((track_h as f64) * (view_h as f64) / (content_h as f64)).round() as i32).clamp(min_thumb, track_h);
    let travel = (track_h - thumb_h).max(0);
    let ty = track.top + ((travel as f64) * (s as f64) / (max_scroll as f64)).round() as i32;
    let thumb = RECT { left: track.left, top: ty, right: track.right, bottom: ty + thumb_h };
    g.round_rect(thumb, track_w / 2, Some(pal.thumb), None);
}

// ---------------------------------------------------------------------------
// Table
// ---------------------------------------------------------------------------

fn draw_table(g: &Gfx, st: &PaintState, layout: &Layout) {
    let pal = st.palette;
    let f = st.fonts;
    let dpi = st.dpi;
    let table = layout.table;
    if rect_w(table) <= 0 || rect_h(table) <= 0 {
        return;
    }
    g.round_rect(table, px(dpi, 10.0), Some(pal.surface), Some((pal.border, 1)));

    // Header ------------------------------------------------------------------
    let hdr = layout.table_header;
    let cols = layout.columns;
    let hdr_bottom_line = hdr.bottom - 1;
    g.line(hdr.left + px(dpi, 6.0), hdr_bottom_line, (hdr.right - px(dpi, 6.0)).max(hdr.left + px(dpi, 6.0)), hdr_bottom_line, pal.border, 1);

    let cells: [(SortColumn, RECT, &str, bool); 4] = [
        (SortColumn::Name, cols.name, "Name", false),
        (SortColumn::Size, cols.size, "Size", true),
        (SortColumn::Percent, cols.pct, "% of Parent", true),
        (SortColumn::Items, cols.items, "Items", true),
    ];
    for (col, rect, label, numeric) in cells {
        let active = st.sort.column == col;
        let hovered = st.hover == Hover::Header(col);
        if rect_w(rect) <= 0 {
            continue;
        }
        if hovered {
            let hl = RECT { left: rect.left + px(dpi, 2.0), top: hdr.top + px(dpi, 5.0), right: (rect.right - px(dpi, 2.0)).max(rect.left + px(dpi, 2.0)), bottom: hdr.bottom - px(dpi, 6.0) };
            g.round_rect(hl, px(dpi, 5.0), Some(pal.header_hover), None);
        }
        let color = if active || hovered { pal.text } else { pal.muted };
        let tw = g.text_width(label, f.small_semibold);
        let text_rect = RECT { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
        if numeric {
            g.text(label, text_rect, f.small_semibold, color, TF_RIGHT | DT_END);
        } else {
            g.text(label, text_rect, f.small_semibold, color, TF_LEFT | DT_END);
        }
        if active {
            let aw = px(dpi, 8.0);
            let ah = px(dpi, 5.0);
            let ax = if numeric { rect.right - tw - px(dpi, 5.0) - aw } else { rect.left + tw + px(dpi, 5.0) };
            if ax >= rect.left && ax + aw <= rect.right {
                draw_sort_arrow(g, ax, hdr.top + rect_h(hdr) / 2, aw, ah, st.sort.dir == SortDir::Asc, pal.accent);
            }
        }
    }

    // Rows ----------------------------------------------------------------------
    let vp = layout.table_viewport;
    let vp_h = rect_h(vp);
    let vp_w = rect_w(vp);
    if vp_h <= 0 || vp_w <= 0 {
        return;
    }
    let row_h = px(dpi, 28.0).max(1);
    let content_h = st.rows.len() as i32 * row_h;
    let max_scroll = (content_h - vp_h).max(0);
    let scroll = st.table_scroll.clamp(0, max_scroll);

    let saved = g.save();
    g.clip(vp);
    if st.rows.is_empty() {
        let msg = st.load_error.unwrap_or("This folder is empty.");
        let r = RECT { left: vp.left + px(dpi, 20.0), top: vp.top, right: (vp.right - px(dpi, 20.0)).max(vp.left + px(dpi, 20.0)), bottom: vp.bottom };
        g.text(msg, r, f.small, pal.muted, TF_CENTER);
    } else {
        let first = (scroll / row_h).max(0) as usize;
        let mut idx = first;
        while idx < st.rows.len() {
            let y = vp.top + idx as i32 * row_h - scroll;
            if y >= vp.bottom {
                break;
            }
            if y + row_h > vp.top {
                draw_table_row(g, st, layout, idx, y, row_h);
            }
            idx += 1;
        }
    }
    g.restore(saved);

    if content_h > vp_h {
        let track = RECT {
            left: table.right - px(dpi, 9.0),
            top: vp.top + px(dpi, 2.0),
            right: table.right - px(dpi, 5.0),
            bottom: (vp.bottom - px(dpi, 3.0)).max(vp.top + px(dpi, 2.0)),
        };
        draw_scrollbar(g, track, content_h, vp_h, scroll, pal, dpi);
    }
}

fn draw_table_row(g: &Gfx, st: &PaintState, layout: &Layout, idx: usize, y: i32, row_h: i32) {
    let Some(row) = st.rows.get(idx) else {
        return;
    };
    let pal = st.palette;
    let f = st.fonts;
    let dpi = st.dpi;
    let vp = layout.table_viewport;
    let cols = layout.columns;
    let selected = st.selected_row == Some(idx);
    let hovered = matches!(st.hover, Hover::TableRow(i) | Hover::Tile(i) if i == idx);

    let hl = RECT {
        left: vp.left + px(dpi, 6.0),
        top: y + px(dpi, 1.0),
        right: (vp.right - px(dpi, 6.0)).max(vp.left + px(dpi, 6.0)),
        bottom: y + row_h - px(dpi, 1.0),
    };
    if selected {
        g.round_rect(hl, px(dpi, 6.0), Some(pal.selected), None);
    } else if hovered {
        g.round_rect(hl, px(dpi, 6.0), Some(pal.hover), None);
    }

    let icon_sz = px(dpi, 16.0);
    let icon_x = cols.name.left + px(dpi, 2.0);
    let icon_y = y + (row_h - icon_sz) / 2;
    if row.is_dir {
        draw_folder_icon(g, icon_x, icon_y, icon_sz, pal);
    } else {
        draw_file_icon(g, icon_x, icon_y, icon_sz, pal);
    }

    let text_left = icon_x + icon_sz + px(dpi, 8.0);
    let name_rect = RECT { left: text_left, top: y, right: (cols.name.right - px(dpi, 8.0)).max(text_left), bottom: y + row_h };
    g.text(&row.name, name_rect, f.normal, pal.text, TF_LEFT | DT_END);

    let num_color = if selected { pal.text } else { pal.muted };
    let size_rect = RECT { left: cols.size.left, top: y, right: cols.size.right, bottom: y + row_h };
    g.text(&format_size(row.size), size_rect, f.normal, pal.text, TF_RIGHT | DT_END);

    // Percentage visualiser: a slim bar to the left of the percentage text.
    // Folder rows use the accent colour; files use the quieter file-edge tone.
    let pct_rect = RECT { left: cols.pct.left, top: y, right: cols.pct.right, bottom: y + row_h };
    let pct_text = format_percent(row.percent);
    let pct_text_w = g.text_width(&pct_text, f.normal);
    let bar_gap = px(dpi, 7.0);
    let bar_left = pct_rect.left;
    let bar_right = (pct_rect.right - pct_text_w - bar_gap).max(bar_left);
    if bar_right - bar_left >= px(dpi, 8.0) {
        let bar_h = px(dpi, 5.0).max(3);
        let bar_top = y + (row_h - bar_h) / 2;
        let radius = bar_h / 2;
        let track = RECT { left: bar_left, top: bar_top, right: bar_right, bottom: bar_top + bar_h };
        g.round_rect(track, radius, Some(pal.track), None);
        let pct = if row.percent.is_finite() { row.percent.clamp(0.0, 100.0) } else { 0.0 };
        let track_w = rect_w(track);
        let mut fill_w = ((track_w as f64) * pct / 100.0).round() as i32;
        if pct > 0.0 {
            fill_w = fill_w.max(px(dpi, 2.0).max(1));
        }
        fill_w = fill_w.clamp(0, track_w);
        if fill_w > 0 {
            let fill = RECT { left: track.left, top: track.top, right: track.left + fill_w, bottom: track.bottom };
            g.round_rect(fill, radius, Some(if row.is_dir { pal.accent } else { pal.file_edge }), None);
        }
    }
    g.text(&pct_text, pct_rect, f.normal, num_color, TF_RIGHT | DT_END);
    let items_text = match row.items {
        Some(n) => format_count(n),
        None => "—".to_string(),
    };
    let items_rect = RECT { left: cols.items.left, top: y, right: cols.items.right, bottom: y + row_h };
    g.text(&items_text, items_rect, f.normal, num_color, TF_RIGHT | DT_END);
}

// ---------------------------------------------------------------------------
// Treemap
// ---------------------------------------------------------------------------

fn draw_treemap(g: &Gfx, st: &PaintState, layout: &Layout) {
    let pal = st.palette;
    let f = st.fonts;
    let dpi = st.dpi;
    let panel = layout.treemap;
    if rect_w(panel) <= 0 || rect_h(panel) <= 0 {
        return;
    }
    g.round_rect(panel, px(dpi, 10.0), Some(pal.surface), Some((pal.border, 1)));

    let header = RECT {
        left: panel.left + px(dpi, 14.0),
        top: panel.top + px(dpi, 6.0),
        right: (panel.right - px(dpi, 14.0)).max(panel.left + px(dpi, 14.0)),
        bottom: layout.treemap_header.bottom,
    };
    g.text("Treemap", header, f.small_semibold, pal.muted, TF_LEFT);
    let vp = layout.treemap_viewport;
    if rect_w(vp) <= 2 || rect_h(vp) <= 2 {
        return;
    }
    let tiles = compute_tiles(st.rows, vp);
    if tiles.is_empty() {
        g.text("Nothing to map here.", vp, f.small, pal.muted, TF_CENTER);
        return;
    }
    // Right-aligned legend hint (only when there is something to map).
    g.text("largest first", header, f.small, pal.faint, TF_RIGHT);
    let gap = px(dpi, 1.0).max(1);
    let base_radius = px(dpi, 5.0);
    let saved = g.save();
    g.clip(vp);
    for tile in &tiles {
        let tr = RECT {
            left: tile.rect.left + gap,
            top: tile.rect.top + gap,
            right: tile.rect.right - gap,
            bottom: tile.rect.bottom - gap,
        };
        let tw = rect_w(tr);
        let th = rect_h(tr);
        if tw < 2 || th < 2 {
            continue;
        }
        let color = match tile.row_index {
            Some(_) => pal.tiles[tile.color_index % TILE_PALETTE_LEN],
            None => pal.tile_smaller,
        };
        let radius = base_radius.min(tw / 2).min(th / 2).max(1);
        g.round_rect(tr, radius, Some(color), None);

        let selected = tile.row_index.is_some() && tile.row_index == st.selected_row;
        if selected {
            let ring_w = px(dpi, 2.0).max(2);
            let ring_inset = px(dpi, 2.0).max(1);
            if tw > ring_inset * 2 + ring_w && th > ring_inset * 2 + ring_w {
                let ring = inset(tr, ring_inset, ring_inset);
                let ring_r = (radius - ring_inset).max(1);
                g.round_rect(ring, ring_r, None, Some((pal.tile_ring, ring_w)));
            } else {
                g.round_rect(tr, radius, None, Some((pal.tile_ring, ring_w.min(2))));
            }
        }

        if tw >= px(dpi, 52.0) && th >= px(dpi, 26.0) {
            let pad = px(dpi, 7.0);
            let line_h = px(dpi, 15.0);
            let top_pad = px(dpi, 5.0);
            let name_rect = RECT { left: tr.left + pad, top: tr.top + top_pad, right: (tr.right - pad).max(tr.left + pad), bottom: tr.top + top_pad + line_h };
            g.text(&tile.name, name_rect, f.small_semibold, pal.tile_text, TF_TOP_LEFT_ELLIPSIS);
            if th >= px(dpi, 45.0) && tw >= px(dpi, 64.0) {
                let sub = match tile.row_index {
                    Some(_) => format_size(tile.size),
                    None => format!("{} · {} items", format_size(tile.size), format_count(tile.count)),
                };
                let sub_top = name_rect.bottom + px(dpi, 1.0);
                let sub_rect = RECT { left: tr.left + pad, top: sub_top, right: (tr.right - pad).max(tr.left + pad), bottom: sub_top + line_h };
                g.text(&sub, sub_rect, f.small, pal.tile_text_dim, TF_TOP_LEFT_ELLIPSIS);
            }
        }
    }
    g.restore(saved);
}
