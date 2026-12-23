//! Game controller input: Xbox and other XInput controllers, on Windows.
//!
//! A button press becomes the key of the action the button is set to (Settings > Shortcuts),
//! so a controller can do whatever a key can. PlayStation controllers work through Steam Input
//! or DS4Windows, which present them as Xbox controllers.

use crate::store;

/// Whether this build can read controllers.
pub const SUPPORTED: bool = cfg!(windows);

/// The buttons that can be mapped: (id, label).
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

/// What each button does until the user changes it.
pub fn default_action(button: &str) -> &'static str {
    match button {
        "a" => "play_pause",
        "b" => "mute",
        "x" => "captions",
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
        "back" => "previous",
        "l3" => "theater",
        "r3" => "miniplayer",
        _ => "none",
    }
}

/// The action a button currently does ("none" when it does nothing).
pub fn action_for(button: &str, map: &[(String, String)]) -> String {
    map.iter()
        .find(|(b, _)| b == button)
        .map(|(_, a)| a.clone())
        .unwrap_or_else(|| default_action(button).to_string())
}

/// The action of a button, read from the saved settings.
pub fn action_now(button: &str) -> String {
    action_for(button, &store::settings_snapshot().gamepad_map)
}

#[cfg(windows)]
mod xinput {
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

    #[link(name = "xinput")]
    unsafe extern "system" {
        pub fn XInputGetState(user: u32, state: *mut State) -> u32;
    }
}

#[cfg(windows)]
struct Held {
    down: [Option<(std::time::Instant, std::time::Instant)>; 16],
    next_scan: Option<std::time::Instant>,
}

#[cfg(windows)]
static HELD: std::sync::Mutex<Held> = std::sync::Mutex::new(Held { down: [None; 16], next_scan: None });

/// The buttons that went down since the last call (held d-pad buttons repeat).
#[cfg(windows)]
pub fn poll() -> Vec<&'static str> {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    let Ok(mut held) = HELD.lock() else { return Vec::new() };
    // looking for a controller that isn't there is slow: check once a second
    if held.next_scan.is_some_and(|t| now < t) {
        return Vec::new();
    }
    let mut down = [false; 16];
    let mut found = false;
    for user in 0..4u32 {
        let mut state = xinput::State::default();
        // SAFETY: XInputGetState only writes a State into the pointer it is given
        if unsafe { xinput::XInputGetState(user, &mut state) } != 0 {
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
        if g.left_trigger > 100 {
            down[6] = true;
        }
        if g.right_trigger > 100 {
            down[7] = true;
        }
    }
    held.next_scan = if found { None } else { Some(now + Duration::from_secs(1)) };
    let mut out = Vec::new();
    for i in 0..16 {
        if down[i] {
            match held.down[i] {
                None => {
                    held.down[i] = Some((now, now));
                    out.push(BUTTONS[i].0);
                }
                Some((since, last)) => {
                    let repeats = (8..12).contains(&i);
                    if repeats && now.duration_since(since) > Duration::from_millis(400) && now.duration_since(last) > Duration::from_millis(100) {
                        held.down[i] = Some((since, now));
                        out.push(BUTTONS[i].0);
                    }
                }
            }
        } else {
            held.down[i] = None;
        }
    }
    out
}

#[cfg(not(windows))]
pub fn poll() -> Vec<&'static str> {
    Vec::new()
}
