//! A MIDI controller on the mixer: its faders and knobs move strips and
//! masters, its buttons mute them. Which control does what is learned by
//! moving it. Like the keyboard shortcuts it acts straight from the event.

use serde::{Deserialize, Serialize};

/// What a control works on.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Target {
    /// An output's master (by label), else an input (by device).
    pub output: bool,
    pub name: String,
    /// A mute button, else a fader.
    pub mute: bool,
}

/// A button or fader of the controller: the status byte (kind and channel)
/// and the number of the control or note.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Control {
    pub status: u8,
    pub number: u8,
}

impl std::fmt::Display for Control {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = if self.status & 0xF0 == NOTE_ON {
            "Note"
        } else {
            "CC"
        };
        write!(f, "{kind} {}", self.number)?;
        match self.status & 0x0F {
            0 => Ok(()),
            channel => write!(f, " ({})", channel + 1),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Binding {
    pub control: Control,
    pub target: Target,
}

const NOTE_ON: u8 = 0x90;
const CC: u8 = 0xB0;

/// The control and value (0…127) of a message that can be used.
#[cfg_attr(not(windows), allow(dead_code))]
fn read(message: &[u8]) -> Option<(Control, u8)> {
    match *message {
        [status, number, value] if matches!(status & 0xF0, NOTE_ON | CC) => {
            Some((Control { status, number }, value))
        }
        _ => None,
    }
}

/// Whether this message can teach a control to `target`: a fader needs a
/// controller change, a button also takes a note.
#[cfg_attr(not(windows), allow(dead_code))]
fn teaches(control: Control, value: u8, target: &Target) -> bool {
    if target.mute {
        value > 0
    } else {
        control.status & 0xF0 == CC
    }
}

/// Gives `control` to `target`, taking it from what had either before.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn assign(map: &mut Vec<Binding>, control: Control, target: Target) {
    map.retain(|b| b.control != control && b.target != target);
    map.push(Binding { control, target });
}

#[cfg(windows)]
pub use win::Midi;

#[cfg(windows)]
mod win {
    use std::sync::{Arc, Mutex};

    use faderust_core::audio::Command;
    use faderust_core::AppState;
    use midir::{MidiInput, MidiInputConnection};

    use super::{read, teaches, Binding, Control, Target};
    use crate::scale;

    #[derive(Default)]
    struct Shared {
        map: Vec<Binding>,
        learning: Option<Target>,
        learned: Option<(Control, Target)>,
    }

    fn on_message(state: &AppState, shared: &Mutex<Shared>, message: &[u8]) {
        let Some((control, value)) = read(message) else {
            return;
        };
        let target = {
            let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(t) = s.learning.clone() {
                if teaches(control, value, &t) {
                    s.learning = None;
                    s.learned = Some((control, t));
                }
                return;
            }
            let Some(b) = s.map.iter().find(|b| b.control == control) else {
                return;
            };
            b.target.clone()
        };
        // A button acts when pressed, not when let go.
        if target.mute && value == 0 {
            return;
        }
        let db = scale::clamp(scale::from_pos(f32::from(value) / 127.0));
        let config = state.config.lock().unwrap_or_else(|e| e.into_inner());
        let command = if target.output {
            let found = config.outputs.iter().position(|o| o.label == target.name);
            found.map(|o| match target.mute {
                true => Command::SetMasterMuted(o, !config.outputs[o].master.muted),
                false => Command::SetMasterGain(o, db),
            })
        } else {
            let found = config.inputs.iter().position(|i| i.device == target.name);
            found.map(|i| match target.mute {
                true => Command::SetInputMuted(i, !config.inputs[i].muted),
                false => Command::SetStripGain(i, db),
            })
        };
        drop(config);
        if let Some(command) = command {
            if let Err(e) = faderust_core::send(state, command) {
                faderust_core::log::write(&e);
            }
        }
    }

    pub struct Midi {
        state: Arc<AppState>,
        shared: Arc<Mutex<Shared>>,
        /// The open port and its name.
        open: Option<(String, MidiInputConnection<()>)>,
    }

    impl Midi {
        pub fn new(state: Arc<AppState>) -> Midi {
            Midi {
                state,
                shared: Arc::default(),
                open: None,
            }
        }

        /// The controllers Windows knows.
        pub fn ports() -> Vec<String> {
            let Ok(input) = MidiInput::new("Faderust") else {
                return Vec::new();
            };
            input
                .ports()
                .iter()
                .filter_map(|p| input.port_name(p).ok())
                .collect()
        }

        /// Keeps the chosen port open: opens it when it appears, lets go when
        /// it is unplugged. An empty name means none.
        pub fn follow(&mut self, name: &str, ports: &[String]) {
            let there = !name.is_empty() && ports.iter().any(|p| p == name);
            if self.open.as_ref().is_some_and(|(n, _)| n != name || !there) {
                self.open = None;
            }
            if self.open.is_some() || !there {
                return;
            }
            let Ok(input) = MidiInput::new("Faderust") else {
                return;
            };
            let Some(port) = input
                .ports()
                .into_iter()
                .find(|p| input.port_name(p).is_ok_and(|n| n == name))
            else {
                return;
            };
            let (state, shared) = (Arc::clone(&self.state), Arc::clone(&self.shared));
            match input.connect(
                &port,
                "faderust-in",
                move |_, message, _| on_message(&state, &shared, message),
                (),
            ) {
                Ok(c) => self.open = Some((name.to_string(), c)),
                Err(e) => faderust_core::log::write(&format!("MIDI {name}: {e}")),
            }
        }

        pub fn set_map(&self, map: &[Binding]) {
            self.lock().map = map.to_vec();
        }

        /// Waits for the next control to move; `None` stops waiting.
        pub fn learn(&self, target: Option<Target>) {
            self.lock().learning = target;
        }

        pub fn learning(&self) -> Option<Target> {
            self.lock().learning.clone()
        }

        /// What was learned since the last call.
        pub fn learned(&self) -> Option<(Control, Target)> {
            self.lock().learned.take()
        }

        fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
            self.shared.lock().unwrap_or_else(|e| e.into_inner())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(mute: bool, name: &str) -> Target {
        Target {
            output: false,
            name: name.into(),
            mute,
        }
    }

    #[test]
    fn faders_learn_controllers_and_buttons_also_notes() {
        let (cc, value) = read(&[0xB0, 7, 100]).unwrap();
        let (note, _) = read(&[0x91, 40, 127]).unwrap();
        assert_eq!(value, 100);
        assert!(read(&[0xE0, 0, 64]).is_none());
        assert!(read(&[0xF8]).is_none());
        assert!(teaches(cc, 0, &target(false, "a")));
        assert!(!teaches(note, 127, &target(false, "a")));
        assert!(teaches(note, 127, &target(true, "a")));
        assert!(!teaches(note, 0, &target(true, "a")));
        assert_eq!(cc.to_string(), "CC 7");
        assert_eq!(note.to_string(), "Note 40 (2)");
    }

    #[test]
    fn a_control_and_a_target_have_one_binding() {
        let a = Control {
            status: CC,
            number: 1,
        };
        let b = Control {
            status: CC,
            number: 2,
        };
        let mut map = Vec::new();
        assign(&mut map, a, target(false, "mic"));
        assign(&mut map, b, target(false, "mic"));
        assert_eq!(map.len(), 1);
        assign(&mut map, b, target(false, "game"));
        assert_eq!(map.len(), 1);
        assert_eq!(map[0].target.name, "game");
    }
}
