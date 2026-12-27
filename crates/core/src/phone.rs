//! What the phone's mixer can do. A command is `GET`, `OUT <n> <dB>`,
//! `OUTMUTE <n> <0|1>`, `IN <n> <dB>` or `INMUTE <n> <0|1>`; the answer is a
//! line per strip: `O` or `I`, number, dB, muted and name, tab separated.

use crate::audio::Command;
use crate::config::{Config, Gain};
use crate::AppState;

/// The phone's faders end here; below is silence.
const FLOOR: f32 = -60.0;

/// The level of an input's strip: the loudest route it plays on.
fn strip_db(row: &[Gain]) -> f32 {
    let on = row.iter().any(|g| !g.muted);
    row.iter()
        .filter(|g| !on || !g.muted)
        .map(|g| g.db)
        .fold(FLOOR, f32::max)
}

/// The command to carry out, if `request` asks for a change.
fn change(config: &Config, request: &str) -> Option<Command> {
    let mut words = request.split(' ');
    let (what, n, value) = (words.next()?, words.next()?, words.next()?);
    let n: usize = n.parse().ok()?;
    let value: f32 = value.parse().ok().filter(|v: &f32| v.is_finite())?;
    let db = value.clamp(FLOOR, 12.0);
    Some(match what {
        "OUT" if n < config.outputs.len() => Command::SetMasterGain(n, db),
        "OUTMUTE" if n < config.outputs.len() => Command::SetMasterMuted(n, value != 0.0),
        "INMUTE" if n < config.inputs.len() => Command::SetInputMuted(n, value != 0.0),
        "IN" if n < config.inputs.len() => {
            Command::AddStripGain(n, db - strip_db(config.gains.get(n)?))
        }
        _ => return None,
    })
}

/// The strips as the phone reads them, with `request`'s change already in.
fn listing(config: &Config, request: &str) -> String {
    let mut words = request.split(' ');
    let what = words.next().unwrap_or_default();
    let changed: Option<usize> = words.next().and_then(|n| n.parse().ok());
    let value: Option<f32> = words.next().and_then(|v| v.parse().ok());
    // The audio thread carries the change out a moment later.
    let now = |kind: &str, n: usize, db: f32, muted: bool| {
        let value = value.filter(|_| changed == Some(n));
        let db = value.filter(|_| what == kind).unwrap_or(db);
        let muted = value
            .filter(|_| what.strip_suffix("MUTE") == Some(kind))
            .map_or(muted, |v| v != 0.0);
        format!("{db}\t{}", u8::from(muted))
    };
    let name = |label: &str| label.replace(['\t', '\n'], " ");
    let outputs = config.outputs.iter().enumerate().map(|(n, o)| {
        let level = now("OUT", n, o.master.db, o.master.muted);
        format!("O\t{n}\t{level}\t{}\n", name(&o.label))
    });
    let inputs = config.inputs.iter().enumerate().map(|(n, i)| {
        let db = config.gains.get(n).map_or(FLOOR, |row| strip_db(row));
        let level = now("IN", n, db, i.muted);
        format!("I\t{n}\t{level}\t{}\n", name(&i.label))
    });
    outputs.chain(inputs).collect()
}

/// Carries out `request` and answers with the strips.
pub fn handle(state: &AppState, request: &str) -> String {
    let config = state
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if let Some(command) = change(&config, request) {
        let _ = crate::state::send(state, command);
    }
    listing(&config, request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{InputEntry, OutputEntry};

    fn config() -> Config {
        let input: InputEntry = toml::from_str("label = \"Mikro\"\ndevice = \"a\"").unwrap();
        let output: OutputEntry = toml::from_str("label = \"Boxen\"\ndevice = \"b\"").unwrap();
        Config {
            inputs: vec![input],
            outputs: vec![output],
            gains: vec![vec![Gain {
                db: -6.0,
                muted: false,
            }]],
            ..Config::default()
        }
    }

    #[test]
    fn strips_are_listed_with_the_change_already_in() {
        let c = config();
        assert_eq!(
            listing(&c, "GET"),
            "O\t0\t0\t0\tBoxen\nI\t0\t-6\t0\tMikro\n"
        );
        assert!(listing(&c, "OUT 0 -3").starts_with("O\t0\t-3\t0\t"));
        assert!(listing(&c, "INMUTE 0 1").contains("I\t0\t-6\t1\t"));
    }

    #[test]
    fn only_known_strips_are_changed() {
        let c = config();
        assert!(matches!(
            change(&c, "IN 0 -10"),
            Some(Command::AddStripGain(0, d)) if d == -4.0
        ));
        assert!(matches!(
            change(&c, "OUT 0 99"),
            Some(Command::SetMasterGain(0, d)) if d == 12.0
        ));
        for bad in ["GET", "OUT 1 0", "IN 0 NaN", "DELETE 0 1", "OUT 0"] {
            assert!(change(&c, bad).is_none(), "{bad}");
        }
    }
}
