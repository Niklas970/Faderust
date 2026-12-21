//! Linux: per-program routing and the default devices through PulseAudio /
//! PipeWire (`pactl`). The counterpart of [`super::wasapi`].

use super::{
    group_sessions, AppAudio, AppRouter, Endpoint, Flow, RenderDevice, Role, RouterError, Session,
    SystemAudio,
};
use crate::backend::pulse::{self, SinkInput};

pub struct PulseRouter;

impl PulseRouter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PulseRouter {
    fn default() -> Self {
        Self::new()
    }
}

fn fail(what: &str) -> RouterError {
    RouterError(format!(
        "{what} ist fehlgeschlagen (läuft PulseAudio / PipeWire?)"
    ))
}

/// The id a stream is known by: its process, or its own number when the
/// program did not say which process it is.
fn id_of(i: &SinkInput) -> u32 {
    if i.pid != 0 {
        i.pid
    } else {
        i.index.saturating_add(1_000_000)
    }
}

impl AppRouter for PulseRouter {
    fn render_devices(&self) -> Result<Vec<RenderDevice>, RouterError> {
        Ok(pulse::sinks()
            .into_iter()
            .map(|n| RenderDevice {
                id: n.name,
                name: n.description,
            })
            .collect())
    }

    fn apps(&self) -> Result<Vec<AppAudio>, RouterError> {
        let sinks = pulse::sink_indices();
        let default = pulse::default_sink();
        let sessions = pulse::sink_inputs().into_iter().map(|i| {
            let sink = sinks.iter().find(|(n, _)| *n == i.sink).map(|(_, s)| s);
            // On the default sink, or on the sink Faderust records it from,
            // a program follows the system.
            let device = sink
                .filter(|s| Some(*s) != default.as_ref() && !s.starts_with(pulse::SINK_PREFIX))
                .cloned();
            Session {
                pid: id_of(&i),
                exe: i.exe,
                device,
                volume: i.volume,
                muted: i.muted,
            }
        });
        Ok(group_sessions(sessions))
    }

    fn set_output(&self, pids: &[u32], device: Option<&str>) -> Result<(), RouterError> {
        let target = device.unwrap_or("@DEFAULT_SINK@");
        let mut ok = true;
        for i in pulse::sink_inputs()
            .iter()
            .filter(|i| pids.contains(&id_of(i)))
        {
            ok &= pulse::pactl(&["move-sink-input", &i.index.to_string(), target]).is_some();
        }
        ok.then_some(()).ok_or_else(|| fail("Verschieben"))
    }

    fn set_app_volume(
        &self,
        pids: &[u32],
        volume: Option<f32>,
        muted: Option<bool>,
    ) -> Result<(), RouterError> {
        let mut ok = true;
        for i in pulse::sink_inputs()
            .iter()
            .filter(|i| pids.contains(&id_of(i)))
        {
            let n = i.index.to_string();
            if let Some(v) = volume {
                let percent = format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round());
                ok &= pulse::pactl(&["set-sink-input-volume", &n, &percent]).is_some();
            }
            if let Some(m) = muted {
                ok &=
                    pulse::pactl(&["set-sink-input-mute", &n, if m { "1" } else { "0" }]).is_some();
            }
        }
        ok.then_some(()).ok_or_else(|| fail("Lautstärke setzen"))
    }

    fn levels(&self) -> Result<Vec<(u32, f32)>, RouterError> {
        // Faderust meters the recording itself; the server has no meter to ask.
        Ok(Vec::new())
    }
}

impl SystemAudio for PulseRouter {
    fn endpoints(&self) -> Result<Vec<Endpoint>, RouterError> {
        let (sink, source) = (pulse::default_sink(), pulse::default_source());
        let make = |nodes: Vec<pulse::Node>, flow: Flow, default: &Option<String>| {
            nodes
                .into_iter()
                .filter(|n| !(flow == Flow::Recording && n.monitor))
                .map(|n| {
                    let is_default = default.as_deref() == Some(n.name.as_str());
                    Endpoint {
                        is_default,
                        // Linux has no separate default for calls.
                        is_default_communications: is_default,
                        id: n.name,
                        name: n.description,
                        flow,
                        volume: n.volume,
                        muted: n.muted,
                    }
                })
                .collect::<Vec<_>>()
        };
        let mut list = make(pulse::sinks(), Flow::Playback, &sink);
        list.extend(make(pulse::sources(), Flow::Recording, &source));
        Ok(list)
    }

    fn set_default(&self, id: &str, _role: Role) -> Result<(), RouterError> {
        let command = if pulse::sources().iter().any(|n| n.name == id) {
            "set-default-source"
        } else {
            "set-default-sink"
        };
        pulse::pactl(&[command, id])
            .map(|_| ())
            .ok_or_else(|| fail("Standardgerät setzen"))
    }

    fn set_endpoint_volume(
        &self,
        id: &str,
        volume: Option<f32>,
        muted: Option<bool>,
    ) -> Result<(), RouterError> {
        let source = pulse::sources().iter().any(|n| n.name == id);
        let (vol_cmd, mute_cmd) = if source {
            ("set-source-volume", "set-source-mute")
        } else {
            ("set-sink-volume", "set-sink-mute")
        };
        let mut ok = true;
        if let Some(v) = volume {
            let percent = format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round());
            ok &= pulse::pactl(&[vol_cmd, id, &percent]).is_some();
        }
        if let Some(m) = muted {
            ok &= pulse::pactl(&[mute_cmd, id, if m { "1" } else { "0" }]).is_some();
        }
        ok.then_some(()).ok_or_else(|| fail("Lautstärke setzen"))
    }
}
