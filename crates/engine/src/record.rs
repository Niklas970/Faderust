//! Recording of one output's mix as a WAV file (24 bit stereo).
//!
//! The output callback copies its mix into a fixed ring of atomics; a writer
//! thread empties it into the file. Nothing in the callback allocates, locks
//! or waits. There is one recording at a time, and it follows the output's
//! slot, so it carries on when the device reconnects.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Samples the ring holds: about 2.7 s of stereo at 48 kHz.
const RING: usize = 1 << 18;
/// A WAV file cannot pass 4 GB; stop a little before that.
const MAX_SAMPLES: u64 = 1_150_000_000;
const NONE: usize = usize::MAX;
/// The largest 24 bit sample.
const FULL_SCALE: f32 = 8_388_607.0;

static SAMPLES: [AtomicU32; RING] = [const { AtomicU32::new(0) }; RING];
/// Samples written and read since the start of the program.
static HEAD: AtomicUsize = AtomicUsize::new(0);
static TAIL: AtomicUsize = AtomicUsize::new(0);
/// The output being recorded.
static OUTPUT: AtomicUsize = AtomicUsize::new(NONE);
/// Its sample rate, known from the first block.
static RATE: AtomicU32 = AtomicU32::new(0);

/// Called by every output callback with its interleaved stereo mix.
pub(crate) fn push(output: usize, rate: u32, mix: &[f32]) {
    if rate == 0 || OUTPUT.load(Ordering::Acquire) != output {
        return;
    }
    RATE.store(rate, Ordering::Relaxed);
    let head = HEAD.load(Ordering::Relaxed);
    let used = head.wrapping_sub(TAIL.load(Ordering::Acquire));
    if RING - used < mix.len() {
        return; // The disk stalls: a gap instead of blocking the audio.
    }
    for (n, v) in mix.iter().enumerate() {
        SAMPLES[head.wrapping_add(n) % RING].store(v.to_bits(), Ordering::Relaxed);
    }
    HEAD.store(head.wrapping_add(mix.len()), Ordering::Release);
}

/// Whether `output` is being recorded (it is then not released when silent).
pub fn records(output: usize) -> bool {
    OUTPUT.load(Ordering::Relaxed) == output
}

/// Whether any output is being recorded.
pub fn active() -> bool {
    OUTPUT.load(Ordering::Relaxed) != NONE
}

/// Set by the Stream Deck: start or stop the recording (the window does it).
static TOGGLE: AtomicBool = AtomicBool::new(false);

/// Asks the window to start or stop recording.
pub fn request_toggle() {
    TOGGLE.store(true, Ordering::Release);
}

/// Whether a start/stop was asked for since the last call.
pub fn take_toggle() -> bool {
    TOGGLE.swap(false, Ordering::AcqRel)
}

/// The local date and time as `2026-12-24 15-30-05`, for file names.
#[cfg(windows)]
pub fn now_for_file_name() -> String {
    // SAFETY: the call only returns a value.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}-{:02}-{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

/// Seconds since 1970 where there is no Windows.
#[cfg(not(windows))]
pub fn now_for_file_name() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        .to_string()
}

/// A running recording; dropping it finishes the file.
pub struct Recorder {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    path: PathBuf,
    started: Instant,
}

impl Recorder {
    /// Records the output in slot `output` into a new file at `path`.
    pub fn start(output: usize, path: &Path) -> Result<Recorder, String> {
        if OUTPUT.load(Ordering::Acquire) != NONE {
            return Err("already recording".into());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let file = File::create_new(path).map_err(|e| e.to_string())?;
        TAIL.store(HEAD.load(Ordering::Acquire), Ordering::Release);
        RATE.store(0, Ordering::Relaxed);
        OUTPUT.store(output, Ordering::Release);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("faderust-record".into())
            .spawn(move || {
                write(file, &flag);
                OUTPUT.store(NONE, Ordering::Release);
            })
            .map_err(|e| {
                OUTPUT.store(NONE, Ordering::Release);
                e.to_string()
            })?;
        Ok(Recorder {
            stop,
            thread: Some(thread),
            path: path.to_path_buf(),
            started: Instant::now(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// How long the recording has been running.
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// False once the writer gave up (disk full, file too big, other rate).
    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Empties the ring into the file until stopped.
fn write(file: File, stop: &AtomicBool) {
    let mut file = Some(file);
    let mut wav: Option<(u32, hound::WavWriter<BufWriter<File>>)> = None;
    let mut written = 0u64;
    let mut flushed = Instant::now();
    loop {
        let stopping = stop.load(Ordering::Acquire);
        let rate = RATE.load(Ordering::Relaxed);
        let head = HEAD.load(Ordering::Acquire);
        let mut tail = TAIL.load(Ordering::Relaxed);
        if wav.is_none() && (rate > 0 || stopping) {
            let spec = hound::WavSpec {
                channels: 2,
                // Stopped before any sound: still a valid, empty file.
                sample_rate: if rate > 0 { rate } else { 48_000 },
                bits_per_sample: 24,
                sample_format: hound::SampleFormat::Int,
            };
            let Some(f) = file.take() else { return };
            match hound::WavWriter::new(BufWriter::new(f), spec) {
                Ok(w) => wav = Some((spec.sample_rate, w)),
                Err(_) => return,
            }
        }
        if let Some((file_rate, w)) = &mut wav {
            if rate > 0 && rate != *file_rate {
                break; // The device came back with another rate.
            }
            while tail != head {
                let v = f32::from_bits(SAMPLES[tail % RING].load(Ordering::Relaxed));
                let v = (v.clamp(-1.0, 1.0) * FULL_SCALE).round() as i32;
                if w.write_sample(v).is_err() {
                    return;
                }
                tail = tail.wrapping_add(1);
                written += 1;
            }
            TAIL.store(tail, Ordering::Release);
            // The header is brought up to date, so a crash keeps the file.
            if flushed.elapsed() > Duration::from_secs(1) {
                flushed = Instant::now();
                if w.flush().is_err() {
                    return;
                }
            }
        }
        if stopping || written >= MAX_SAMPLES {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    if let Some((_, w)) = wav {
        let _ = w.finalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_output_plays_ends_up_in_the_file() {
        let path = std::env::temp_dir().join(format!("faderust-rec-{}.wav", std::process::id()));
        let _ = std::fs::remove_file(&path);
        // A slot no other test uses.
        let rec = Recorder::start(77, &path).unwrap();
        assert!(records(77));
        assert!(Recorder::start(78, &path).is_err());
        push(76, 48_000, &[1.0, 1.0]);
        push(77, 48_000, &[0.5, -0.5, 2.0, 0.0]);
        drop(rec);
        assert!(!records(77));
        let mut wav = hound::WavReader::open(&path).unwrap();
        assert_eq!(wav.spec().sample_rate, 48_000);
        assert_eq!(wav.spec().bits_per_sample, 24);
        let samples: Vec<i32> = wav.samples().map(Result::unwrap).collect();
        assert_eq!(samples, [4_194_304, -4_194_304, 8_388_607, 0]);
        std::fs::remove_file(&path).unwrap();
    }
}
