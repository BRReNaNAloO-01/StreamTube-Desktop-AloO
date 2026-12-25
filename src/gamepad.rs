//! Game controller input: Xbox and other XInput controllers, on Windows.
//!
//! The left stick moves the mouse pointer and the right stick scrolls, like the desktop of
//! Steam Big Picture, so the whole app can be used from the couch. Every button can do any of
//! the actions of the keyboard shortcuts (Settings > Shortcuts) or the mouse (click, scroll),
//! alone or together with a second button ("RB + X"). PlayStation controllers work through
//! Steam Input or DS4Windows, which present them as Xbox controllers.

use crate::store;
use std::time::{Duration, Instant};

/// Whether this build can read controllers.
pub const SUPPORTED: bool = cfg!(windows);

/// The buttons that can be mapped: (id, label). The order is the one `Controller` keeps.
pub const BUTTONS: &[(&str, &str)] = &[
    ("a", "A"),
    ("b", "B"),
    ("x", "X"),
    ("y", "Y"),
    ("lb", "LB"),
    ("rb", "RB"),
    ("lt", "LT"),
    ("rt", "RT"),
    ("up", "D-pad up"),
    ("down", "D-pad down"),
    ("left", "D-pad left"),
    ("right", "D-pad right"),
    ("start", "Start"),
    ("back", "Back / Select"),
    ("l3", "Left stick click"),
    ("r3", "Right stick click"),
];

/// The buttons that can be held while pressing another one: (id, label).
pub const MODIFIERS: &[(&str, &str)] = &[("lb", "LB"), ("rb", "RB"), ("lt", "LT"), ("rt", "RT")];

/// What only a controller can do (the rest are the actions of `keymap::ACTIONS`): (id, label).
pub const PAD_ACTIONS: &[(&str, &str)] = &[
    ("mouse_left", "Mouse: left click"),
    ("mouse_right", "Mouse: right click"),
    ("mouse_middle", "Mouse: middle click"),
    ("scroll_up", "Scroll up"),
    ("scroll_down", "Scroll down"),
];

/// What each button does until the user changes it.
pub fn default_action(button: &str) -> &'static str {
    match button {
        "a" => "mouse_left",
        "b" => "go_back",
        "x" => "play_pause",
        "y" => "fullscreen",
        "lb" => "seek_back_10",
        "rb" => "seek_forward_10",
        "lt" => "speed_down",
        "rt" => "speed_up",
        "up" => "volume_up",
        "down" => "volume_down",
        "left" => "seek_back_5",
        "right" => "seek_forward_5",
        "start" => "next",
        "back" => "search",
        "l3" => "mouse_middle",
        "r3" => "mouse_right",
        _ => "none",
    }
}

/// The action of a button, or of a combination ("rb+x"), in the user's map.
pub fn action_for(button: &str, map: &[(String, String)]) -> String {
    map.iter()
        .find(|(b, _)| b == button)
        .map(|(_, a)| a.clone())
        .unwrap_or_else(|| if button.contains('+') { "none".to_string() } else { default_action(button).to_string() })
}

/// What the controller asks the app to do.
pub enum Out {
    /// a button went down: this action starts (a mouse button is pressed, a key is pressed...)
    Down(String),
    /// the button of a held action (a mouse button) was released
    Up(String),
}

/// How the sticks are read: set in Settings.
pub struct Config {
    pub map: Vec<(String, String)>,
    pub pointer: bool,
    pub scroll: bool,
    /// 1 slow, 2 normal, 3 fast
    pub speed: u32,
}

impl Config {
    pub fn from_settings() -> Config {
        let s = store::settings_snapshot();
        Config { map: s.gamepad_map.clone(), pointer: s.gamepad_pointer, scroll: s.gamepad_scroll, speed: s.gamepad_speed.clamp(1, 3) }
    }
}

#[cfg(windows)]
mod sys {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Gamepad {
        pub buttons: u16,
        pub left_trigger: u8,
        pub right_trigger: u8,
        pub thumb_lx: i16,
        pub thumb_ly: i16,
        pub thumb_rx: i16,
        pub thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct State {
        pub packet: u32,
        pub gamepad: Gamepad,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    #[link(name = "xinput")]
    unsafe extern "system" {
        pub fn XInputGetState(user: u32, state: *mut State) -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn GetCursorPos(point: *mut Point) -> i32;
        pub fn SetCursorPos(x: i32, y: i32) -> i32;
        pub fn mouse_event(flags: u32, dx: u32, dy: u32, data: u32, extra: usize);
    }

    pub const LEFT_DOWN: u32 = 0x0002;
    pub const LEFT_UP: u32 = 0x0004;
    pub const RIGHT_DOWN: u32 = 0x0008;
    pub const RIGHT_UP: u32 = 0x0010;
    pub const MIDDLE_DOWN: u32 = 0x0020;
    pub const MIDDLE_UP: u32 = 0x0040;
    pub const WHEEL: u32 = 0x0800;
    pub const HWHEEL: u32 = 0x1000;
}

/// Presses or releases a mouse button of the system pointer.
#[cfg(windows)]
pub fn mouse_button(action: &str, down: bool) {
    let flag = match (action, down) {
        ("mouse_left", true) => sys::LEFT_DOWN,
        ("mouse_left", false) => sys::LEFT_UP,
        ("mouse_right", true) => sys::RIGHT_DOWN,
        ("mouse_right", false) => sys::RIGHT_UP,
        ("mouse_middle", true) => sys::MIDDLE_DOWN,
        ("mouse_middle", false) => sys::MIDDLE_UP,
        _ => return,
    };
    // SAFETY: mouse_event only sends an input event to the system
    unsafe { sys::mouse_event(flag, 0, 0, 0, 0) };
}

#[cfg(not(windows))]
pub fn mouse_button(_action: &str, _down: bool) {}

/// Turns the mouse wheel by `notches` (positive scrolls up).
#[cfg(windows)]
pub fn wheel(notches: f32) {
    // SAFETY: mouse_event only sends an input event to the system
    unsafe { sys::mouse_event(sys::WHEEL, 0, 0, ((notches * 120.0) as i32) as u32, 0) };
}

#[cfg(not(windows))]
pub fn wheel(_notches: f32) {}

/// The controller state machine: it is fed once per frame and says what to do.
pub struct Controller {
    #[cfg(windows)]
    prev: [bool; 16],
    #[cfg(windows)]
    since: [Option<(Instant, Instant)>; 16],
    /// a button that is also a modifier waits for its release, to know whether it was used alone
    #[cfg(windows)]
    waiting: [bool; 16],
    #[cfg(windows)]
    combo_used: [bool; 16],
    #[cfg(windows)]
    held_action: [Option<String>; 16],
    #[cfg(windows)]
    carry: [f32; 3],
    next_scan: Option<Instant>,
}

impl Controller {
    pub fn new() -> Controller {
        Controller {
            #[cfg(windows)]
            prev: [false; 16],
            #[cfg(windows)]
            since: [None; 16],
            #[cfg(windows)]
            waiting: [false; 16],
            #[cfg(windows)]
            combo_used: [false; 16],
            #[cfg(windows)]
            held_action: Default::default(),
            #[cfg(windows)]
            carry: [0.0; 3],
            next_scan: None,
        }
    }

    #[cfg(not(windows))]
    pub fn tick(&mut self, _cfg: &Config, _active: bool) -> Vec<Out> {
        Vec::new()
    }

    /// Reads the controller and applies the sticks; returns the button actions that started
    /// or ended. `active` is whether the app's window has the focus (the pointer and the
    /// scrolling are only driven then).
    #[cfg(windows)]
    pub fn tick(&mut self, cfg: &Config, active: bool) -> Vec<Out> {
        let now = Instant::now();
        // looking for a controller that isn't there is slow: check once a second
        if self.next_scan.is_some_and(|t| now < t) {
            return Vec::new();
        }
        let mut down = [false; 16];
        let (mut lx, mut ly, mut rx, mut ry) = (0f32, 0f32, 0f32, 0f32);
        let mut found = false;
        for user in 0..4u32 {
            let mut state = sys::State::default();
            // SAFETY: XInputGetState only writes a State into the pointer it is given
            if unsafe { sys::XInputGetState(user, &mut state) } != 0 {
                continue;
            }
            found = true;
            let g = state.gamepad;
            let masks: [u16; 16] = [0x1000, 0x2000, 0x4000, 0x8000, 0x0100, 0x0200, 0, 0, 0x0001, 0x0002, 0x0004, 0x0008, 0x0010, 0x0020, 0x0040, 0x0080];
            for (i, mask) in masks.iter().enumerate() {
                if *mask != 0 && g.buttons & mask != 0 {
                    down[i] = true;
                }
            }
            down[6] |= g.left_trigger > 100;
            down[7] |= g.right_trigger > 100;
            let axis = |v: i16| (v as f32 / 32767.0).clamp(-1.0, 1.0);
            let pick = |cur: f32, v: f32| if v.abs() > cur.abs() { v } else { cur };
            lx = pick(lx, axis(g.thumb_lx));
            ly = pick(ly, axis(g.thumb_ly));
            rx = pick(rx, axis(g.thumb_rx));
            ry = pick(ry, axis(g.thumb_ry));
        }
        self.next_scan = if found { None } else { Some(now + Duration::from_secs(1)) };
        if !found {
            // a controller that was unplugged lets go of what it held
            let mut outs = Vec::new();
            for i in 0..16 {
                if let Some(a) = self.held_action[i].take() {
                    outs.push(Out::Up(a));
                }
                self.prev[i] = false;
                self.since[i] = None;
                self.waiting[i] = false;
            }
            return outs;
        }
        if active {
            self.sticks(cfg, lx, ly, rx, ry);
        }
        self.buttons(cfg, down, now, active)
    }

    #[cfg(windows)]
    fn sticks(&mut self, cfg: &Config, lx: f32, ly: f32, rx: f32, ry: f32) {
        // the dead zone: a stick at rest never reads exactly zero
        let dead = |v: f32| if v.abs() < 0.22 { 0.0 } else { (v.abs() - 0.22) / 0.78 * v.signum() };
        let gain = match cfg.speed {
            1 => 0.5,
            3 => 1.6,
            _ => 1.0,
        };
        if cfg.pointer {
            let (x, y) = (dead(lx), dead(ly));
            if x != 0.0 || y != 0.0 {
                // finer near the centre, fast at the edge
                self.carry[0] += x * x.abs() * 26.0 * gain;
                self.carry[1] += -y * y.abs() * 26.0 * gain;
                let (dx, dy) = (self.carry[0].trunc(), self.carry[1].trunc());
                self.carry[0] -= dx;
                self.carry[1] -= dy;
                if dx != 0.0 || dy != 0.0 {
                    let mut at = sys::Point::default();
                    // SAFETY: GetCursorPos writes a Point; SetCursorPos only moves the pointer
                    unsafe {
                        if sys::GetCursorPos(&mut at) != 0 {
                            sys::SetCursorPos(at.x + dx as i32, at.y + dy as i32);
                        }
                    }
                }
            } else {
                self.carry[0] = 0.0;
                self.carry[1] = 0.0;
            }
        }
        if cfg.scroll {
            let v = dead(ry);
            if v != 0.0 {
                self.carry[2] += v * v.abs() * 0.5 * gain;
                let whole = self.carry[2].trunc();
                if whole != 0.0 || self.carry[2].abs() >= 0.05 {
                    wheel(self.carry[2]);
                    self.carry[2] = 0.0;
                }
            } else {
                self.carry[2] = 0.0;
            }
            let h = dead(rx);
            if h != 0.0 {
                // SAFETY: mouse_event only sends an input event to the system
                unsafe { sys::mouse_event(sys::HWHEEL, 0, 0, (((h * h.abs() * 0.5 * gain) * 120.0) as i32) as u32, 0) };
            }
        }
    }

    #[cfg(windows)]
    fn buttons(&mut self, cfg: &Config, down: [bool; 16], now: Instant, active: bool) -> Vec<Out> {
        let mut outs = Vec::new();
        let modifiers: Vec<usize> = BUTTONS
            .iter()
            .enumerate()
            .filter(|(_, (id, _))| cfg.map.iter().any(|(k, _)| k.split_once('+').is_some_and(|(m, _)| m == *id)))
            .map(|(i, _)| i)
            .collect();
        for i in 0..16 {
            let id = BUTTONS[i].0;
            if down[i] && !self.prev[i] {
                self.since[i] = Some((now, now));
                self.combo_used[i] = false;
                if !active {
                    self.prev[i] = down[i];
                    continue;
                }
                // a combination: another button held, with an action for the pair
                let held = modifiers.iter().copied().find(|m| *m != i && down[*m] && cfg.map.iter().any(|(k, _)| *k == format!("{}+{id}", BUTTONS[*m].0)));
                if let Some(m) = held {
                    let action = action_for(&format!("{}+{id}", BUTTONS[m].0), &cfg.map);
                    self.combo_used[m] = true;
                    self.combo_used[i] = true;
                    self.start(i, action, &mut outs);
                } else if modifiers.contains(&i) {
                    // maybe the first button of a combination: decided when it is let go
                    self.waiting[i] = true;
                } else {
                    let action = action_for(id, &cfg.map);
                    self.start(i, action, &mut outs);
                }
            } else if down[i] && self.prev[i] {
                // held d-pad buttons repeat (volume, seeking, scrolling)
                if (8..12).contains(&i) && active && !self.combo_used[i] && self.held_action[i].is_none() {
                    if let Some((since, last)) = self.since[i] {
                        if now.duration_since(since) > Duration::from_millis(400) && now.duration_since(last) > Duration::from_millis(100) {
                            self.since[i] = Some((since, now));
                            outs.push(Out::Down(action_for(id, &cfg.map)));
                        }
                    }
                }
            } else if !down[i] && self.prev[i] {
                if let Some(a) = self.held_action[i].take() {
                    outs.push(Out::Up(a));
                }
                if self.waiting[i] && !self.combo_used[i] && active {
                    let action = action_for(id, &cfg.map);
                    self.start(i, action, &mut outs);
                    // a quick tap: it was only pressed, so let it go right away too
                    if let Some(a) = self.held_action[i].take() {
                        outs.push(Out::Up(a));
                    }
                }
                self.waiting[i] = false;
                self.since[i] = None;
            }
            self.prev[i] = down[i];
        }
        outs
    }

    #[cfg(windows)]
    fn start(&mut self, i: usize, action: String, outs: &mut Vec<Out>) {
        if action == "none" {
            return;
        }
        if action.starts_with("mouse_") {
            self.held_action[i] = Some(action.clone());
        }
        outs.push(Out::Down(action));
    }
}
