//! Keyboard shortcuts that also work while a game has the focus (Windows).
//! They act straight from the key event, so push-to-talk does not wait for
//! the window to redraw.

/// Shortcuts to choose from: what is saved, and the German name. The first
/// one means none.
pub const KEYS: [(&str, &str); 26] = [
    ("", "Keine"),
    ("control+alt+F1", "Strg+Alt+F1"),
    ("control+alt+F2", "Strg+Alt+F2"),
    ("control+alt+F3", "Strg+Alt+F3"),
    ("control+alt+F4", "Strg+Alt+F4"),
    ("control+alt+F5", "Strg+Alt+F5"),
    ("control+alt+F6", "Strg+Alt+F6"),
    ("control+alt+F7", "Strg+Alt+F7"),
    ("control+alt+F8", "Strg+Alt+F8"),
    ("control+alt+F9", "Strg+Alt+F9"),
    ("control+alt+F10", "Strg+Alt+F10"),
    ("control+alt+F11", "Strg+Alt+F11"),
    ("control+alt+F12", "Strg+Alt+F12"),
    ("F13", "F13"),
    ("F14", "F14"),
    ("F15", "F15"),
    ("F16", "F16"),
    ("F17", "F17"),
    ("F18", "F18"),
    ("F19", "F19"),
    ("F20", "F20"),
    ("F21", "F21"),
    ("F22", "F22"),
    ("F23", "F23"),
    ("F24", "F24"),
    ("Pause", "Pause"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    /// Mute and unmute the chosen input.
    Mute,
    /// The chosen input is on while the key is held.
    Talk,
    /// Load the preset after the last one loaded this way.
    Preset,
}

/// The input's new muted state for a key going down or up; `None` keeps it.
#[cfg_attr(not(windows), allow(dead_code))]
fn muted_after(role: Role, pressed: bool, muted: bool) -> Option<bool> {
    match role {
        Role::Mute => pressed.then_some(!muted),
        Role::Talk => Some(!pressed),
        Role::Preset => None,
    }
}

/// The preset to load after `last`.
#[cfg_attr(not(windows), allow(dead_code))]
fn next_preset<'a>(names: &'a [String], last: Option<&str>) -> Option<&'a String> {
    let next = last
        .and_then(|l| names.iter().position(|n| n == l))
        .map_or(0, |i| i + 1);
    names.get(next).or_else(|| names.first())
}

#[cfg(windows)]
pub use win::Hotkeys;

#[cfg(windows)]
mod win {
    use std::sync::{Arc, Mutex};

    use faderust_core::audio::Command;
    use faderust_core::AppState;
    use global_hotkey::hotkey::HotKey;
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

    use super::{muted_after, next_preset, Role};

    /// What the event handler needs; it can be set only once.
    #[derive(Default)]
    struct Bound {
        /// Device of the input to mute.
        input: String,
        keys: Vec<(u32, Role)>,
        preset: Option<String>,
    }

    static BOUND: Mutex<Bound> = Mutex::new(Bound {
        input: String::new(),
        keys: Vec::new(),
        preset: None,
    });

    fn on_key(state: &AppState, id: u32, pressed: bool) {
        let mut bound = BOUND.lock().unwrap_or_else(|e| e.into_inner());
        let Some(&(_, role)) = bound.keys.iter().find(|(k, _)| *k == id) else {
            return;
        };
        let config = state.config.lock().unwrap_or_else(|e| e.into_inner());
        if role == Role::Preset {
            let names: Vec<String> = config.presets.iter().map(|p| p.name.clone()).collect();
            drop(config);
            if let Some(name) = next_preset(&names, bound.preset.as_deref()).filter(|_| pressed) {
                bound.preset = Some(name.clone());
                if let Err(e) = faderust_core::load_preset(name.clone(), state) {
                    faderust_core::log::write(&e);
                }
            }
            return;
        }
        // Without a chosen input it is the first one.
        let input = config
            .inputs
            .iter()
            .position(|i| i.device == bound.input)
            .or((bound.input.is_empty() && !config.inputs.is_empty()).then_some(0));
        let change = input.and_then(|i| {
            muted_after(role, pressed, config.inputs[i].muted).map(|muted| (i, muted))
        });
        drop(config);
        if let Some((i, muted)) = change {
            if let Err(e) = faderust_core::send(state, Command::SetInputMuted(i, muted)) {
                faderust_core::log::write(&e);
            }
        }
    }

    pub struct Hotkeys {
        manager: GlobalHotKeyManager,
        registered: Vec<HotKey>,
    }

    impl Hotkeys {
        /// Has to be called on the thread that runs the window messages.
        pub fn new(state: Arc<AppState>) -> Option<Hotkeys> {
            let manager = GlobalHotKeyManager::new().ok()?;
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                on_key(&state, e.id, e.state == HotKeyState::Pressed);
            }));
            Some(Hotkeys {
                manager,
                registered: Vec::new(),
            })
        }

        /// Replaces all shortcuts. Returns those Windows did not give out
        /// (another program or another line here has them).
        pub fn bind(&mut self, input: &str, keys: &[(Role, &str)]) -> Vec<String> {
            for key in self.registered.drain(..) {
                let _ = self.manager.unregister(key);
            }
            let mut ids = Vec::new();
            let mut taken = Vec::new();
            for (role, name) in keys.iter().filter(|(_, k)| !k.is_empty()) {
                match name.parse::<HotKey>() {
                    Ok(key) if self.manager.register(key).is_ok() => {
                        self.registered.push(key);
                        ids.push((key.id(), *role));
                    }
                    _ => taken.push((*name).to_string()),
                }
            }
            let mut bound = BOUND.lock().unwrap_or_else(|e| e.into_inner());
            bound.input = input.to_string();
            bound.keys = ids;
            taken
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_toggles_on_press_and_talk_follows_the_key() {
        assert_eq!(muted_after(Role::Mute, true, false), Some(true));
        assert_eq!(muted_after(Role::Mute, false, true), None);
        assert_eq!(muted_after(Role::Talk, true, true), Some(false));
        assert_eq!(muted_after(Role::Talk, false, false), Some(true));
        assert_eq!(muted_after(Role::Preset, true, false), None);
    }

    #[test]
    fn presets_go_round() {
        let names = vec!["a".to_string(), "b".to_string()];
        assert_eq!(next_preset(&names, None), Some(&names[0]));
        assert_eq!(next_preset(&names, Some("a")), Some(&names[1]));
        assert_eq!(next_preset(&names, Some("b")), Some(&names[0]));
        assert_eq!(next_preset(&[], Some("a")), None);
    }
}
