#![cfg_attr(not(windows), allow(dead_code))]
//! Pausing what is playing (video, music) while an update restarts Faderust,
//! and playing it again afterwards. Uses the Windows media session list, so
//! only sessions that are playing are touched, and only those get resumed.

use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::sync::Mutex;

use faderust_core::audio::UiState;
use faderust_core::net::media::Cmd;

/// The latest snapshot of the audio engine, as the core shares it.
pub type Engine = std::sync::Arc<std::sync::Mutex<Option<UiState>>>;

/// Pausing that long ago is too old to resume (the user moved on).
const RESUME_WITHIN_SECS: u64 = 15 * 60;
/// How long the resume waits for the players to show up again.
const RESUME_WAIT_SECS: u64 = 25;
/// How long the resume waits for the outputs to open; a device that is
/// switched off must not keep the music paused for ever.
const READY_WAIT: std::time::Duration = std::time::Duration::from_secs(15);
/// Lets the buffers fill after the outputs opened.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(1500);

/// Every output is open, or closed on purpose because nothing plays.
fn ready(state: &UiState) -> bool {
    state.outputs.iter().all(|o| o.connected || o.released)
}

/// Waits until the engine can carry sound again.
#[cfg(windows)]
fn wait_ready(engine: &Engine) {
    let start = std::time::Instant::now();
    while start.elapsed() < READY_WAIT {
        let snap = engine.lock().unwrap_or_else(|e| e.into_inner());
        if snap.as_ref().is_some_and(ready) {
            break;
        }
        drop(snap);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    std::thread::sleep(SETTLE);
}

fn file(dir: &Path) -> PathBuf {
    dir.join("media-resume.json")
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Pauses every playing media session and remembers them for [`resume`].
/// Returns how many were paused.
#[cfg(windows)]
pub fn pause_playing(dir: &Path) -> usize {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    init();
    let Ok(manager) = manager() else {
        return 0;
    };
    let Ok(sessions) = manager.GetSessions() else {
        return 0;
    };
    let mut ids = Vec::new();
    for session in sessions {
        let playing = session
            .GetPlaybackInfo()
            .and_then(|i| i.PlaybackStatus())
            .is_ok_and(|s| s == Status::Playing);
        if !playing {
            continue;
        }
        let id = session
            .SourceAppUserModelId()
            .map(|s| s.to_string())
            .unwrap_or_default();
        if session
            .TryPauseAsync()
            .and_then(|r| r.join())
            .unwrap_or(false)
            && !id.is_empty()
        {
            ids.push(id);
        }
    }
    // Written even with nothing paused: the next start logs how long the
    // update took.
    let _ = std::fs::write(
        file(dir),
        serde_json::json!({ "at": now(), "ids": ids }).to_string(),
    );
    ids.len()
}

/// Plays again what [`pause_playing`] paused before the last restart.
/// Waits a little for the players; does nothing without a fresh note.
#[cfg(windows)]
pub fn resume(dir: &Path, engine: &Engine) {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    let path = file(dir);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let _ = std::fs::remove_file(&path);
    let note: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    if now().saturating_sub(note["at"].as_u64().unwrap_or(0)) > RESUME_WITHIN_SECS {
        return;
    }
    let mut want: Vec<String> = note["ids"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    wait_ready(engine);
    faderust_core::log::write(&format!(
        "Update: Ton bereit {} s nach der Pause",
        now().saturating_sub(note["at"].as_u64().unwrap_or(0))
    ));
    init();
    for _ in 0..RESUME_WAIT_SECS {
        if want.is_empty() {
            return;
        }
        if let Ok(sessions) = manager().and_then(|m| m.GetSessions()) {
            for session in sessions {
                let Ok(id) = session.SourceAppUserModelId().map(|s| s.to_string()) else {
                    continue;
                };
                let Some(at) = want.iter().position(|w| *w == id) else {
                    continue;
                };
                let paused = session
                    .GetPlaybackInfo()
                    .and_then(|i| i.PlaybackStatus())
                    .is_ok_and(|s| s == Status::Paused);
                if paused
                    && session
                        .TryPlayAsync()
                        .and_then(|r| r.join())
                        .unwrap_or(false)
                {
                    want.remove(at);
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// What a command from the network sender paused (by app id), so the next
/// "play" resumes exactly that, and everything that played at that moment.
#[cfg(windows)]
static REMOTE_PAUSED: Mutex<(Vec<String>, Vec<String>)> = Mutex::new((Vec::new(), Vec::new()));

/// A pause / play / toggle request from a paired sender on another computer.
#[cfg(windows)]
pub fn command(cmd: Cmd) {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    init();
    let Ok(sessions) = manager().and_then(|m| m.GetSessions()) else {
        return;
    };
    let states: Vec<_> = sessions
        .into_iter()
        .map(|session| {
            let id = session
                .SourceAppUserModelId()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let status = session
                .GetPlaybackInfo()
                .and_then(|i| i.PlaybackStatus())
                .ok();
            (session, id, status)
        })
        .collect();
    let playing: Vec<String> = states
        .iter()
        .filter(|(_, _, s)| *s == Some(Status::Playing))
        .map(|(_, id, _)| id.clone())
        .collect();
    let mut memory = REMOTE_PAUSED.lock().unwrap_or_else(|e| e.into_inner());
    let (paused, before) = &mut *memory;
    // Some players say "stopped" after a pause.
    let waiting: Vec<_> = states
        .iter()
        .filter(|(_, id, s)| *s != Some(Status::Playing) && paused.contains(id))
        .collect();
    let pause = match cmd {
        Cmd::Pause => true,
        Cmd::Play => false,
        Cmd::Toggle => {
            faderust_core::net::media::toggle_pauses(&playing, before, !waiting.is_empty())
        }
    };
    if pause {
        let done: Vec<String> = states
            .iter()
            .filter(|(session, _, s)| {
                *s == Some(Status::Playing)
                    && session
                        .TryPauseAsync()
                        .and_then(|r| r.join())
                        .unwrap_or(false)
            })
            .map(|(_, id, _)| id.clone())
            .collect();
        if !done.is_empty() {
            *paused = done;
            *before = playing;
        }
    } else if !waiting.is_empty() {
        for (session, _, _) in waiting {
            let _ = session.TryPlayAsync().and_then(|r| r.join());
        }
        paused.clear();
    } else if playing.is_empty() {
        // Nothing remembered (Faderust was restarted, or the user paused by
        // hand): play one paused player.
        if let Some((session, _, _)) = states.iter().find(|(_, _, s)| *s == Some(Status::Paused)) {
            let _ = session.TryPlayAsync().and_then(|r| r.join());
        }
    }
}

#[cfg(not(windows))]
pub fn command(_cmd: Cmd) {}

/// The media session manager, waiting for the asynchronous request.
#[cfg(windows)]
fn manager(
) -> windows::core::Result<windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager>
{
    windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?
        .join()
}

/// The Windows Runtime wants COM on the calling thread; an error only means
/// it is there already.
#[cfg(windows)]
fn init() {
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
}

#[cfg(not(windows))]
pub fn pause_playing(_dir: &Path) -> usize {
    0
}

#[cfg(not(windows))]
pub fn resume(_dir: &Path, _engine: &Engine) {}
