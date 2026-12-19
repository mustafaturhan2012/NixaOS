use crate::drivers::pci::{self, PciDevice};
use crate::drivers::virtio::{VirtioInputDevice, VirtioInputEvent};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;

const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_WHEEL: u16 = 8;

const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;

const BTN_LEFT: u16 = 272;
const BTN_RIGHT: u16 = 273;
const BTN_MIDDLE: u16 = 274;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Backspace,
    Tab,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Delete,
    Home,
    End,
    Super,
    Space,
    F1,
    F2,
    F3,
    F4,
    F11,
}

#[derive(Clone, Copy)]
pub struct KeyEvent {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
}

#[derive(Clone, Copy)]
pub struct InputState {
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub left_down: bool,
    pub right_down: bool,
    pub left_pressed: bool,
    pub left_released: bool,
    pub right_pressed: bool,
    pub wheel_delta: i32,
    pub mouse_moved: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub super_down: bool,
    pub key_queue: [Option<KeyEvent>; 32],
    pub key_head: usize,
    pub key_tail: usize,
    pub tablet_active: bool,
    pub kbd_active: bool,
}

impl InputState {
    pub const fn new() -> Self {
        Self {
            mouse_x: 640,
            mouse_y: 360,
            left_down: false,
            right_down: false,
            left_pressed: false,
            left_released: false,
            right_pressed: false,
            wheel_delta: 0,
            mouse_moved: false,
            shift: false,
            ctrl: false,
            alt: false,
            super_down: false,
            key_queue: [None; 32],
            key_head: 0,
            key_tail: 0,
            tablet_active: false,
            kbd_active: false,
        }
    }

    pub fn push_key(&mut self, ev: KeyEvent) {
        let next = (self.key_head + 1) % self.key_queue.len();
        if next != self.key_tail {
            self.key_queue[self.key_head] = Some(ev);
            self.key_head = next;
        }
    }

    pub fn pop_key(&mut self) -> Option<KeyEvent> {
        if self.key_tail == self.key_head {
            return None;
        }
        let ev = self.key_queue[self.key_tail].take();
        self.key_tail = (self.key_tail + 1) % self.key_queue.len();
        ev
    }
}

static mut DEVICES: [VirtioInputDevice; 4] = [
    VirtioInputDevice::empty(),
    VirtioInputDevice::empty(),
    VirtioInputDevice::empty(),
    VirtioInputDevice::empty(),
];
static mut DEVICE_COUNT: usize = 0;
static mut STATE: InputState = InputState::new();
static mut SCREEN_W: i32 = 1280;
static mut SCREEN_H: i32 = 720;

pub fn init(ecam_base: u64, screen_w: i32, screen_h: i32) {
    unsafe {
        SCREEN_W = screen_w.max(320);
        SCREEN_H = screen_h.max(200);
        STATE.mouse_x = SCREEN_W / 2;
        STATE.mouse_y = SCREEN_H / 2;
    }

    let mut pci_devs = [PciDevice {
        ecam_base: 0,
        bus: 0,
        dev: 0,
        func: 0,
        vendor_id: 0,
        device_id: 0,
    }; 16];
    let n = pci::scan_virtio(ecam_base, &mut pci_devs);
    crate::kprintln!("[VIRTIO] Found {} VirtIO PCI devices", n);

    for i in 0..n {
        let d = pci_devs[i];
        // Strictly match modern VirtIO input device ID (0x1052)
        if d.device_id != 0x1052 {
            continue;
        }
        if let Some(vdev) = VirtioInputDevice::probe(&d) {
            let name = core::str::from_utf8(&vdev.name[..vdev.name_len]).unwrap_or("unknown");
            crate::kprintln!(
                "[VIRTIO] Input {}:{} id={:#x} '{}' tablet={} mouse={} kbd={}",
                d.dev,
                d.func,
                d.device_id,
                name,
                vdev.is_tablet,
                vdev.is_mouse,
                vdev.is_keyboard
            );
            unsafe {
                if vdev.is_tablet || vdev.is_mouse {
                    STATE.tablet_active = true;
                }
                if vdev.is_keyboard {
                    STATE.kbd_active = true;
                }
                if DEVICE_COUNT < DEVICES.len() {
                    DEVICES[DEVICE_COUNT] = vdev;
                    DEVICE_COUNT += 1;
                }
            }
        }
    }
}

pub fn poll_frame() -> &'static mut InputState {
    unsafe {
        STATE.left_pressed = false;
        STATE.left_released = false;
        STATE.right_pressed = false;
        STATE.wheel_delta = 0;
        STATE.mouse_moved = false;

        let count = DEVICE_COUNT;
        for i in 0..count {
            let dev = &mut DEVICES[i];
            let mut budget = 64;
            while budget > 0 {
                budget -= 1;
                let Some(ev) = dev.poll_event() else { break };
                handle_event(ev);
            }
        }
        &mut STATE
    }
}

fn handle_event(ev: VirtioInputEvent) {
    unsafe {
        match ev.event_type {
            EV_SYN => {}
            EV_ABS => {
                if ev.code == ABS_X {
                    let nx = ((ev.value.clamp(0, 32767) as i64) * (SCREEN_W - 1) as i64 / 32767) as i32;
                    if nx != STATE.mouse_x {
                        STATE.mouse_x = nx;
                        STATE.mouse_moved = true;
                    }
                } else if ev.code == ABS_Y {
                    let ny = ((ev.value.clamp(0, 32767) as i64) * (SCREEN_H - 1) as i64 / 32767) as i32;
                    if ny != STATE.mouse_y {
                        STATE.mouse_y = ny;
                        STATE.mouse_moved = true;
                    }
                }
            }
            EV_REL => {
                if ev.code == REL_X {
                    STATE.mouse_x = (STATE.mouse_x + ev.value).clamp(0, SCREEN_W - 1);
                    STATE.mouse_moved = true;
                } else if ev.code == REL_Y {
                    STATE.mouse_y = (STATE.mouse_y + ev.value).clamp(0, SCREEN_H - 1);
                    STATE.mouse_moved = true;
                } else if ev.code == REL_WHEEL {
                    STATE.wheel_delta += ev.value;
                }
            }
            EV_KEY => {
                let pressed = ev.value != 0;
                match ev.code {
                    BTN_LEFT => {
                        if pressed && !STATE.left_down {
                            STATE.left_pressed = true;
                        } else if !pressed && STATE.left_down {
                            STATE.left_released = true;
                        }
                        STATE.left_down = pressed;
                    }
                    BTN_RIGHT => {
                        if pressed && !STATE.right_down {
                            STATE.right_pressed = true;
                        }
                        STATE.right_down = pressed;
                    }
                    BTN_MIDDLE => {}
                    42 | 54 => STATE.shift = pressed,
                    29 | 97 => STATE.ctrl = pressed,
                    56 | 100 => STATE.alt = pressed,
                    125 | 126 => {
                        STATE.super_down = pressed;
                        if ev.value == 1 {
                            STATE.push_key(KeyEvent {
                                key: Key::Super,
                                ctrl: STATE.ctrl,
                                alt: STATE.alt,
                                shift: STATE.shift,
                                super_key: true,
                            });
                        }
                    }
                    code if ev.value == 1 || ev.value == 2 => {
                        if let Some(key) = map_evdev_key(code, STATE.shift) {
                            STATE.push_key(KeyEvent {
                                key,
                                ctrl: STATE.ctrl,
                                alt: STATE.alt,
                                shift: STATE.shift,
                                super_key: STATE.super_down,
                            });
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn map_evdev_key(code: u16, shift: bool) -> Option<Key> {
    let ch = |lo: char, hi: char| Some(Key::Char(if shift { hi } else { lo }));
    match code {
        1 => Some(Key::Escape),
        2 => ch('1', '!'),
        3 => ch('2', '@'),
        4 => ch('3', '#'),
        5 => ch('4', '$'),
        6 => ch('5', '%'),
        7 => ch('6', '^'),
        8 => ch('7', '&'),
        9 => ch('8', '*'),
        10 => ch('9', '('),
        11 => ch('0', ')'),
        12 => ch('-', '_'),
        13 => ch('=', '+'),
        14 => Some(Key::Backspace),
        15 => Some(Key::Tab),
        16 => ch('q', 'Q'),
        17 => ch('w', 'W'),
        18 => ch('e', 'E'),
        19 => ch('r', 'R'),
        20 => ch('t', 'T'),
        21 => ch('y', 'Y'),
        22 => ch('u', 'U'),
        23 => ch('i', 'I'),
        24 => ch('o', 'O'),
        25 => ch('p', 'P'),
        26 => ch('[', '{'),
        27 => ch(']', '}'),
        28 => Some(Key::Enter),
        30 => ch('a', 'A'),
        31 => ch('s', 'S'),
        32 => ch('d', 'D'),
        33 => ch('f', 'F'),
        34 => ch('g', 'G'),
        35 => ch('h', 'H'),
        36 => ch('j', 'J'),
        37 => ch('k', 'K'),
        38 => ch('l', 'L'),
        39 => ch(';', ':'),
        40 => ch('\'', '"'),
        41 => ch('`', '~'),
        43 => ch('\\', '|'),
        44 => ch('z', 'Z'),
        45 => ch('x', 'X'),
        46 => ch('c', 'C'),
        47 => ch('v', 'V'),
        48 => ch('b', 'B'),
        49 => ch('n', 'N'),
        50 => ch('m', 'M'),
        51 => ch(',', '<'),
        52 => ch('.', '>'),
        53 => ch('/', '?'),
        57 => Some(Key::Space),
        59 => Some(Key::F1),
        60 => Some(Key::F2),
        61 => Some(Key::F3),
        62 => Some(Key::F4),
        87 => Some(Key::F11),
        102 => Some(Key::Home),
        103 => Some(Key::Up),
        105 => Some(Key::Left),
        106 => Some(Key::Right),
        107 => Some(Key::End),
        108 => Some(Key::Down),
        111 => Some(Key::Delete),
        _ => None,
    }
}
