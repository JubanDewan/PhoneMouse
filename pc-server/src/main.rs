#![windows_subsystem = "windows"]

mod network;
mod server;
mod win_input;

use crate::network::{
    get_computer_name, get_current_integrity_rid, get_local_ipv4_addresses,
    get_taskbar_integrity_rid, install_apk_via_adb, relaunch_as_admin, setup_adb_reverse,
    IL_HIGH,
};
use crate::server::{start_servers, SharedConfig, TCP_PORT};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;

type Handle = *mut c_void;
type Hwnd = *mut c_void;
type Hdc = *mut c_void;
type WndProc = unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize;

const WS_OVERLAPPED: u32 = 0x00000000;
const WS_CAPTION: u32 = 0x00C00000;
const WS_SYSMENU: u32 = 0x00080000;
const WS_MINIMIZEBOX: u32 = 0x00020000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_CHILD: u32 = 0x40000000;
const WS_TABSTOP: u32 = 0x00010000;
const WS_CLIPCHILDREN: u32 = 0x02000000;

const BS_PUSHBUTTON: u32 = 0x00000000;
const SS_LEFT: u32 = 0x00000000;
const TBS_HORZ: u32 = 0x0000;
const TBS_AUTOTICKS: u32 = 0x0001;

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_SETFONT: u32 = 0x0030;
const WM_COMMAND: u32 = 0x0111;
const WM_HSCROLL: u32 = 0x0114;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_USER: u32 = 0x0400;

const WM_APP_REFRESH: u32 = 0x8001;
const WM_APP_TRAY: u32 = 0x8002;
const WM_APP_FORCE_EXIT: u32 = 0x8003;
const WM_APP_SHOW_WINDOW: u32 = 0x8004;

const SIZE_MINIMIZED: usize = 1;

const TBM_GETPOS: u32 = WM_USER;
const TBM_SETPOS: u32 = WM_USER + 5;
const TBM_SETRANGE: u32 = WM_USER + 6;
const TBM_SETTICFREQ: u32 = WM_USER + 20;

const ID_BTN_COPY_IP: usize = 101;
const ID_BTN_REFRESH_IP: usize = 102;
const ID_BTN_ADB_USB: usize = 103;
const ID_BTN_INSTALL_APK: usize = 104;
const ID_BTN_HIDE_TRAY: usize = 105;
const ID_BTN_EXIT_APP: usize = 106;
const ID_BTN_ELEVATE: usize = 107;
const ID_SLIDER_SENS: usize = 201;
const ID_SLIDER_SCROLL: usize = 202;
const ID_TRAY_SHOW: usize = 301;
const ID_TRAY_EXIT: usize = 302;
const MSGFLT_ALLOW: u32 = 1;

const NIM_ADD: u32 = 0x00000000;
const NIM_MODIFY: u32 = 0x00000001;
const NIM_DELETE: u32 = 0x00000002;
const NIF_MESSAGE: u32 = 0x00000001;
const NIF_ICON: u32 = 0x00000002;
const NIF_TIP: u32 = 0x00000004;
const NIF_INFO: u32 = 0x00000010;
const NIIF_INFO: u32 = 0x00000001;
const TRAY_ICON_ID: u32 = 1;

const MF_STRING: u32 = 0x00000000;
const MF_SEPARATOR: u32 = 0x00000800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_BOTTOMALIGN: u32 = 0x0020;

const IDC_ARROW: usize = 32512;
const IDI_APPLICATION: usize = 32512;
const ICC_BAR_CLASSES: u32 = 0x00000004;
const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;
const GMEM_MOVEABLE: u32 = 0x0002;
const CF_UNICODETEXT: u32 = 13;
const CW_USEDEFAULT: i32 = 0x80000000u32 as i32;
const ERROR_ALREADY_EXISTS: u32 = 183;

const COLOR_BG: u32 = 0x00F6F2EE;       // #EEF2F6 (BGR)
const COLOR_CARD: u32 = 0x00FFFFFF;     // #FFFFFF
const COLOR_BORDER: u32 = 0x00E4DBD2;   // #D2DBE4
const COLOR_INK: u32 = 0x002A170F;      // #0F172A
const COLOR_MUTED: u32 = 0x00745E4C;    // #4C5E74
const COLOR_GREEN: u32 = 0x0081B910;    // #10B981
const COLOR_AMBER: u32 = 0x000B9EF5;    // #F59E0B
const COLOR_TEAL_BG: u32 = 0x00F5F7E6;  // #E6F7F5
const COLOR_AMBER_BG: u32 = 0x00E8F6FE; // #FEF6E8

#[repr(C)]
struct WndClassW {
    style: u32,
    lpfn_wnd_proc: WndProc,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: Handle,
    h_icon: Handle,
    h_cursor: Handle,
    hbr_background: Handle,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct PaintStruct {
    hdc: Hdc,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct InitCommonControlsEx {
    dw_size: u32,
    dw_icc: u32,
}

#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: Handle,
    hbm_color: Handle,
}

#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    h_wnd: Hwnd,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: Handle,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: [u8; 16],
    h_balloon_icon: Handle,
}

const _: () = assert!(size_of::<NotifyIconDataW>() == 976);

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Handle;
    fn CreateMutexW(lp_attrs: *mut c_void, b_initial_owner: i32, lp_name: *const u16) -> Handle;
    fn GetLastError() -> u32;
    fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> Handle;
    fn GlobalLock(h_mem: Handle) -> *mut c_void;
    fn GlobalUnlock(h_mem: Handle) -> i32;
}

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControlsEx(picce: *const InitCommonControlsEx) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NotifyIconDataW) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> Handle;
    fn CreatePen(i_style: i32, c_width: i32, color: u32) -> Handle;
    fn CreateBitmap(n_width: i32, n_height: i32, n_planes: u32, n_bit_count: u32, lp_bits: *const c_void) -> Handle;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> Handle;
    fn SelectObject(hdc: Hdc, h: Handle) -> Handle;
    fn DeleteObject(ho: Handle) -> i32;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: u32) -> u32;
    fn RoundRect(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> i32;
    fn Ellipse(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn GetDeviceCaps(hdc: Hdc, index: i32) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDPIAware() -> i32;
    fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: Hwnd,
        h_menu: Handle,
        h_instance: Handle,
        lp_param: *mut c_void,
    ) -> Hwnd;
    fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> Hwnd;
    fn DestroyWindow(h_wnd: Hwnd) -> i32;
    fn ShowWindow(h_wnd: Hwnd, n_cmd_show: i32) -> i32;
    fn SetForegroundWindow(h_wnd: Hwnd) -> i32;
    fn UpdateWindow(h_wnd: Hwnd) -> i32;
    fn InvalidateRect(h_wnd: Hwnd, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn GetMessageW(lp_msg: *mut Msg, h_wnd: Hwnd, w_msg_filter_min: u32, w_msg_filter_max: u32) -> i32;
    fn TranslateMessage(lp_msg: *const Msg) -> i32;
    fn DispatchMessageW(lp_msg: *const Msg) -> isize;
    fn DefWindowProcW(h_wnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn PostQuitMessage(n_exit_code: i32);
    fn PostMessageW(h_wnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn SendMessageW(h_wnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn SetWindowTextW(h_wnd: Hwnd, lp_string: *const u16) -> i32;
    fn LoadCursorW(h_instance: Handle, lp_cursor_name: *const u16) -> Handle;
    fn LoadIconW(h_instance: Handle, lp_icon_name: *const u16) -> Handle;
    fn CreateIconIndirect(piconinfo: *const IconInfo) -> Handle;
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(h_menu: Handle, u_flags: u32, u_id_new_item: usize, lp_new_item: *const u16) -> i32;
    fn TrackPopupMenu(h_menu: Handle, u_flags: u32, x: i32, y: i32, n_reserved: i32, h_wnd: Hwnd, prc_rect: *const Rect) -> i32;
    fn DestroyMenu(h_menu: Handle) -> i32;
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn BeginPaint(h_wnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(h_wnd: Hwnd, lp_paint: *const PaintStruct) -> i32;
    fn FillRect(hdc: Hdc, lprc: *const Rect, hbr: Handle) -> i32;
    fn DrawTextW(hdc: Hdc, lpch_text: *const u16, cch_text: i32, lprc: *mut Rect, format: u32) -> i32;
    fn GetDC(h_wnd: Hwnd) -> Hdc;
    fn ReleaseDC(h_wnd: Hwnd, h_dc: Hdc) -> i32;
    fn OpenClipboard(h_wnd_new_owner: Hwnd) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(u_format: u32, h_mem: Handle) -> Handle;
    fn CloseClipboard() -> i32;
    fn ChangeWindowMessageFilterEx(
        hwnd: Hwnd,
        message: u32,
        action: u32,
        p_change_filter_struct: *mut c_void,
    ) -> i32;
}

struct UiHandles {
    cfg: Arc<SharedConfig>,
    hwnd_main: usize,
    hwnd_ip_label: usize,
    hwnd_sens_val: usize,
    hwnd_scroll_val: usize,
    hwnd_slider_sens: usize,
    hwnd_slider_scroll: usize,
    hwnd_log: usize,
    brush_bg: usize,
    brush_card: usize,
    font_title: usize,
    font_section: usize,
    font_body: usize,
    dpi_scale: f32,
    is_elevated: bool,
    tray_tip_shown: AtomicBool,
}

static UI: OnceLock<UiHandles> = OnceLock::new();

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill_wide_buf<const N: usize>(dst: &mut [u16; N], text: &str) {
    dst.fill(0);
    for (i, unit) in text.encode_utf16().take(N - 1).enumerate() {
        dst[i] = unit;
    }
}

fn s(px: i32, scale: f32) -> i32 {
    ((px as f32) * scale).round() as i32
}

/// Build a crisp 32x32 procedural PhoneMouse touchpad icon for the window & System Tray
fn create_app_icon() -> Handle {
    const W: usize = 32;
    const H: usize = 32;
    let mut pixels = vec![0u32; W * H];

    for y in 0..H {
        for x in 0..W {
            // Rounded square border check
            let in_corner = (x < 3 && y < 3)
                || (x >= W - 3 && y < 3)
                || (x < 3 && y >= H - 3)
                || (x >= W - 3 && y >= H - 3);
            if in_corner {
                pixels[y * W + x] = 0x00000000;
                continue;
            }

            // BGRA packed as 0xAARRGGBB on little-endian
            let mut color: u32 = 0xFF0F172A; // Slate background

            // Main white touchpad area (left-top)
            if (5..=21).contains(&x) && (5..=20).contains(&y) {
                color = 0xFFFFFFFF;
                // Subtle teal cursor triangle inside touchpad
                let dx = x as i32 - 11;
                let dy = y as i32 - 9;
                if dx >= 0 && dy >= 0 && dx <= 6 && dy <= 7 && dx <= dy + 1 && dy <= dx * 2 + 2 {
                    color = 0xFF0F766E;
                }
            }
            // Emerald scroll bar on right
            else if (24..=26).contains(&x) && (5..=20).contains(&y) {
                color = 0xFF10B981;
            }
            // Left button
            else if (5..=14).contains(&x) && (23..=26).contains(&y) {
                color = 0xFFE2E8F0;
            }
            // Right button
            else if (17..=26).contains(&x) && (23..=26).contains(&y) {
                color = 0xFFE2E8F0;
            }

            pixels[y * W + x] = color;
        }
    }

    let mask_bytes = vec![0u8; (W / 8) * H];
    unsafe {
        let hbm_color = CreateBitmap(W as i32, H as i32, 1, 32, pixels.as_ptr() as *const c_void);
        let hbm_mask = CreateBitmap(W as i32, H as i32, 1, 1, mask_bytes.as_ptr() as *const c_void);
        if hbm_color.is_null() || hbm_mask.is_null() {
            if !hbm_color.is_null() {
                DeleteObject(hbm_color);
            }
            if !hbm_mask.is_null() {
                DeleteObject(hbm_mask);
            }
            return LoadIconW(null_mut(), IDI_APPLICATION as *const u16);
        }
        let info = IconInfo {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask,
            hbm_color,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
        if icon.is_null() {
            LoadIconW(null_mut(), IDI_APPLICATION as *const u16)
        } else {
            icon
        }
    }
}

fn add_tray_icon(hwnd: Hwnd, h_icon: Handle) {
    unsafe {
        let mut nid: NotifyIconDataW = zeroed();
        nid.cb_size = size_of::<NotifyIconDataW>() as u32;
        nid.h_wnd = hwnd;
        nid.u_id = TRAY_ICON_ID;
        nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.u_callback_message = WM_APP_TRAY;
        nid.h_icon = h_icon;
        fill_wide_buf(&mut nid.sz_tip, "PhoneMouse Server - Menunggu HP");
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn update_tray_tooltip(ui: &UiHandles) {
    let tip = if ui.cfg.connected.load(Ordering::Relaxed) {
        let dev = ui.cfg.client_name.lock().map(|g| g.clone()).unwrap_or_default();
        if dev.is_empty() {
            "PhoneMouse - Terhubung".to_string()
        } else {
            format!("PhoneMouse - Terhubung: {}", dev)
        }
    } else {
        format!("PhoneMouse - Menunggu HP (Port {})", TCP_PORT)
    };
    unsafe {
        let mut nid: NotifyIconDataW = zeroed();
        nid.cb_size = size_of::<NotifyIconDataW>() as u32;
        nid.h_wnd = ui.hwnd_main as Hwnd;
        nid.u_id = TRAY_ICON_ID;
        nid.u_flags = NIF_TIP;
        fill_wide_buf(&mut nid.sz_tip, &tip);
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn hide_to_tray(ui: &UiHandles) {
    unsafe {
        ShowWindow(ui.hwnd_main as Hwnd, SW_HIDE);
        if !ui.tray_tip_shown.swap(true, Ordering::Relaxed) {
            let mut nid: NotifyIconDataW = zeroed();
            nid.cb_size = size_of::<NotifyIconDataW>() as u32;
            nid.h_wnd = ui.hwnd_main as Hwnd;
            nid.u_id = TRAY_ICON_ID;
            nid.u_flags = NIF_INFO;
            nid.dw_info_flags = NIIF_INFO;
            fill_wide_buf(&mut nid.sz_info_title, "PhoneMouse berjalan di System Tray");
            fill_wide_buf(
                &mut nid.sz_info,
                "Server touchpad tetap aktif. Klik ikon di tray untuk membuka kembali, atau klik kanan untuk keluar.",
            );
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

fn restore_from_tray(hwnd: Hwnd) {
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 1);
    }
}

fn remove_tray_icon(hwnd: Hwnd) {
    unsafe {
        let mut nid: NotifyIconDataW = zeroed();
        nid.cb_size = size_of::<NotifyIconDataW>() as u32;
        nid.h_wnd = hwnd;
        nid.u_id = TRAY_ICON_ID;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_menu(hwnd: Hwnd) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        AppendMenuW(menu, MF_STRING, ID_TRAY_SHOW, wide("Buka PhoneMouse").as_ptr());
        AppendMenuW(menu, MF_STRING, ID_BTN_ADB_USB, wide("Aktifkan USB (ADB)").as_ptr());
        if let Some(ui) = UI.get() {
            if !ui.is_elevated {
                AppendMenuW(
                    menu,
                    MF_STRING,
                    ID_BTN_ELEVATE,
                    wide("Jalankan sebagai Admin (untuk Taskbar)").as_ptr(),
                );
            }
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, wide("Keluar (Hentikan Server)").as_ptr());

        let mut pt = Point { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, null());
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(menu);
    }
}

fn copy_to_clipboard(hwnd: Hwnd, text: &str) -> bool {
    let w = wide(text);
    let bytes = w.len() * 2;
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(w.as_ptr(), ptr, w.len());
            GlobalUnlock(hmem);
            SetClipboardData(CF_UNICODETEXT, hmem);
        }
        CloseClipboard();
        true
    }
}

fn format_ip_display() -> String {
    let ips = get_local_ipv4_addresses();
    if ips.is_empty() {
        format!("127.0.0.1 : {}  (hanya USB ADB)", TCP_PORT)
    } else {
        ips.iter()
            .take(2)
            .map(|ip| format!("{} : {}", ip, TCP_PORT))
            .collect::<Vec<_>>()
            .join("   |   ")
    }
}

fn update_ui_texts() {
    let Some(ui) = UI.get() else { return };
    unsafe {
        let ip_text = wide(&format_ip_display());
        SetWindowTextW(ui.hwnd_ip_label as Hwnd, ip_text.as_ptr());

        let sens = wide(&format!("{:.1}x", ui.cfg.sensitivity()));
        SetWindowTextW(ui.hwnd_sens_val as Hwnd, sens.as_ptr());

        let scr = wide(&format!("{:.1}x", ui.cfg.scroll_speed()));
        SetWindowTextW(ui.hwnd_scroll_val as Hwnd, scr.as_ptr());

        if let Ok(log) = ui.cfg.last_log.lock() {
            let log_w = wide(&log);
            SetWindowTextW(ui.hwnd_log as Hwnd, log_w.as_ptr());
        }
        InvalidateRect(ui.hwnd_main as Hwnd, null(), 1);
    }
    update_tray_tooltip(ui);
}

unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize {
    match msg {
        WM_APP_REFRESH => {
            update_ui_texts();
            0
        }
        WM_APP_SHOW_WINDOW => {
            restore_from_tray(hwnd);
            0
        }
        WM_APP_FORCE_EXIT => {
            DestroyWindow(hwnd);
            0
        }
        WM_APP_TRAY => {
            let ev = (l_param & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                restore_from_tray(hwnd);
            } else if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            0
        }
        WM_SIZE => {
            if w_param == SIZE_MINIMIZED {
                if let Some(ui) = UI.get() {
                    hide_to_tray(ui);
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_CLOSE => {
            // Keep server running in System Tray when user closes the window
            if let Some(ui) = UI.get() {
                hide_to_tray(ui);
                return 0;
            }
            DestroyWindow(hwnd);
            0
        }
        WM_HSCROLL => {
            if let Some(ui) = UI.get() {
                let ctrl = l_param as usize;
                if ctrl == ui.hwnd_slider_sens {
                    let pos = SendMessageW(ui.hwnd_slider_sens as Hwnd, TBM_GETPOS, 0, 0) as i32;
                    let val = (pos.clamp(5, 30) as f32) / 10.0;
                    ui.cfg.set_sensitivity(val);
                    let txt = wide(&format!("{:.1}x", val));
                    SetWindowTextW(ui.hwnd_sens_val as Hwnd, txt.as_ptr());
                } else if ctrl == ui.hwnd_slider_scroll {
                    let pos = SendMessageW(ui.hwnd_slider_scroll as Hwnd, TBM_GETPOS, 0, 0) as i32;
                    let val = (pos.clamp(5, 30) as f32) / 10.0;
                    ui.cfg.set_scroll_speed(val);
                    let txt = wide(&format!("{:.1}x", val));
                    SetWindowTextW(ui.hwnd_scroll_val as Hwnd, txt.as_ptr());
                }
            }
            0
        }
        WM_COMMAND => {
            let id = w_param & 0xFFFF;
            if let Some(ui) = UI.get() {
                match id {
                    ID_TRAY_SHOW => {
                        restore_from_tray(hwnd);
                    }
                    ID_BTN_HIDE_TRAY => {
                        hide_to_tray(ui);
                    }
                    ID_TRAY_EXIT | ID_BTN_EXIT_APP => {
                        DestroyWindow(hwnd);
                    }
                    ID_BTN_ELEVATE => {
                        if relaunch_as_admin("--no-elevate --force-new") {
                            DestroyWindow(hwnd);
                        } else {
                            ui.cfg.set_log("Izin Admin dibatalkan. Klik kanan/kiri pada Taskbar tetap butuh mode Admin.");
                        }
                    }
                    ID_BTN_COPY_IP => {
                        let ips = get_local_ipv4_addresses();
                        let to_copy = ips
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "127.0.0.1".to_string());
                        if copy_to_clipboard(hwnd, &to_copy) {
                            ui.cfg.set_log(format!("IP {} disalin ke clipboard.", to_copy));
                        }
                    }
                    ID_BTN_REFRESH_IP => {
                        ui.cfg.set_log("Daftar alamat IP lokal diperbarui.");
                    }
                    ID_BTN_ADB_USB => {
                        let cfg = Arc::clone(&ui.cfg);
                        cfg.set_log("Menghubungkan jalur kabel USB (ADB)...");
                        thread::spawn(move || match setup_adb_reverse(TCP_PORT) {
                            Ok(msg) => cfg.set_log(msg),
                            Err(err) => cfg.set_log(err),
                        });
                    }
                    ID_BTN_INSTALL_APK => {
                        let cfg = Arc::clone(&ui.cfg);
                        cfg.set_log("Menginstall PhoneMouse.apk ke HP lewat USB...");
                        thread::spawn(move || match install_apk_via_adb() {
                            Ok(msg) => cfg.set_log(msg),
                            Err(err) => cfg.set_log(err),
                        });
                    }
                    _ => {}
                }
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            let hdc = w_param as Hdc;
            let ctrl = l_param as usize;
            SetBkMode(hdc, TRANSPARENT);
            if let Some(ui) = UI.get() {
                if ctrl == ui.hwnd_log {
                    SetTextColor(hdc, COLOR_MUTED);
                    return ui.brush_bg as isize;
                }
                SetTextColor(hdc, COLOR_INK);
                return ui.brush_card as isize;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_PAINT => {
            let mut ps: PaintStruct = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(ui) = UI.get() {
                let sc = ui.dpi_scale;
                let bg_rect = Rect {
                    left: 0,
                    top: 0,
                    right: s(520, sc),
                    bottom: s(600, sc),
                };
                FillRect(hdc, &bg_rect, ui.brush_bg as Handle);

                let pen = CreatePen(PS_SOLID, 1, COLOR_BORDER);
                let old_pen = SelectObject(hdc, pen);
                let old_brush = SelectObject(hdc, ui.brush_card as Handle);

                // Card 1: Connection Status + Wi-Fi/LAN IP
                RoundRect(hdc, s(20, sc), s(74, sc), s(464, sc), s(204, sc), s(12, sc), s(12, sc));
                // Card 2: USB ADB Helper
                RoundRect(hdc, s(20, sc), s(218, sc), s(464, sc), s(318, sc), s(12, sc), s(12, sc));
                // Card 3: Sensitivity & Scroll
                RoundRect(hdc, s(20, sc), s(332, sc), s(464, sc), s(458, sc), s(12, sc), s(12, sc));

                SetBkMode(hdc, TRANSPARENT);

                let old_font = SelectObject(hdc, ui.font_title as Handle);
                SetTextColor(hdc, COLOR_INK);
                let title = wide("PhoneMouse");
                let mut r_title = Rect {
                    left: s(22, sc),
                    top: s(18, sc),
                    right: s(230, sc),
                    bottom: s(50, sc),
                };
                DrawTextW(hdc, title.as_ptr(), -1, &mut r_title, 0);

                SelectObject(hdc, ui.font_body as Handle);
                SetTextColor(hdc, COLOR_MUTED);
                let mode_tag = if ui.is_elevated {
                    "Mode Admin (Taskbar OK)"
                } else {
                    "Mode Normal (Taskbar Terbatas)"
                };
                let sub = wide(&format!("{}  |  {}", get_computer_name(), mode_tag));
                let mut r_sub = Rect {
                    left: s(22, sc),
                    top: s(47, sc),
                    right: s(320, sc),
                    bottom: s(68, sc),
                };
                DrawTextW(hdc, sub.as_ptr(), -1, &mut r_sub, 0);

                let connected = ui.cfg.connected.load(Ordering::Relaxed);
                let pill_bg = CreateSolidBrush(if connected { COLOR_TEAL_BG } else { COLOR_AMBER_BG });
                let pill_pen = CreatePen(PS_SOLID, 1, if connected { COLOR_GREEN } else { COLOR_AMBER });
                SelectObject(hdc, pill_bg);
                SelectObject(hdc, pill_pen);
                RoundRect(hdc, s(294, sc), s(22, sc), s(464, sc), s(52, sc), s(15, sc), s(15, sc));

                let dot_brush = CreateSolidBrush(if connected { COLOR_GREEN } else { COLOR_AMBER });
                SelectObject(hdc, dot_brush);
                Ellipse(hdc, s(306, sc), s(32, sc), s(316, sc), s(42, sc));

                SelectObject(hdc, ui.font_section as Handle);
                SetTextColor(hdc, COLOR_INK);
                let status_str = if connected { "Terhubung" } else { "Menunggu HP" };
                let status_w = wide(status_str);
                let mut r_st = Rect {
                    left: s(324, sc),
                    top: s(28, sc),
                    right: s(458, sc),
                    bottom: s(48, sc),
                };
                DrawTextW(hdc, status_w.as_ptr(), -1, &mut r_st, 0);

                DeleteObject(pill_bg);
                DeleteObject(pill_pen);
                DeleteObject(dot_brush);

                SelectObject(hdc, ui.font_section as Handle);
                SetTextColor(hdc, COLOR_INK);

                let s1 = wide("1. Koneksi Wi-Fi / LAN / USB Tethering");
                let mut r1 = Rect { left: s(36, sc), top: s(86, sc), right: s(448, sc), bottom: s(108, sc) };
                DrawTextW(hdc, s1.as_ptr(), -1, &mut r1, 0);

                SelectObject(hdc, ui.font_body as Handle);
                SetTextColor(hdc, COLOR_MUTED);
                let s1_hint = wide("Aplikasi Android mendeteksi PC otomatis di jaringan yang sama, atau masukkan IP:");
                let mut r1h = Rect { left: s(36, sc), top: s(108, sc), right: s(448, sc), bottom: s(128, sc) };
                DrawTextW(hdc, s1_hint.as_ptr(), -1, &mut r1h, 0);

                SelectObject(hdc, ui.font_section as Handle);
                SetTextColor(hdc, COLOR_INK);
                let s2 = wide("2. Koneksi Kabel USB Langsung (Android ADB)");
                let mut r2 = Rect { left: s(36, sc), top: s(230, sc), right: s(448, sc), bottom: s(252, sc) };
                DrawTextW(hdc, s2.as_ptr(), -1, &mut r2, 0);

                SelectObject(hdc, ui.font_body as Handle);
                SetTextColor(hdc, COLOR_MUTED);
                let s2_hint = wide("Colok kabel USB + aktifkan USB Debugging di HP (tanpa Wi-Fi/hotspot):");
                let mut r2h = Rect { left: s(36, sc), top: s(251, sc), right: s(448, sc), bottom: s(270, sc) };
                DrawTextW(hdc, s2_hint.as_ptr(), -1, &mut r2h, 0);

                SelectObject(hdc, ui.font_section as Handle);
                SetTextColor(hdc, COLOR_INK);
                let s3 = wide("3. Kecepatan Kursor & Scroll");
                let mut r3 = Rect { left: s(36, sc), top: s(344, sc), right: s(448, sc), bottom: s(366, sc) };
                DrawTextW(hdc, s3.as_ptr(), -1, &mut r3, 0);

                SelectObject(hdc, ui.font_body as Handle);
                SetTextColor(hdc, COLOR_MUTED);
                let lbl_k = wide("Sensitivitas Kursor");
                let mut rk = Rect { left: s(36, sc), top: s(374, sc), right: s(170, sc), bottom: s(396, sc) };
                DrawTextW(hdc, lbl_k.as_ptr(), -1, &mut rk, 0);

                let lbl_s = wide("Kecepatan Scroll");
                let mut rs = Rect { left: s(36, sc), top: s(418, sc), right: s(170, sc), bottom: s(440, sc) };
                DrawTextW(hdc, lbl_s.as_ptr(), -1, &mut rs, 0);

                SelectObject(hdc, old_font);
                SelectObject(hdc, old_pen);
                SelectObject(hdc, old_brush);
                DeleteObject(pen);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_DESTROY => {
            remove_tray_icon(hwnd);
            win_input::release_all();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn make_font(height: i32, weight: i32, face: &str) -> Handle {
    let f = wide(face);
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            f.as_ptr(),
        )
    }
}

fn main() {
    let is_headless = std::env::args().any(|a| a == "--headless");
    let start_in_tray = std::env::args().any(|a| a == "--tray");
    let no_elevate = std::env::args().any(|a| a == "--no-elevate");
    let force_new = std::env::args().any(|a| a == "--force-new");

    // If an instance is already running in the tray (and we're not forcing elevation replacement),
    // restore it immediately without triggering another UAC prompt.
    if !is_headless && !force_new {
        unsafe {
            let cls = wide("PhoneMouseServerWindow");
            let existing = FindWindowW(cls.as_ptr(), null());
            if !existing.is_null() {
                PostMessageW(existing, WM_APP_SHOW_WINDOW, 0, 0);
                return;
            }
        }
    }

    let my_il = get_current_integrity_rid();
    let taskbar_il = get_taskbar_integrity_rid();
    let is_elevated = my_il >= IL_HIGH;

    // On systems where Explorer/Taskbar runs at High IL (Admin), Windows UIPI blocks mouse clicks
    // from Medium IL processes. Automatically prompt official UAC elevation so taskbar clicks work.
    if !is_headless && !no_elevate && my_il < taskbar_il {
        let args = if start_in_tray {
            "--tray --no-elevate --force-new"
        } else {
            "--no-elevate --force-new"
        };
        if relaunch_as_admin(args) {
            return;
        }
    }

    // Prevent duplicate GUI instances; when elevating via --force-new, close the old non-elevated instance first.
    if !is_headless {
        unsafe {
            let cls = wide("PhoneMouseServerWindow");
            if force_new {
                let existing = FindWindowW(cls.as_ptr(), null());
                if !existing.is_null() {
                    PostMessageW(existing, WM_APP_FORCE_EXIT, 0, 0);
                    thread::sleep(std::time::Duration::from_millis(350));
                }
            }
            let mutex_name = wide("Global\\PhoneMouseServerSingleInstance");
            let _mutex = CreateMutexW(null_mut(), 0, mutex_name.as_ptr());
            if !force_new && GetLastError() == ERROR_ALREADY_EXISTS {
                let existing = FindWindowW(cls.as_ptr(), null());
                if !existing.is_null() {
                    PostMessageW(existing, WM_APP_SHOW_WINDOW, 0, 0);
                }
                return;
            }
        }
    }

    let cfg = SharedConfig::new();
    start_servers(Arc::clone(&cfg));

    if is_headless {
        loop {
            thread::sleep(std::time::Duration::from_secs(60));
        }
    }

    unsafe {
        SetProcessDPIAware();

        let icc = InitCommonControlsEx {
            dw_size: size_of::<InitCommonControlsEx>() as u32,
            dw_icc: ICC_BAR_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let screen_dc = GetDC(null_mut());
        let dpi = if !screen_dc.is_null() {
            let d = GetDeviceCaps(screen_dc, 88);
            ReleaseDC(null_mut(), screen_dc);
            d
        } else {
            96
        };
        let sc = (dpi as f32 / 96.0).max(1.0);

        let h_inst = GetModuleHandleW(null());
        let class_name = wide("PhoneMouseServerWindow");
        let brush_bg = CreateSolidBrush(COLOR_BG);
        let brush_card = CreateSolidBrush(COLOR_CARD);
        let h_icon = create_app_icon();

        let wc = WndClassW {
            style: 0x0003,
            lpfn_wnd_proc: wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon,
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: brush_bg,
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let title = wide("PhoneMouse Server");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            s(500, sc),
            s(588, sc),
            null_mut(),
            null_mut(),
            h_inst,
            null_mut(),
        );

        // Allow tray icon & single-instance restore messages across Windows UIPI levels
        ChangeWindowMessageFilterEx(hwnd, WM_APP_TRAY, MSGFLT_ALLOW, null_mut());
        ChangeWindowMessageFilterEx(hwnd, WM_APP_SHOW_WINDOW, MSGFLT_ALLOW, null_mut());
        ChangeWindowMessageFilterEx(hwnd, WM_APP_FORCE_EXIT, MSGFLT_ALLOW, null_mut());

        let font_title = make_font(s(22, sc), 700, "Segoe UI");
        let font_section = make_font(s(14, sc), 600, "Segoe UI");
        let font_body = make_font(s(13, sc), 400, "Segoe UI");
        let font_mono = make_font(s(15, sc), 600, "Consolas");

        let cls_static = wide("STATIC");
        let cls_button = wide("BUTTON");
        let cls_track = wide("msctls_trackbar32");

        let ip_init = wide(&format_ip_display());
        let hwnd_ip_label = CreateWindowExW(
            0,
            cls_static.as_ptr(),
            ip_init.as_ptr(),
            WS_CHILD | WS_VISIBLE | SS_LEFT,
            s(36, sc),
            s(132, sc),
            s(412, sc),
            s(24, sc),
            hwnd,
            null_mut(),
            h_inst,
            null_mut(),
        );
        SendMessageW(hwnd_ip_label, WM_SETFONT, font_mono as usize, 1);

        let btn_copy = CreateWindowExW(
            0,
            cls_button.as_ptr(),
            wide("Salin IP").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
            s(36, sc),
            s(162, sc),
            s(110, sc),
            s(30, sc),
            hwnd,
            ID_BTN_COPY_IP as Handle,
            h_inst,
            null_mut(),
        );
        SendMessageW(btn_copy, WM_SETFONT, font_body as usize, 1);

        let btn_ref = CreateWindowExW(
            0,
            cls_button.as_ptr(),
            wide("Refresh IP").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
            s(156, sc),
            s(162, sc),
            s(110, sc),
            s(30, sc),
            hwnd,
            ID_BTN_REFRESH_IP as Handle,
            h_inst,
            null_mut(),
        );
        SendMessageW(btn_ref, WM_SETFONT, font_body as usize, 1);

        let btn_adb = CreateWindowExW(
            0,
            cls_button.as_ptr(),
            wide("Aktifkan USB (ADB)").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
            s(36, sc),
            s(276, sc),
            s(194, sc),
            s(32, sc),
            hwnd,
            ID_BTN_ADB_USB as Handle,
            h_inst,
            null_mut(),
        );
        SendMessageW(btn_adb, WM_SETFONT, font_body as usize, 1);

        let btn_apk = CreateWindowExW(
            0,
            cls_button.as_ptr(),
            wide("Install APK ke HP (USB)").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
            s(242, sc),
            s(276, sc),
            s(206, sc),
            s(32, sc),
            hwnd,
            ID_BTN_INSTALL_APK as Handle,
            h_inst,
            null_mut(),
        );
        SendMessageW(btn_apk, WM_SETFONT, font_body as usize, 1);

        let hwnd_slider_sens = CreateWindowExW(
            0,
            cls_track.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | TBS_HORZ | TBS_AUTOTICKS,
            s(174, sc),
            s(370, sc),
            s(220, sc),
            s(30, sc),
            hwnd,
            ID_SLIDER_SENS as Handle,
            h_inst,
            null_mut(),
        );
        SendMessageW(hwnd_slider_sens, TBM_SETRANGE, 1, ((30isize) << 16) | 5);
        SendMessageW(hwnd_slider_sens, TBM_SETTICFREQ, 5, 0);
        SendMessageW(hwnd_slider_sens, TBM_SETPOS, 1, 15);

        let hwnd_sens_val = CreateWindowExW(
            0,
            cls_static.as_ptr(),
            wide("1.5x").as_ptr(),
            WS_CHILD | WS_VISIBLE | SS_LEFT,
            s(404, sc),
            s(374, sc),
            s(48, sc),
            s(22, sc),
            hwnd,
            null_mut(),
            h_inst,
            null_mut(),
        );
        SendMessageW(hwnd_sens_val, WM_SETFONT, font_section as usize, 1);

        let hwnd_slider_scroll = CreateWindowExW(
            0,
            cls_track.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | TBS_HORZ | TBS_AUTOTICKS,
            s(174, sc),
            s(414, sc),
            s(220, sc),
            s(30, sc),
            hwnd,
            ID_SLIDER_SCROLL as Handle,
            h_inst,
            null_mut(),
        );
        SendMessageW(hwnd_slider_scroll, TBM_SETRANGE, 1, ((30isize) << 16) | 5);
        SendMessageW(hwnd_slider_scroll, TBM_SETTICFREQ, 5, 0);
        SendMessageW(hwnd_slider_scroll, TBM_SETPOS, 1, 12);

        let hwnd_scroll_val = CreateWindowExW(
            0,
            cls_static.as_ptr(),
            wide("1.2x").as_ptr(),
            WS_CHILD | WS_VISIBLE | SS_LEFT,
            s(404, sc),
            s(418, sc),
            s(48, sc),
            s(22, sc),
            hwnd,
            null_mut(),
            h_inst,
            null_mut(),
        );
        SendMessageW(hwnd_scroll_val, WM_SETFONT, font_section as usize, 1);

        // Footer actions: Sembunyikan ke Tray, Mode Admin (if needed), & Keluar
        if is_elevated {
            let btn_tray = CreateWindowExW(
                0,
                cls_button.as_ptr(),
                wide("Sembunyikan ke Tray").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                s(20, sc),
                s(470, sc),
                s(214, sc),
                s(32, sc),
                hwnd,
                ID_BTN_HIDE_TRAY as Handle,
                h_inst,
                null_mut(),
            );
            SendMessageW(btn_tray, WM_SETFONT, font_body as usize, 1);

            let btn_exit = CreateWindowExW(
                0,
                cls_button.as_ptr(),
                wide("Keluar (Hentikan Server)").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                s(250, sc),
                s(470, sc),
                s(214, sc),
                s(32, sc),
                hwnd,
                ID_BTN_EXIT_APP as Handle,
                h_inst,
                null_mut(),
            );
            SendMessageW(btn_exit, WM_SETFONT, font_body as usize, 1);
        } else {
            let btn_elev = CreateWindowExW(
                0,
                cls_button.as_ptr(),
                wide("Jalankan sbg Admin").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                s(20, sc),
                s(470, sc),
                s(154, sc),
                s(32, sc),
                hwnd,
                ID_BTN_ELEVATE as Handle,
                h_inst,
                null_mut(),
            );
            SendMessageW(btn_elev, WM_SETFONT, font_body as usize, 1);

            let btn_tray = CreateWindowExW(
                0,
                cls_button.as_ptr(),
                wide("Ke Tray").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                s(184, sc),
                s(470, sc),
                s(132, sc),
                s(32, sc),
                hwnd,
                ID_BTN_HIDE_TRAY as Handle,
                h_inst,
                null_mut(),
            );
            SendMessageW(btn_tray, WM_SETFONT, font_body as usize, 1);

            let btn_exit = CreateWindowExW(
                0,
                cls_button.as_ptr(),
                wide("Keluar").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                s(326, sc),
                s(470, sc),
                s(138, sc),
                s(32, sc),
                hwnd,
                ID_BTN_EXIT_APP as Handle,
                h_inst,
                null_mut(),
            );
            SendMessageW(btn_exit, WM_SETFONT, font_body as usize, 1);
        }

        let log_msg = if is_elevated {
            format!("Mode Admin aktif (port {}). Klik Taskbar & semua jendela didukung.", TCP_PORT)
        } else if my_il < taskbar_il {
            "Perhatian: Taskbar berjalan di mode Admin. Klik 'Jalankan sbg Admin' agar bisa klik Taskbar.".to_string()
        } else {
            format!("Server aktif di port {}. Tutup (X) atau minimize untuk masuk System Tray.", TCP_PORT)
        };
        let log_init = wide(&log_msg);
        let hwnd_log = CreateWindowExW(
            0,
            cls_static.as_ptr(),
            log_init.as_ptr(),
            WS_CHILD | WS_VISIBLE | SS_LEFT,
            s(22, sc),
            s(510, sc),
            s(442, sc),
            s(34, sc),
            hwnd,
            null_mut(),
            h_inst,
            null_mut(),
        );
        SendMessageW(hwnd_log, WM_SETFONT, font_body as usize, 1);

        let hwnd_usize = hwnd as usize;
        let _ = UI.set(UiHandles {
            cfg: Arc::clone(&cfg),
            hwnd_main: hwnd_usize,
            hwnd_ip_label: hwnd_ip_label as usize,
            hwnd_sens_val: hwnd_sens_val as usize,
            hwnd_scroll_val: hwnd_scroll_val as usize,
            hwnd_slider_sens: hwnd_slider_sens as usize,
            hwnd_slider_scroll: hwnd_slider_scroll as usize,
            hwnd_log: hwnd_log as usize,
            brush_bg: brush_bg as usize,
            brush_card: brush_card as usize,
            font_title: font_title as usize,
            font_section: font_section as usize,
            font_body: font_body as usize,
            dpi_scale: sc,
            is_elevated,
            tray_tip_shown: AtomicBool::new(false),
        });

        if let Ok(mut cb) = cfg.on_ui_update.lock() {
            *cb = Some(Box::new(move || {
                PostMessageW(hwnd_usize as Hwnd, WM_APP_REFRESH, 0, 0);
            }));
        }

        // Register System Tray icon right at startup
        add_tray_icon(hwnd, h_icon);

        if start_in_tray {
            ShowWindow(hwnd, SW_HIDE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
        }

        let mut msg: Msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
