use crate::network::get_computer_name;
use crate::win_input;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

pub const TCP_PORT: u16 = 8765;
pub const UDP_DISCOVERY_PORT: u16 = 8766;

pub struct SharedConfig {
    /// Stored as f32 bits for lock-free reads on hot mouse-move path
    pub sensitivity_bits: AtomicU32,
    pub scroll_speed_bits: AtomicU32,
    pub connected: AtomicBool,
    pub client_name: Mutex<String>,
    pub client_addr: Mutex<String>,
    pub last_log: Mutex<String>,
    pub on_ui_update: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

impl SharedConfig {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            sensitivity_bits: AtomicU32::new(1.5_f32.to_bits()),
            scroll_speed_bits: AtomicU32::new(1.2_f32.to_bits()),
            connected: AtomicBool::new(false),
            client_name: Mutex::new(String::new()),
            client_addr: Mutex::new(String::new()),
            last_log: Mutex::new(format!("Server aktif di port {}. Menunggu koneksi HP.", TCP_PORT)),
            on_ui_update: Mutex::new(None),
        })
    }

    pub fn sensitivity(&self) -> f64 {
        f32::from_bits(self.sensitivity_bits.load(Ordering::Relaxed)) as f64
    }

    pub fn set_sensitivity(&self, v: f32) {
        self.sensitivity_bits.store(v.to_bits(), Ordering::Relaxed);
    }

    pub fn scroll_speed(&self) -> f64 {
        f32::from_bits(self.scroll_speed_bits.load(Ordering::Relaxed)) as f64
    }

    pub fn set_scroll_speed(&self, v: f32) {
        self.scroll_speed_bits.store(v.to_bits(), Ordering::Relaxed);
    }

    pub fn set_log(&self, msg: impl Into<String>) {
        if let Ok(mut lock) = self.last_log.lock() {
            *lock = msg.into();
        }
        self.notify_ui();
    }

    pub fn notify_ui(&self) {
        if let Ok(cb) = self.on_ui_update.lock() {
            if let Some(f) = cb.as_ref() {
                f();
            }
        }
    }
}

pub fn start_servers(cfg: Arc<SharedConfig>) {
    let cfg_udp = Arc::clone(&cfg);
    thread::spawn(move || run_udp_discovery(cfg_udp));

    let cfg_tcp = Arc::clone(&cfg);
    thread::spawn(move || run_tcp_server(cfg_tcp));
}

fn run_udp_discovery(cfg: Arc<SharedConfig>) {
    let Ok(sock) = UdpSocket::bind(("0.0.0.0", UDP_DISCOVERY_PORT)) else {
        cfg.set_log("Info: Port UDP discovery sedang dipakai, koneksi manual/USB tetap aktif.");
        return;
    };
    let _ = sock.set_broadcast(true);
    let pc_name = get_computer_name();
    let reply = format!("PHONEMOUSE_OK|{}|{}", pc_name, TCP_PORT);
    let mut buf = [0u8; 256];

    loop {
        if let Ok((n, src)) = sock.recv_from(&mut buf) {
            if let Ok(msg) = std::str::from_utf8(&buf[..n]) {
                if msg.trim() == "PHONEMOUSE_DISCOVER" {
                    let _ = sock.send_to(reply.as_bytes(), src);
                }
            }
        }
    }
}

fn run_tcp_server(cfg: Arc<SharedConfig>) {
    let listener = match TcpListener::bind(("0.0.0.0", TCP_PORT)) {
        Ok(l) => l,
        Err(e) => {
            cfg.set_log(format!("Gagal membuka port {}: {}", TCP_PORT, e));
            return;
        }
    };

    for stream_res in listener.incoming() {
        let Ok(stream) = stream_res else {
            continue;
        };
        let cfg_c = Arc::clone(&cfg);
        thread::spawn(move || handle_client(stream, cfg_c));
    }
}

fn handle_client(stream: TcpStream, cfg: Arc<SharedConfig>) {
    let _ = stream.set_nodelay(true);
    let peer = stream
        .peer_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "Unknown".to_string());

    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);

    cfg.connected.store(true, Ordering::Relaxed);
    if let Ok(mut addr) = cfg.client_addr.lock() {
        *addr = peer.clone();
    }
    if let Ok(mut name) = cfg.client_name.lock() {
        *name = format!("Android ({})", peer);
    }
    cfg.set_log(format!("Terhubung dengan perangkat {}", peer));

    let welcome = format!("WELCOME {}\n", get_computer_name());
    let _ = writer.write_all(welcome.as_bytes());

    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
                if trimmed.is_empty() {
                    continue;
                }
                dispatch_command(trimmed, &mut writer, &cfg, &peer);
            }
        }
    }

    win_input::release_all();
    cfg.connected.store(false, Ordering::Relaxed);
    if let Ok(mut name) = cfg.client_name.lock() {
        name.clear();
    }
    cfg.set_log(format!("Koneksi dari {} terputus. Menunggu HP.", peer));
}

fn dispatch_command(cmd: &str, writer: &mut TcpStream, cfg: &SharedConfig, peer: &str) {
    let mut parts = cmd.splitn(4, ' ');
    let Some(op) = parts.next() else {
        return;
    };

    match op {
        "M" => {
            if let (Some(dx_s), Some(dy_s)) = (parts.next(), parts.next()) {
                if let (Ok(dx), Ok(dy)) = (dx_s.parse::<f64>(), dy_s.parse::<f64>()) {
                    win_input::move_mouse(dx, dy, cfg.sensitivity());
                }
            }
        }
        "C" => {
            if let (Some(btn), Some(act)) = (parts.next(), parts.next()) {
                if !win_input::mouse_button(btn, act) {
                    cfg.set_log("Klik diblokir Windows (UIPI). Jalankan sebagai Admin untuk klik Taskbar/App Admin.");
                }
            }
        }
        "S" => {
            if let (Some(dx_s), Some(dy_s)) = (parts.next(), parts.next()) {
                if let (Ok(dx), Ok(dy)) = (dx_s.parse::<f64>(), dy_s.parse::<f64>()) {
                    win_input::scroll_mouse(dx, dy, cfg.scroll_speed());
                }
            }
        }
        "T" => {
            if let Some(b64) = cmd.strip_prefix("T ") {
                if let Some(bytes) = decode_base64(b64) {
                    if let Ok(text) = String::from_utf8(bytes) {
                        win_input::type_text(&text);
                    }
                }
            }
        }
        "K" => {
            if let (Some(key), Some(act)) = (parts.next(), parts.next()) {
                win_input::special_key(key, act);
            }
        }
        "P" => {
            if let Some(ts) = parts.next() {
                let pong = format!("PONG {}\n", ts);
                let _ = writer.write_all(pong.as_bytes());
            }
        }
        "HELLO" => {
            let dev = cmd.strip_prefix("HELLO ").unwrap_or("Android").trim();
            if !dev.is_empty() {
                if let Ok(mut name) = cfg.client_name.lock() {
                    *name = format!("{} ({})", dev, peer);
                }
                cfg.set_log(format!("Terhubung: {} ({})", dev, peer));
            }
        }
        "RELEASE" => {
            win_input::release_all();
        }
        _ => {}
    }
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;

    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            b'=' | b' ' | b'\r' | b'\n' => continue,
            _ => return None,
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}
