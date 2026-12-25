//! Keyboard shortcuts the user can change (Settings > Shortcuts).
//!
//! The app already listens for fixed keys (Space plays and pauses, F goes full screen...).
//! Rather than rewrite each of those handlers, a key the user picked for an action is turned
//! into that action's default key before the handlers see it, and the default key of an
//! action that was moved or turned off stops working.

use crate::store;
use gpui_kit::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Something a key (or a controller button) can do.
pub struct Action {
    pub id: &'static str,
    /// the text shown in Settings (a translation key)
    pub label: &'static str,
    pub icon: &'static str,
    /// the key the app listens for: `key` or `shift+key`
    pub default: &'static str,
}

pub const ACTIONS: &[Action] = &[
    Action { id: "play_pause", label: "Play / pause", icon: "play", default: "space" },
    Action { id: "play_pause_alt", label: "Play / pause (second key)", icon: "play", default: "k" },
    Action { id: "seek_back_5", label: "Rewind 5 seconds", icon: "chevron-left", default: "left" },
    Action { id: "seek_forward_5", label: "Forward 5 seconds", icon: "chevron-right", default: "right" },
    Action { id: "seek_back_10", label: "Rewind 10 seconds", icon: "chevron-left", default: "j" },
    Action { id: "seek_forward_10", label: "Forward 10 seconds", icon: "chevron-right", default: "l" },
    Action { id: "seek_start", label: "Go to the start", icon: "chevron-left", default: "home" },
    Action { id: "seek_end", label: "Go to the end", icon: "chevron-right", default: "end" },
    Action { id: "volume_up", label: "Volume up", icon: "chevron-up", default: "up" },
    Action { id: "volume_down", label: "Volume down", icon: "chevron-down", default: "down" },
    Action { id: "mute", label: "Mute", icon: "x", default: "m" },
    Action { id: "captions", label: "Subtitles/CC", icon: "captions", default: "c" },
    Action { id: "frame_back", label: "Previous frame (paused)", icon: "chevron-left", default: "," },
    Action { id: "frame_forward", label: "Next frame (paused)", icon: "chevron-right", default: "." },
    Action { id: "speed_down", label: "Slower", icon: "gauge", default: "shift+," },
    Action { id: "speed_up", label: "Faster", icon: "gauge", default: "shift+." },
    Action { id: "audio_only", label: "Audio only", icon: "headphones", default: "a" },
    Action { id: "ab_a", label: "Repeat: mark the start (A)", icon: "repeat", default: "shift+a" },
    Action { id: "ab_b", label: "Repeat: mark the end (B)", icon: "repeat", default: "shift+b" },
    Action { id: "ab_clear", label: "Repeat: clear", icon: "repeat", default: "shift+x" },
    Action { id: "aspect", label: "Aspect ratio", icon: "ratio", default: "z" },
    Action { id: "fullscreen", label: "Full screen (video)", icon: "maximize-2", default: "f" },
    Action { id: "windowed", label: "Windowed full screen", icon: "maximize-2", default: "'" },
    Action { id: "theater", label: "Theater mode", icon: "picture-in-picture", default: "t" },
    Action { id: "miniplayer", label: "Miniplayer", icon: "picture-in-picture", default: "i" },
    Action { id: "next", label: "Next video", icon: "chevron-right", default: "shift+n" },
    Action { id: "previous", label: "Previous video", icon: "chevron-left", default: "shift+p" },
    Action { id: "go_back", label: "Go back a page", icon: "chevron-left", default: "backspace" },
    Action { id: "search", label: "Search", icon: "search", default: "/" },
    Action { id: "watch_later", label: "Save to Watch later", icon: "clock", default: "shift+w" },
    Action { id: "save_playlist", label: "Save to playlist…", icon: "bookmark", default: "shift+s" },
    Action { id: "download", label: "Download", icon: "download", default: "shift+d" },
    Action { id: "tab_new", label: "New tab", icon: "plus", default: "ctrl+t" },
    Action { id: "tab_close", label: "Close tab", icon: "x", default: "ctrl+w" },
    Action { id: "tab_next", label: "Next tab", icon: "chevron-right", default: "ctrl+tab" },
    Action { id: "tab_prev", label: "Previous tab", icon: "chevron-left", default: "ctrl+shift+tab" },
    Action { id: "refresh", label: "Refresh", icon: "rotate-cw", default: "f5" },
    Action { id: "escape", label: "Close / back out (Esc)", icon: "x", default: "escape" },
    Action { id: "page_up", label: "Page up", icon: "chevron-up", default: "pageup" },
    Action { id: "page_down", label: "Page down", icon: "chevron-down", default: "pagedown" },
    Action { id: "app_fullscreen", label: "Fill the whole screen (app)", icon: "enter-fullscreen", default: "f11" },
];

/// The key an action is bound to when nothing was changed.
pub fn default_chord(id: &str) -> Option<&'static str> {
    ACTIONS.iter().find(|a| a.id == id).map(|a| a.default)
}

/// The key an action currently answers to ("none" when it was turned off).
pub fn effective(id: &str, overrides: &[(String, String)]) -> String {
    overrides
        .iter()
        .find(|(i, _)| i == id)
        .map(|(_, c)| c.clone())
        .unwrap_or_else(|| default_chord(id).unwrap_or("none").to_string())
}

fn set_override(list: &mut Vec<(String, String)>, id: &str, chord: &str) {
    list.retain(|(i, _)| i != id);
    if default_chord(id) != Some(chord) {
        list.push((id.to_string(), chord.to_string()));
    }
}

/// Gives `chord` to an action. Whatever else had that key loses it.
pub fn set_binding(id: &str, chord: &str) {
    store::update_settings(|s| {
        let holders: Vec<&'static str> = ACTIONS
            .iter()
            .filter(|a| a.id != id && effective(a.id, &s.shortcuts) == chord)
            .map(|a| a.id)
            .collect();
        for holder in holders {
            set_override(&mut s.shortcuts, holder, "none");
        }
        set_override(&mut s.shortcuts, id, chord);
    });
}

pub fn reset_binding(id: &str) {
    store::update_settings(|s| s.shortcuts.retain(|(i, _)| i != id));
}

pub fn reset_all() {
    store::update_settings(|s| s.shortcuts.clear());
}

/// The key as the app names it, with its modifiers: "shift+a", "ctrl+t", "space"...
pub fn chord_of(ev: &KeyDownEvent) -> String {
    let m = &ev.keystroke.modifiers;
    let key = crate::ui::app::shortcut_key(&ev.keystroke.key).to_lowercase();
    let mut s = String::new();
    if m.control {
        s.push_str("ctrl+");
    }
    if m.alt {
        s.push_str("alt+");
    }
    if m.shift {
        s.push_str("shift+");
    }
    s.push_str(&key);
    s
}

/// How a key is written on screen.
pub fn display(chord: &str) -> String {
    if chord == "none" {
        return "—".to_string();
    }
    chord
        .split('+')
        .map(|part| match part {
            "space" => "Space".to_string(),
            "left" => "←".to_string(),
            "right" => "→".to_string(),
            "up" => "↑".to_string(),
            "down" => "↓".to_string(),
            "ctrl" => "Ctrl".to_string(),
            "alt" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            p if p.chars().count() == 1 => p.to_uppercase(),
            p => {
                let mut c = p.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

pub enum Translated {
    /// no change
    Same,
    /// press this key instead
    To(KeyDownEvent),
    /// the key was turned off or moved to another action
    Ignore,
}

static BYPASS: AtomicBool = AtomicBool::new(false);

/// While on, `translate` leaves keys alone (a controller button already names the default key).
pub fn bypass(on: bool) {
    BYPASS.store(on, Ordering::SeqCst);
}

/// The keystroke a chord stands for: "ctrl+shift+tab", "shift+a", "space"...
pub fn keystroke_for(chord: &str) -> Keystroke {
    let mut modifiers = Modifiers::default();
    let mut key = chord;
    loop {
        if let Some(rest) = key.strip_prefix("ctrl+") {
            modifiers.control = true;
            key = rest;
        } else if let Some(rest) = key.strip_prefix("alt+") {
            modifiers.alt = true;
            key = rest;
        } else if let Some(rest) = key.strip_prefix("shift+") {
            modifiers.shift = true;
            key = rest;
        } else {
            break;
        }
    }
    Keystroke { modifiers, key: key.to_string(), key_char: None }
}

fn with_chord(ev: &KeyDownEvent, chord: &str) -> KeyDownEvent {
    let mut out = ev.clone();
    out.keystroke = keystroke_for(chord);
    out
}

/// Applies the user's shortcuts to a key press.
pub fn translate(ev: &KeyDownEvent) -> Translated {
    if BYPASS.load(Ordering::SeqCst) {
        return Translated::Same;
    }
    let overrides = store::settings_snapshot().shortcuts.clone();
    if overrides.is_empty() || ev.keystroke.modifiers.platform {
        return Translated::Same;
    }
    let chord = chord_of(ev);
    // a key the user gave to an action: it acts as that action's own key
    if let Some((id, _)) = overrides.iter().find(|(_, c)| *c == chord) {
        if let Some(default) = default_chord(id) {
            return Translated::To(with_chord(ev, default));
        }
    }
    // the own key of an action that was moved or turned off no longer works
    for a in ACTIONS {
        if a.default == chord && overrides.iter().any(|(id, c)| id == a.id && *c != chord) {
            return Translated::Ignore;
        }
    }
    Translated::Same
}

/// Whether releasing this key ends a press that acted as the Space key (play / pause).
pub fn releases_as_space(key: &str) -> bool {
    if BYPASS.load(Ordering::SeqCst) {
        return key == "space";
    }
    let chord = effective("play_pause", &store::settings_snapshot().shortcuts);
    chord == crate::ui::app::shortcut_key(key).to_lowercase()
}

static CAPTURING: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static CAPTURED: Mutex<Option<String>> = Mutex::new(None);

/// While on, key presses are recorded for Settings instead of being handled. It turns itself
/// off after a few seconds, so a forgotten capture never leaves the keyboard dead.
pub fn capturing() -> bool {
    CAPTURING.lock().ok().and_then(|c| *c).is_some_and(|until| std::time::Instant::now() < until)
}

pub fn set_capturing(on: bool) {
    if let Ok(mut c) = CAPTURING.lock() {
        *c = if on { Some(std::time::Instant::now() + std::time::Duration::from_secs(8)) } else { None };
    }
    if !on {
        if let Ok(mut c) = CAPTURED.lock() {
            *c = None;
        }
    }
}

pub fn capture(ev: &KeyDownEvent) {
    if matches!(ev.keystroke.key.as_str(), "shift" | "control" | "alt" | "platform" | "function") {
        return;
    }
    if let Ok(mut c) = CAPTURED.lock() {
        *c = Some(chord_of(ev));
    }
}

pub fn take_captured() -> Option<String> {
    CAPTURED.lock().ok().and_then(|mut c| c.take())
}
