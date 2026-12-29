//! Hearing oneself: a few seconds of one input, with its effects, are kept
//! and then played on a playback device. The input callback only copies into
//! a fixed buffer of atomics; nothing there allocates, locks or waits.

use std::sync::atomic::{AtomicU32, AtomicU8, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use crate::backend::AudioBackend;
use crate::engine::find_device;

/// How long is recorded.
pub const SECONDS: u64 = 5;
/// Samples that fit: 5 s of stereo even at 96 kHz.
const CAP: usize = 1 << 20;
const NONE: usize = usize::MAX;

static SAMPLES: [AtomicU32; CAP] = [const { AtomicU32::new(0) }; CAP];
static LEN: AtomicUsize = AtomicUsize::new(0);
/// The input being recorded.
static INPUT: AtomicUsize = AtomicUsize::new(NONE);
static RATE: AtomicU32 = AtomicU32::new(0);
static PHASE: AtomicU8 = AtomicU8::new(0);

/// What the test is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Recording,
    Playing,
    /// The last test recorded nothing or could not play.
    Failed,
}

pub fn phase() -> Phase {
    match PHASE.load(Ordering::Relaxed) {
        1 => Phase::Recording,
        2 => Phase::Playing,
        3 => Phase::Failed,
        _ => Phase::Idle,
    }
}

fn set(phase: Phase) {
    PHASE.store(phase as u8, Ordering::Relaxed);
}

/// Called by every input callback with its stereo block after the effects.
pub(crate) fn push(input: usize, rate: u32, block: &[f32]) {
    if INPUT.load(Ordering::Acquire) != input {
        return;
    }
    RATE.store(rate, Ordering::Relaxed);
    let len = LEN.load(Ordering::Relaxed);
    let n = block.len().min(CAP - len);
    for (slot, v) in SAMPLES[len..len + n].iter().zip(block) {
        slot.store(v.to_bits(), Ordering::Relaxed);
    }
    LEN.store(len + n, Ordering::Release);
}

/// Records input slot `input` and plays it on `output` (a device id or part
/// of its name), or the default device. Does nothing while a test runs.
pub fn start<B: AudioBackend>(
    input: usize,
    output: String,
    backend: impl FnOnce() -> B + Send + 'static,
) {
    if matches!(phase(), Phase::Recording | Phase::Playing) {
        return;
    }
    set(Phase::Recording);
    LEN.store(0, Ordering::Relaxed);
    INPUT.store(input, Ordering::Release);
    let spawned = thread::Builder::new()
        .name("faderust-mictest".into())
        .spawn(move || {
            thread::sleep(Duration::from_secs(SECONDS));
            INPUT.store(NONE, Ordering::Release);
            let len = LEN.load(Ordering::Acquire);
            let sound: Vec<f32> = SAMPLES[..len]
                .iter()
                .map(|s| f32::from_bits(s.load(Ordering::Relaxed)))
                .collect();
            let rate = RATE.load(Ordering::Relaxed);
            if sound.is_empty() || rate == 0 {
                set(Phase::Failed);
                return;
            }
            set(Phase::Playing);
            match play(&backend(), &output, sound, rate) {
                Some(()) => set(Phase::Idle),
                None => set(Phase::Failed),
            }
        });
    if spawned.is_err() {
        INPUT.store(NONE, Ordering::Release);
        set(Phase::Failed);
    }
}

/// Plays stereo `sound` once and returns when it is over.
fn play<B: AudioBackend>(backend: &B, output: &str, sound: Vec<f32>, rate: u32) -> Option<()> {
    let devices = backend.output_devices().ok()?;
    let device = find_device(&devices, output).or_else(|| backend.default_output())?;
    let format = backend.output_format(&device.id).ok()?;
    let seconds = (sound.len() / 2) as f32 / rate as f32;
    let step = f64::from(rate) / f64::from(format.sample_rate.max(1));
    let channels = usize::from(format.channels.max(1));
    let mut at = 0.0f64;
    let stream = backend
        .open_output(
            &device.id,
            format,
            Box::new(move |out| render(&sound, &mut at, step, channels, out)),
            Box::new(|| {}),
        )
        .ok()?;
    thread::sleep(Duration::from_secs_f32(seconds + 0.3));
    drop(stream);
    Some(())
}

/// Fills `out` with the stereo `sound` from frame `at`, moving `step` frames
/// per output frame (linear in between); silence past the end.
fn render(sound: &[f32], at: &mut f64, step: f64, channels: usize, out: &mut [f32]) {
    let frames = sound.len() / 2;
    for frame in out.chunks_exact_mut(channels) {
        frame.fill(0.0);
        let i = *at as usize;
        if i >= frames {
            continue;
        }
        let next = (i + 1).min(frames - 1);
        let t = (*at - i as f64) as f32;
        let side = |c: usize| sound[i * 2 + c] * (1.0 - t) + sound[next * 2 + c] * t;
        match frame {
            [mono] => *mono = (side(0) + side(1)) / 2.0,
            [l, r, ..] => (*l, *r) = (side(0), side(1)),
            [] => {}
        }
        *at += step;
    }
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn playback_converts_rate_and_channels() {
        let sound = [0.0, 1.0, 1.0, 0.0];
        let mut out = [9.0; 6];
        let mut at = 0.0;
        render(&sound, &mut at, 0.5, 2, &mut out);
        assert_eq!(out, [0.0, 1.0, 0.5, 0.5, 1.0, 0.0]);
        let mut mono = [9.0; 3];
        render(&sound, &mut 0.0, 1.0, 1, &mut mono);
        assert_eq!(mono, [0.5, 0.5, 0.0]);
    }
}
