//! Presets that load by themselves: when a program starts playing or a
//! playback device shows up. What is there is named by keys such as
//! `app:game.exe` or `device:Headset`.

use std::collections::HashSet;

use crate::config::Preset;

pub fn app_key(exe: &str) -> String {
    format!("app:{}", exe.to_lowercase())
}

pub fn device_key(name: &str) -> String {
    format!("device:{name}")
}

/// The preset to load now: its trigger is there and was not before. If
/// several came at once, the last one in the list wins.
pub fn fired<'a>(
    presets: &'a [Preset],
    before: &HashSet<String>,
    now: &HashSet<String>,
) -> Option<&'a str> {
    presets
        .iter()
        .rev()
        .find(|p| {
            p.when
                .as_ref()
                .is_some_and(|w| now.contains(w) && !before.contains(w))
        })
        .map(|p| p.name.as_str())
}

/// The keys of everything there right now, asking only for what is needed.
/// `None` if Windows could not be asked, so a failed look is not taken for
/// everything having gone.
pub fn present(apps: bool, devices: bool) -> Option<HashSet<String>> {
    let mut keys = HashSet::new();
    if apps {
        let found = crate::state::get_apps().ok()?;
        keys.extend(found.apps.iter().map(|a| app_key(&a.exe)));
    }
    if devices {
        let found = crate::state::get_devices().ok()?;
        keys.extend(found.outputs.iter().map(|d| device_key(&d.name)));
    }
    Some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(name: &str, when: Option<String>) -> Preset {
        Preset {
            name: name.into(),
            gains: vec![],
            when,
        }
    }

    #[test]
    fn a_preset_fires_once_when_its_trigger_appears() {
        let presets = [
            preset("Still", None),
            preset("Spiel", Some(app_key("Game.EXE"))),
            preset("Kopfhörer", Some(device_key("Headset"))),
        ];
        let empty = HashSet::new();
        let game = HashSet::from([app_key("game.exe")]);
        assert_eq!(fired(&presets, &empty, &game), Some("Spiel"));
        assert_eq!(fired(&presets, &game, &game), None);
        assert_eq!(fired(&presets, &game, &empty), None);
        let both = HashSet::from([app_key("game.exe"), device_key("Headset")]);
        assert_eq!(fired(&presets, &empty, &both), Some("Kopfhörer"));
    }
}
