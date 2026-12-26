//! Linux: two virtual outputs on this computer. Programs play into them
//! (chosen in the desktop's sound settings) and the sender records each one,
//! so they arrive in Faderust as two inputs.

use std::process::Command;

/// The names the outputs show in the sound settings.
pub(crate) const FIRST: &str = "Faderust-1";
pub(crate) const SECOND: &str = "Faderust-2";

/// Their internal names, by which they are found again.
const SINKS: [(&str, &str); 2] = [("faderust_send_1", FIRST), ("faderust_send_2", SECOND)];

fn pactl(args: &[&str]) -> Result<String, String> {
    let out = Command::new("pactl")
        .args(args)
        .output()
        .map_err(|e| format!("pactl (PulseAudio/PipeWire): {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        Err(format!(
            "pactl: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// The modules that made our outputs, from `pactl list short modules`:
/// (module number, sink name).
fn ours(modules: &str) -> Vec<(&str, &str)> {
    modules
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let (id, module, args) = (fields.next()?, fields.next()?, fields.next()?);
            if module != "module-null-sink" {
                return None;
            }
            let name = args
                .split_whitespace()
                .find_map(|a| a.strip_prefix("sink_name="))?;
            SINKS
                .iter()
                .any(|(sink, _)| *sink == name)
                .then_some((id, name))
        })
        .collect()
}

/// Creates the outputs that are not there yet.
pub(crate) fn create() -> Result<(), String> {
    let modules = pactl(&["list", "short", "modules"])?;
    let there = ours(&modules);
    for (sink, label) in SINKS {
        if there.iter().any(|(_, name)| *name == sink) {
            continue;
        }
        pactl(&[
            "load-module",
            "module-null-sink",
            &format!("sink_name={sink}"),
            &format!("sink_properties=device.description={label}"),
        ])?;
    }
    Ok(())
}

/// Removes our outputs; other programs' modules stay.
pub(crate) fn remove() -> Result<(), String> {
    if !cfg!(target_os = "linux") {
        return Ok(());
    }
    let modules = pactl(&["list", "short", "modules"])?;
    for (id, _) in ours(&modules) {
        pactl(&["unload-module", id])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_our_outputs_are_removed() {
        let modules = "1\tmodule-null-sink\tsink_name=faderust_send_1 sink_properties=x\t\n\
                       2\tmodule-null-sink\tsink_name=obs\t\n\
                       3\tmodule-loopback\tsink_name=faderust_send_2\t\n\
                       4\tmodule-always-sink\t\n";
        assert_eq!(super::ours(modules), [("1", "faderust_send_1")]);
    }
}
