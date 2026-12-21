//! Linux: devices and program recordings through PulseAudio / PipeWire.
//!
//! cpal's ALSA backend lists dozens of raw hardware names and none of the
//! monitors, so on Linux the sound server is asked directly: `pactl` lists
//! and routes, `parec` records and `pacat` plays raw `f32` frames. Nothing is
//! linked, so the licence stays MIT and PipeWire's Pulse layer and the
//! original PulseAudio both work.
//!
//! A program (`app:firefox`) is recorded by moving its playback streams to a
//! private null sink and recording that sink's monitor, the same idea as
//! pointing a Windows program at a virtual cable, only automatic. Closing the
//! recording moves the streams back.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::Value;

use super::{BackendError, DeviceInfo, ErrorCallback, InputCallback, OutputCallback, StreamFormat};

/// Everything runs at this format; the server converts from and to the
/// device's own.
pub const RATE: u32 = 48_000;
pub const CHANNELS: u16 = 2;
/// Frames per callback, 10 ms.
const CHUNK: usize = 480;
/// Prefix of the null sinks that carry a program.
pub const SINK_PREFIX: &str = "faderust_app_";
/// Name of Faderust's own playback streams, hidden from the program list.
const CLIENT: &str = "Faderust";

/// Runs `pactl` and returns its output; `None` if it is missing or fails.
pub fn pactl(args: &[&str]) -> Option<String> {
    let out = Command::new("pactl")
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Whether a PulseAudio or PipeWire server answers.
pub fn available() -> bool {
    pactl(&["info"]).is_some()
}

fn json(args: &[&str]) -> Option<Vec<Value>> {
    let mut all = vec!["-f", "json"];
    all.extend_from_slice(args);
    match serde_json::from_str(&pactl(&all)?).ok()? {
        Value::Array(a) => Some(a),
        _ => None,
    }
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn prop<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get("properties")
        .and_then(|p| p.get(key))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Volume 0…1 from the first channel of a `volume` object.
fn volume_of(v: &Value) -> f32 {
    v.get("volume")
        .and_then(Value::as_object)
        .and_then(|m| m.values().next())
        .and_then(|c| c.get("value"))
        .and_then(Value::as_f64)
        .map_or(1.0, |raw| (raw / 65_536.0) as f32)
}

fn muted_of(v: &Value) -> bool {
    v.get("mute").and_then(Value::as_bool).unwrap_or(false)
}

/// An output or input of the sound server.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: String,
    pub description: String,
    pub volume: f32,
    pub muted: bool,
    /// A source that records a sink.
    pub monitor: bool,
}

fn nodes(kind: &str) -> Vec<Node> {
    let Some(list) = json(&["list", kind]) else {
        return Vec::new();
    };
    parse_nodes(&list)
}

fn parse_nodes(list: &[Value]) -> Vec<Node> {
    list.iter()
        .filter_map(|n| {
            let name = text(n, "name");
            // Faderust's own program sinks are not devices.
            if name.starts_with(SINK_PREFIX) || name.is_empty() {
                return None;
            }
            let description = text(n, "description");
            Some(Node {
                name: name.to_string(),
                description: if description.is_empty() {
                    name
                } else {
                    description
                }
                .to_string(),
                volume: volume_of(n),
                muted: muted_of(n),
                // PipeWire names the sink, PulseAudio only marks the class.
                monitor: n.get("monitor_of_sink").is_some_and(|m| !m.is_null())
                    || prop(n, "device.class") == "monitor"
                    || name.ends_with(".monitor"),
            })
        })
        .collect()
}

/// Playback devices.
pub fn sinks() -> Vec<Node> {
    nodes("sinks")
}

/// Recording devices, monitors included. The monitor of a Faderust program
/// sink is left out.
pub fn sources() -> Vec<Node> {
    nodes("sources")
        .into_iter()
        .filter(|n| !n.name.contains(SINK_PREFIX))
        .collect()
}

pub fn default_sink() -> Option<String> {
    pactl(&["get-default-sink"]).filter(|s| !s.is_empty() && !s.starts_with('@'))
}

pub fn default_source() -> Option<String> {
    pactl(&["get-default-source"]).filter(|s| !s.is_empty() && !s.starts_with('@'))
}

pub fn infos(nodes: Vec<Node>, monitors_as_input: bool) -> Vec<DeviceInfo> {
    nodes
        .into_iter()
        .map(|n| DeviceInfo {
            name: if monitors_as_input && n.monitor {
                format!("Monitor: {}", n.description)
            } else {
                n.description
            },
            id: n.name,
        })
        .collect()
}

/// A playback stream of a program.
#[derive(Debug, Clone, PartialEq)]
pub struct SinkInput {
    pub index: u32,
    pub sink: u32,
    /// Lowercase executable name, the program's identity.
    pub exe: String,
    pub name: String,
    pub pid: u32,
    pub volume: f32,
    pub muted: bool,
}

pub fn sink_inputs() -> Vec<SinkInput> {
    json(&["list", "sink-inputs"])
        .map(|l| parse_sink_inputs(&l))
        .unwrap_or_default()
}

fn parse_sink_inputs(list: &[Value]) -> Vec<SinkInput> {
    list.iter()
        .filter(|i| prop(i, "application.name") != CLIENT)
        .filter_map(|i| {
            let name = prop(i, "application.name");
            let bin = prop(i, "application.process.binary");
            let exe = if bin.is_empty() { name } else { bin };
            if exe.is_empty() {
                return None;
            }
            Some(SinkInput {
                index: i.get("index")?.as_u64()? as u32,
                sink: i.get("sink").and_then(Value::as_u64).unwrap_or(0) as u32,
                exe: exe.to_lowercase(),
                name: if name.is_empty() { exe } else { name }.to_string(),
                pid: prop(i, "application.process.id").parse().unwrap_or(0),
                volume: volume_of(i),
                muted: muted_of(i),
            })
        })
        .collect()
}

/// Sink name → index, for translating a stream's `sink` field.
pub fn sink_indices() -> Vec<(u32, String)> {
    json(&["list", "sinks"])
        .unwrap_or_default()
        .iter()
        .filter_map(|s| {
            Some((
                s.get("index")?.as_u64()? as u32,
                text(s, "name").to_string(),
            ))
        })
        .collect()
}

/// Programs that play sound, one entry per executable.
pub fn program_inputs() -> Vec<DeviceInfo> {
    let mut seen = HashSet::new();
    let mut list: Vec<DeviceInfo> = sink_inputs()
        .into_iter()
        .filter(|i| seen.insert(i.exe.clone()))
        .map(|i| DeviceInfo {
            id: format!("{}{}", super::PROGRAM_PREFIX, i.exe),
            name: format!("Programm: {}", i.name),
        })
        .collect();
    list.sort_by_key(|d| d.name.to_lowercase());
    list
}

fn child_pipe_size(fd: i32) {
    // A small pipe keeps the queue between the mixer and the sound server at
    // one chunk instead of the default 64 KiB (170 ms).
    // SAFETY: plain fcntl on a descriptor we own.
    unsafe {
        libc::fcntl(fd, libc::F_SETPIPE_SZ, 4096);
    }
}

/// A recording or a playback running in a helper process.
pub struct PulseStream {
    child: Child,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Extra cleanup, e.g. giving a program its streams back.
    cleanup: Option<Box<dyn FnOnce() + Send>>,
}

impl Drop for PulseStream {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        if let Some(c) = self.cleanup.take() {
            c();
        }
    }
}

fn spawn_err(tool: &str, e: std::io::Error) -> BackendError {
    BackendError(format!("{tool} konnte nicht gestartet werden: {e}"))
}

/// Records `source` and calls `data` with each chunk.
pub fn open_input(
    source: &str,
    mut data: InputCallback,
    mut error: ErrorCallback,
) -> Result<PulseStream, BackendError> {
    let mut child = Command::new("parec")
        .args([
            "-d",
            source,
            "--raw",
            "--format=float32le",
            &format!("--rate={RATE}"),
            &format!("--channels={CHANNELS}"),
            "--latency-msec=20",
            &format!("--client-name={CLIENT}"),
            "--stream-name=Faderust-in",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| spawn_err("parec", e))?;
    let mut out = child.stdout.take().expect("piped");
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let thread = thread::Builder::new()
        .name("pulse-in".into())
        .spawn(move || {
            let mut bytes = vec![0u8; CHUNK * CHANNELS as usize * 4];
            let mut samples = vec![0f32; CHUNK * CHANNELS as usize];
            while out.read_exact(&mut bytes).is_ok() {
                for (s, b) in samples.iter_mut().zip(bytes.chunks_exact(4)) {
                    *s = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                }
                data(&mut samples);
            }
            if !flag.load(Relaxed) {
                error();
            }
        })
        .map_err(|e| BackendError(e.to_string()))?;
    Ok(PulseStream {
        child,
        stop,
        thread: Some(thread),
        cleanup: None,
    })
}

/// Plays what `data` produces on `sink`.
pub fn open_output(
    sink: &str,
    mut data: OutputCallback,
    mut error: ErrorCallback,
) -> Result<PulseStream, BackendError> {
    let mut child = Command::new("pacat")
        .args([
            "-d",
            sink,
            "--raw",
            "--format=float32le",
            &format!("--rate={RATE}"),
            &format!("--channels={CHANNELS}"),
            "--latency-msec=30",
            &format!("--client-name={CLIENT}"),
            "--stream-name=Faderust-out",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| spawn_err("pacat", e))?;
    let mut input: ChildStdin = child.stdin.take().expect("piped");
    child_pipe_size(input.as_raw_fd());
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let thread = thread::Builder::new()
        .name("pulse-out".into())
        .spawn(move || {
            let mut samples = vec![0f32; CHUNK * CHANNELS as usize];
            let mut bytes = vec![0u8; samples.len() * 4];
            loop {
                data(&mut samples);
                for (b, s) in bytes.chunks_exact_mut(4).zip(&samples) {
                    b.copy_from_slice(&s.to_le_bytes());
                }
                if input.write_all(&bytes).is_err() {
                    break;
                }
            }
            if !flag.load(Relaxed) {
                error();
            }
        })
        .map_err(|e| BackendError(e.to_string()))?;
    Ok(PulseStream {
        child,
        stop,
        thread: Some(thread),
        cleanup: None,
    })
}

fn module_id(sink: &str) -> Option<String> {
    let list = pactl(&["list", "short", "modules"])?;
    list.lines().find_map(|l| {
        let mut f = l.split('\t');
        let id = f.next()?;
        let module = f.next()?;
        let args = f.next().unwrap_or_default();
        (module == "module-null-sink" && args.contains(&format!("sink_name={sink}")))
            .then(|| id.to_string())
    })
}

/// Name of the sink that carries `exe`.
fn program_sink(exe: &str) -> String {
    let clean: String = exe
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("{SINK_PREFIX}{clean}")
}

/// Records one program: its streams go to a private sink, which is recorded.
pub fn open_program(
    exe: &str,
    data: InputCallback,
    error: ErrorCallback,
) -> Result<PulseStream, BackendError> {
    let sink = program_sink(exe);
    let module = match module_id(&sink) {
        Some(m) => m,
        None => pactl(&[
            "load-module",
            "module-null-sink",
            &format!("sink_name={sink}"),
            &format!("sink_properties=device.description=Faderust-{exe}"),
            &format!("rate={RATE}"),
            "channels=2",
        ])
        .ok_or_else(|| BackendError("Programm-Senke konnte nicht angelegt werden".into()))?,
    };
    let unload = {
        let module = module.clone();
        move || {
            let _ = pactl(&["unload-module", &module]);
        }
    };
    // Whatever the program has open moves now, new streams a moment later.
    let moved = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));
    let mover = {
        let (exe, sink, stop, moved) = (exe.to_string(), sink.clone(), stop.clone(), moved);
        thread::Builder::new()
            .name("pulse-move".into())
            .spawn(move || {
                while !stop.load(Relaxed) {
                    let target = sink_indices()
                        .into_iter()
                        .find(|(_, n)| *n == sink)
                        .map(|(i, _)| i);
                    if let Some(target) = target {
                        for i in sink_inputs() {
                            if i.exe == exe && i.sink != target {
                                let _ = pactl(&["move-sink-input", &i.index.to_string(), &sink]);
                                moved.store(true, Relaxed);
                            }
                        }
                    }
                    for _ in 0..5 {
                        if stop.load(Relaxed) {
                            return;
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                }
            })
            .map_err(|e| BackendError(e.to_string()))?
    };
    let monitor = format!("{sink}.monitor");
    let mut stream = match open_input(&monitor, data, error) {
        Ok(s) => s,
        Err(e) => {
            stop.store(true, Relaxed);
            let _ = mover.join();
            unload();
            return Err(e);
        }
    };
    let exe = exe.to_string();
    stream.cleanup = Some(Box::new(move || {
        stop.store(true, Relaxed);
        let _ = mover.join();
        // Give the program its streams back before the sink disappears.
        for i in sink_inputs() {
            if i.exe == exe {
                let _ = pactl(&["move-sink-input", &i.index.to_string(), "@DEFAULT_SINK@"]);
            }
        }
        unload();
    }));
    Ok(stream)
}

pub fn format() -> StreamFormat {
    StreamFormat {
        sample_rate: RATE,
        channels: CHANNELS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Vec<Value> {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn lists_sinks_and_hides_program_sinks() {
        let list = parse(
            r#"[
            {"index":1,"name":"alsa_output.pci","description":"Speakers","mute":false,
             "volume":{"front-left":{"value":32768,"value_percent":"50%"}}},
            {"index":2,"name":"faderust_app_firefox","description":"x","mute":false,"volume":{}}
        ]"#,
        );
        let n = parse_nodes(&list);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].name, "alsa_output.pci");
        assert_eq!(n[0].description, "Speakers");
        assert!((n[0].volume - 0.5).abs() < 1e-6);
        assert!(!n[0].monitor);
    }

    #[test]
    fn monitors_are_marked() {
        let list = parse(
            r#"[{"index":3,"name":"alsa_output.pci.monitor","description":"Monitor of Speakers",
                 "monitor_of_sink":1,"mute":true,"volume":{}},
                {"index":4,"name":"mic","description":"","monitor_of_sink":null,"mute":false},
                {"index":5,"name":"pa.monitor","description":"","properties":{"device.class":"monitor"}}]"#,
        );
        let n = parse_nodes(&list);
        assert!(n[0].monitor && n[0].muted);
        assert!(!n[1].monitor);
        assert!(n[2].monitor);
        assert_eq!(n[1].description, "mic");
        let d = infos(n, true);
        assert_eq!(d[0].name, "Monitor: Monitor of Speakers");
    }

    #[test]
    fn sink_inputs_use_the_binary_and_skip_faderust() {
        let list = parse(
            r#"[
            {"index":7,"sink":1,"mute":false,"volume":{"mono":{"value":65536}},
             "properties":{"application.name":"Firefox","application.process.binary":"Firefox","application.process.id":"4242"}},
            {"index":8,"sink":1,"properties":{"application.name":"Faderust"}},
            {"index":9,"sink":1,"properties":{"application.name":"mpv"}},
            {"index":10,"sink":1,"properties":{}}
        ]"#,
        );
        let i = parse_sink_inputs(&list);
        assert_eq!(i.len(), 2);
        assert_eq!(i[0].exe, "firefox");
        assert_eq!(i[0].pid, 4242);
        assert_eq!(i[0].volume, 1.0);
        assert_eq!(i[1].exe, "mpv");
    }

    #[test]
    fn program_sink_names_are_plain() {
        assert_eq!(program_sink("gnome-shell.x"), "faderust_app_gnome_shell_x");
    }
}

#[cfg(test)]
mod live {
    //! Needs a running PulseAudio / PipeWire: `cargo test -p faderust-engine
    //! -- --ignored --test-threads=1 live` (they share the default sink).
    use super::*;
    use std::sync::Mutex;

    #[test]
    #[ignore]
    fn records_a_program_from_its_private_sink() {
        assert!(available(), "no sound server");
        // A program: `pacat` playing a quiet noise-like ramp as "faderust-test".
        let mut player = Command::new("pacat")
            .args([
                "--raw",
                "--format=float32le",
                "--rate=48000",
                "--channels=2",
                "--client-name=livetest",
            ])
            .env("PULSE_PROP_application.process.binary", "livetest")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = player.stdin.take().unwrap();
        let feeder = thread::spawn(move || {
            let mut buf = Vec::new();
            for n in 0..48_000 * 2 {
                let v = ((n as f32 / 2.0) * 0.05).sin() * 0.5;
                buf.extend_from_slice(&v.to_le_bytes());
            }
            for _ in 0..6 {
                if pipe.write_all(&buf).is_err() {
                    break;
                }
            }
        });
        thread::sleep(Duration::from_millis(700));
        assert!(program_inputs().iter().any(|d| d.id == "app:livetest"));
        let peak = Arc::new(Mutex::new(0f32));
        let p = peak.clone();
        let stream = open_program(
            "livetest",
            Box::new(move |s| {
                let m = s.iter().fold(0f32, |a, v| a.max(v.abs()));
                let mut g = p.lock().unwrap();
                *g = g.max(m);
            }),
            Box::new(|| {}),
        )
        .unwrap();
        thread::sleep(Duration::from_millis(2500));
        let got = *peak.lock().unwrap();
        drop(stream);
        // The program is back on a normal sink and the private one is gone.
        thread::sleep(Duration::from_millis(300));
        let back = sink_inputs().iter().any(|i| i.exe == "livetest");
        let _ = player.kill();
        let _ = player.wait();
        drop(feeder);
        assert!(got > 0.2, "peak {got}");
        assert!(back, "program lost");
        assert!(sinks().iter().all(|s| !s.name.starts_with(SINK_PREFIX)));
        assert!(module_id(&program_sink("livetest")).is_none());
    }

    #[test]
    #[ignore]
    fn plays_on_a_sink_and_records_its_monitor() {
        assert!(available(), "no sound server");
        let sink = default_sink().expect("a default sink");
        let peak = Arc::new(Mutex::new(0f32));
        let p = peak.clone();
        let rec = open_input(
            &format!("{sink}.monitor"),
            Box::new(move |s| {
                let m = s.iter().fold(0f32, |a, v| a.max(v.abs()));
                let mut g = p.lock().unwrap();
                *g = g.max(m);
            }),
            Box::new(|| {}),
        )
        .unwrap();
        let mut phase = 0f32;
        let play = open_output(
            &sink,
            Box::new(move |out| {
                for f in out.chunks_exact_mut(2) {
                    phase += 0.05;
                    f[0] = phase.sin() * 0.4;
                    f[1] = f[0];
                }
            }),
            Box::new(|| {}),
        )
        .unwrap();
        thread::sleep(Duration::from_millis(1500));
        drop(play);
        let got = *peak.lock().unwrap();
        drop(rec);
        assert!((0.3..0.5).contains(&got), "peak {got}");
    }
}
