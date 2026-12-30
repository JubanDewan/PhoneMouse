use std::ffi::c_void;
use std::net::Ipv4Addr;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_INTEGRITY_LEVEL: u32 = 25;
const SW_SHOWNORMAL: i32 = 1;

pub const IL_MEDIUM: u32 = 0x2000;
pub const IL_HIGH: u32 = 0x3000;

type Handle = *mut c_void;

#[repr(C)]
struct SidAndAttributes {
    sid: *mut c_void,
    attributes: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> Handle;
    fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> Handle;
    fn CloseHandle(h_object: Handle) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(process_handle: Handle, desired_access: u32, token_handle: *mut Handle) -> i32;
    fn GetTokenInformation(
        token_handle: Handle,
        token_information_class: u32,
        token_information: *mut c_void,
        token_information_length: u32,
        return_length: *mut u32,
    ) -> i32;
    fn GetSidSubAuthorityCount(p_sid: *mut c_void) -> *mut u8;
    fn GetSidSubAuthority(p_sid: *mut c_void, n_sub_authority: u32) -> *mut u32;
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> Handle;
    fn GetWindowThreadProcessId(h_wnd: Handle, lpdw_process_id: *mut u32) -> u32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: Handle,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> isize;
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn query_process_integrity_rid(h_proc: Handle) -> Option<u32> {
    unsafe {
        let mut h_tok: Handle = null_mut();
        if OpenProcessToken(h_proc, TOKEN_QUERY, &mut h_tok) == 0 || h_tok.is_null() {
            return None;
        }
        let mut len: u32 = 0;
        GetTokenInformation(h_tok, TOKEN_INTEGRITY_LEVEL, null_mut(), 0, &mut len);
        if len < std::mem::size_of::<SidAndAttributes>() as u32 {
            CloseHandle(h_tok);
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        let ok = GetTokenInformation(
            h_tok,
            TOKEN_INTEGRITY_LEVEL,
            buf.as_mut_ptr() as *mut c_void,
            len,
            &mut len,
        );
        CloseHandle(h_tok);
        if ok == 0 {
            return None;
        }
        let label = &*(buf.as_ptr() as *const SidAndAttributes);
        if label.sid.is_null() {
            return None;
        }
        let count_ptr = GetSidSubAuthorityCount(label.sid);
        if count_ptr.is_null() || *count_ptr == 0 {
            return None;
        }
        let sub_idx = (*count_ptr as u32) - 1;
        let rid_ptr = GetSidSubAuthority(label.sid, sub_idx);
        if rid_ptr.is_null() {
            return None;
        }
        Some(*rid_ptr)
    }
}

pub fn get_current_integrity_rid() -> u32 {
    unsafe { query_process_integrity_rid(GetCurrentProcess()).unwrap_or(IL_MEDIUM) }
}

pub fn get_taskbar_integrity_rid() -> u32 {
    unsafe {
        let cls = wide_z("Shell_TrayWnd");
        let h_tray = FindWindowW(cls.as_ptr(), null());
        if h_tray.is_null() {
            return IL_MEDIUM;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(h_tray, &mut pid);
        if pid == 0 {
            return IL_MEDIUM;
        }
        let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h_proc.is_null() {
            // Access denied when opening explorer.exe from Medium IL implies explorer is elevated (High IL)
            return IL_HIGH;
        }
        let rid = query_process_integrity_rid(h_proc).unwrap_or(IL_MEDIUM);
        CloseHandle(h_proc);
        rid
    }
}

pub fn relaunch_as_admin(extra_args: &str) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = wide_z("runas");
    let file = wide_z(&exe.to_string_lossy());
    let params = wide_z(extra_args);
    let res = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            if extra_args.is_empty() { null() } else { params.as_ptr() },
            null(),
            SW_SHOWNORMAL,
        )
    };
    res > 32
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MibIpAddrRow {
    dw_addr: u32,
    dw_index: u32,
    dw_mask: u32,
    dw_bcast_addr: u32,
    dw_reasm_size: u32,
    unused1: u16,
    w_type: u16,
}

#[link(name = "iphlpapi")]
extern "system" {
    fn GetIpAddrTable(p_ip_addr_table: *mut u8, pdw_size: *mut u32, b_order: i32) -> u32;
}

pub fn get_local_ipv4_addresses() -> Vec<String> {
    let mut size: u32 = 0;
    let first = unsafe { GetIpAddrTable(std::ptr::null_mut(), &mut size, 1) };
    if first != ERROR_INSUFFICIENT_BUFFER || size < 4 {
        return Vec::new();
    }

    let mut buf = vec![0u8; size as usize];
    let res = unsafe { GetIpAddrTable(buf.as_mut_ptr(), &mut size, 1) };
    if res != 0 {
        return Vec::new();
    }

    let count = u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    let row_size = std::mem::size_of::<MibIpAddrRow>();
    let mut ips = Vec::new();

    for i in 0..count {
        let offset = 4 + i * row_size;
        if offset + row_size > buf.len() {
            break;
        }
        let row = unsafe { *(buf.as_ptr().add(offset) as *const MibIpAddrRow) };
        let octets = row.dw_addr.to_ne_bytes();
        let ip = Ipv4Addr::new(octets[0], octets[1], octets[2], octets[3]);
        if ip.is_loopback() || ip.is_unspecified() || ip.is_link_local() {
            continue;
        }
        let s = ip.to_string();
        if !ips.contains(&s) {
            ips.push(s);
        }
    }

    // Prioritize private LAN / USB tethering ranges (192.168.*, 10.*, 172.16-31.*)
    ips.sort_by_key(|ip| {
        if ip.starts_with("192.168.") {
            0
        } else if ip.starts_with("10.") {
            1
        } else if ip.starts_with("172.") {
            2
        } else {
            3
        }
    });
    ips
}

pub fn get_computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows-PC".to_string())
}

fn find_adb_executable() -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("adb.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let candidate = PathBuf::from(local_app)
            .join("Android")
            .join("Sdk")
            .join("platform-tools")
            .join("adb.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("adb.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn setup_adb_reverse(port: u16) -> Result<String, String> {
    let adb = find_adb_executable().ok_or_else(|| {
        "adb.exe tidak ditemukan. Pastikan Android Platform Tools terpasang atau gunakan Wi-Fi / USB Tethering."
            .to_string()
    })?;

    let spec = format!("tcp:{}", port);
    let out = Command::new(&adb)
        .args(["reverse", &spec, &spec])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Gagal menjalankan adb: {}", e))?;

    if out.status.success() {
        Ok(format!(
            "USB ADB aktif (port {}). Buka aplikasi PhoneMouse di Android lalu ketuk tombol 'USB (ADB)'.",
            port
        ))
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if err.contains("no devices") || err.contains("not found") {
            Err("HP Android belum terdeteksi lewat USB. Sambungkan kabel data dan aktifkan USB Debugging di HP.".to_string())
        } else if err.contains("unauthorized") {
            Err("Izinkan dialog 'Allow USB Debugging' di layar HP Android terlebih dahulu.".to_string())
        } else {
            Err(format!("ADB gagal: {}", err))
        }
    }
}

pub fn install_apk_via_adb() -> Result<String, String> {
    let adb = find_adb_executable().ok_or_else(|| {
        "adb.exe tidak ditemukan di PC ini.".to_string()
    })?;

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    let candidates = [
        exe_dir.join("PhoneMouse.apk"),
        exe_dir.join("..").join("dist").join("PhoneMouse.apk"),
        PathBuf::from("PhoneMouse.apk"),
    ];
    let apk = candidates
        .iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "File PhoneMouse.apk tidak ditemukan di folder yang sama dengan PhoneMouse.exe.".to_string())?;

    let out = Command::new(&adb)
        .args(["install", "-r", &apk.to_string_lossy()])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Gagal menjalankan adb install: {}", e))?;

    if out.status.success() {
        Ok("PhoneMouse.apk berhasil di-install ke HP Android lewat USB.".to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !err.is_empty() { err } else { stdout };
        Err(format!("Install APK gagal: {}", msg))
    }
}
