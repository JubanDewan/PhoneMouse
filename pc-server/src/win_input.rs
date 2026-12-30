use std::mem::{size_of, zeroed};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

const MIN_CLICK_HOLD: Duration = Duration::from_millis(22);

const INPUT_MOUSE: u32 = 0;
const INPUT_KEYBOARD: u32 = 1;

const MOUSEEVENTF_MOVE: u32 = 0x0001;
const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;
const MOUSEEVENTF_WHEEL: u32 = 0x0800;
const MOUSEEVENTF_HWHEEL: u32 = 0x1000;

const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const KEYEVENTF_UNICODE: u32 = 0x0004;

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeybdInput {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
union InputUnion {
    mi: MouseInput,
    ki: KeybdInput,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Input {
    r#type: u32,
    u: InputUnion,
}

const _: () = assert!(size_of::<MouseInput>() == 32);
const _: () = assert!(size_of::<KeybdInput>() == 24);
const _: () = assert!(size_of::<Input>() == 40);

#[link(name = "user32")]
extern "system" {
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    fn VkKeyScanW(ch: u16) -> i16;
}

#[derive(Default)]
struct InputState {
    rem_x: f64,
    rem_y: f64,
    left_down: bool,
    right_down: bool,
    mid_down: bool,
    left_down_at: Option<Instant>,
    right_down_at: Option<Instant>,
    mid_down_at: Option<Instant>,
    ctrl_down: bool,
    alt_down: bool,
    win_down: bool,
    shift_down: bool,
}

static STATE: Mutex<InputState> = Mutex::new(InputState {
    rem_x: 0.0,
    rem_y: 0.0,
    left_down: false,
    right_down: false,
    mid_down: false,
    left_down_at: None,
    right_down_at: None,
    mid_down_at: None,
    ctrl_down: false,
    alt_down: false,
    win_down: false,
    shift_down: false,
});

fn send_inputs(inputs: &[Input]) -> bool {
    if inputs.is_empty() {
        return true;
    }
    let sent = unsafe {
        SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<Input>() as i32)
    };
    sent == inputs.len() as u32
}

fn mouse_input(dx: i32, dy: i32, mouse_data: u32, dw_flags: u32) -> Input {
    Input {
        r#type: INPUT_MOUSE,
        u: InputUnion {
            mi: MouseInput {
                dx,
                dy,
                mouse_data,
                dw_flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

fn key_input(w_vk: u16, w_scan: u16, dw_flags: u32) -> Input {
    Input {
        r#type: INPUT_KEYBOARD,
        u: InputUnion {
            ki: KeybdInput {
                w_vk,
                w_scan,
                dw_flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

pub fn move_mouse(dx: f64, dy: f64, sensitivity: f64) {
    let mut st = STATE.lock().unwrap();
    let sx = dx * sensitivity + st.rem_x;
    let sy = dy * sensitivity + st.rem_y;
    let ix = sx.trunc() as i32;
    let iy = sy.trunc() as i32;
    st.rem_x = sx - ix as f64;
    st.rem_y = sy - iy as f64;
    drop(st);

    if ix != 0 || iy != 0 {
        let inp = mouse_input(ix, iy, 0, MOUSEEVENTF_MOVE);
        send_inputs(&[inp]);
    }
}

pub fn mouse_button(btn: &str, action: &str) -> bool {
    let (down_flag, up_flag) = match btn {
        "L" => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        "R" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        "M" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        _ => return true,
    };

    let mut st = STATE.lock().unwrap();
    match action {
        "D" => {
            let now = Instant::now();
            match btn {
                "L" => {
                    st.left_down = true;
                    st.left_down_at = Some(now);
                }
                "R" => {
                    st.right_down = true;
                    st.right_down_at = Some(now);
                }
                "M" => {
                    st.mid_down = true;
                    st.mid_down_at = Some(now);
                }
                _ => {}
            }
            drop(st);
            send_inputs(&[mouse_input(0, 0, 0, down_flag)])
        }
        "U" => {
            let down_at = match btn {
                "L" => {
                    st.left_down = false;
                    st.left_down_at.take()
                }
                "R" => {
                    st.right_down = false;
                    st.right_down_at.take()
                }
                "M" => {
                    st.mid_down = false;
                    st.mid_down_at.take()
                }
                _ => None,
            };
            drop(st);
            // Enforce a brief press duration so Windows Taskbar / UWP / XAML never drop 0ms clicks
            if let Some(t0) = down_at {
                let elapsed = t0.elapsed();
                if elapsed < MIN_CLICK_HOLD {
                    thread::sleep(MIN_CLICK_HOLD - elapsed);
                }
            }
            send_inputs(&[mouse_input(0, 0, 0, up_flag)])
        }
        "T" => {
            drop(st);
            let ok1 = send_inputs(&[mouse_input(0, 0, 0, down_flag)]);
            thread::sleep(MIN_CLICK_HOLD);
            let ok2 = send_inputs(&[mouse_input(0, 0, 0, up_flag)]);
            ok1 && ok2
        }
        _ => true,
    }
}

pub fn scroll_mouse(dx: f64, dy: f64, scroll_speed: f64) {
    let mut inputs = Vec::with_capacity(2);
    let vy = (dy * scroll_speed).round() as i32;
    if vy != 0 {
        inputs.push(mouse_input(0, 0, vy as u32, MOUSEEVENTF_WHEEL));
    }
    let vx = (dx * scroll_speed).round() as i32;
    if vx != 0 {
        inputs.push(mouse_input(0, 0, vx as u32, MOUSEEVENTF_HWHEEL));
    }
    send_inputs(&inputs);
}

fn map_virtual_key(name: &str) -> Option<(u16, bool)> {
    match name {
        "ESC" => Some((0x1B, false)),
        "TAB" => Some((0x09, false)),
        "CTRL" => Some((0x11, false)),
        "ALT" => Some((0x12, false)),
        "WIN" => Some((0x5B, true)),
        "SHIFT" => Some((0x10, false)),
        "BACKSPACE" => Some((0x08, false)),
        "ENTER" => Some((0x0D, false)),
        "DELETE" => Some((0x2E, true)),
        "SPACE" => Some((0x20, false)),
        "LEFT" => Some((0x25, true)),
        "UP" => Some((0x26, true)),
        "RIGHT" => Some((0x27, true)),
        "DOWN" => Some((0x28, true)),
        "HOME" => Some((0x24, true)),
        "END" => Some((0x23, true)),
        "PGUP" => Some((0x21, true)),
        "PGDN" => Some((0x22, true)),
        _ => None,
    }
}

pub fn special_key(name: &str, action: &str) {
    let Some((vk, ext)) = map_virtual_key(name) else {
        return;
    };
    let ext_flag = if ext { KEYEVENTF_EXTENDEDKEY } else { 0 };

    let mut st = STATE.lock().unwrap();
    let set_mod = |st: &mut InputState, val: bool| match name {
        "CTRL" => st.ctrl_down = val,
        "ALT" => st.alt_down = val,
        "WIN" => st.win_down = val,
        "SHIFT" => st.shift_down = val,
        _ => {}
    };

    match action {
        "D" => {
            set_mod(&mut st, true);
            drop(st);
            send_inputs(&[key_input(vk, 0, ext_flag)]);
        }
        "U" => {
            set_mod(&mut st, false);
            drop(st);
            send_inputs(&[key_input(vk, 0, ext_flag | KEYEVENTF_KEYUP)]);
        }
        "T" => {
            drop(st);
            send_inputs(&[
                key_input(vk, 0, ext_flag),
                key_input(vk, 0, ext_flag | KEYEVENTF_KEYUP),
            ]);
        }
        _ => {}
    }
}

pub fn type_text(text: &str) {
    let has_shortcut_mod = {
        let st = STATE.lock().unwrap();
        st.ctrl_down || st.alt_down || st.win_down
    };

    let mut inputs = Vec::with_capacity(text.len() * 2);
    for ch in text.chars() {
        if ch == '\n' {
            inputs.push(key_input(0x0D, 0, 0));
            inputs.push(key_input(0x0D, 0, KEYEVENTF_KEYUP));
            continue;
        }
        if ch == '\r' {
            continue;
        }

        // When Ctrl/Alt/Win is held, Windows shortcuts require real virtual keys rather than KEYEVENTF_UNICODE.
        if has_shortcut_mod && (ch as u32) < 0x80 {
            let vk_res = unsafe { VkKeyScanW(ch as u16) };
            if vk_res != -1 {
                let vk = (vk_res & 0xFF) as u16;
                inputs.push(key_input(vk, 0, 0));
                inputs.push(key_input(vk, 0, KEYEVENTF_KEYUP));
                continue;
            }
        }

        let mut buf = [0u16; 2];
        for &mut unit in ch.encode_utf16(&mut buf) {
            inputs.push(key_input(0, unit, KEYEVENTF_UNICODE));
            inputs.push(key_input(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
    }
    send_inputs(&inputs);
}

pub fn release_all() {
    let mut inputs = Vec::new();
    let mut st = STATE.lock().unwrap();
    if st.left_down {
        st.left_down = false;
        inputs.push(mouse_input(0, 0, 0, MOUSEEVENTF_LEFTUP));
    }
    if st.right_down {
        st.right_down = false;
        inputs.push(mouse_input(0, 0, 0, MOUSEEVENTF_RIGHTUP));
    }
    if st.mid_down {
        st.mid_down = false;
        inputs.push(mouse_input(0, 0, 0, MOUSEEVENTF_MIDDLEUP));
    }
    if st.ctrl_down {
        st.ctrl_down = false;
        inputs.push(key_input(0x11, 0, KEYEVENTF_KEYUP));
    }
    if st.alt_down {
        st.alt_down = false;
        inputs.push(key_input(0x12, 0, KEYEVENTF_KEYUP));
    }
    if st.win_down {
        st.win_down = false;
        inputs.push(key_input(0x5B, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP));
    }
    if st.shift_down {
        st.shift_down = false;
        inputs.push(key_input(0x10, 0, KEYEVENTF_KEYUP));
    }
    st.rem_x = 0.0;
    st.rem_y = 0.0;
    drop(st);

    if !inputs.is_empty() {
        send_inputs(&inputs);
    }
    let _ = unsafe { zeroed::<Input>() };
}
