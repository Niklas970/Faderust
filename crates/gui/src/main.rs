// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Faderust window built with iced: title bar, desk
//! (strips for inputs and output masters with A1-An), matrix and the
//! dialogs, driven by `faderust-core`.
//!
//! Everything runs against the engine: faders, mute, routing, effects,
//! presets, programs, Windows sound, devices, tray, autostart, updates.
//!
//! `FADERUST_SHOT=out.png` saves one screenshot after a moment and exits;
//! `FADERUST_VIEW=matrix` and `FADERUST_DIALOG=<name>` and `FADERUST_MINI=1` pick what it shows.

mod cpu;
mod dialogs;
mod fader;
mod files;
mod i18n;
mod icons;
mod logview;
mod media;
mod osd;
mod picker;
mod scale;
mod shell;
mod style;
mod widgets;
// The parts of `App`.
mod desk;
mod edit;
mod loading;
mod placement;
mod platform;
mod strips;
mod update;
mod view;

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use faderust_core::audio::{Command, Notice, UiState};
use faderust_core::config::{Config as CoreConfig, InputEntry};
use faderust_core::config::{Duck, Fx as CoreFx, Gain};
use faderust_core::record;
use faderust_core::selftest::Check;
use faderust_core::update::Update;
use faderust_core::{cable, AppState, Apps, Devices, Host, StreamDeckStatus, WindowsAudio};

use i18n::text;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{self, Canvas};
use iced::widget::{button, container, image, row, space, stack};
use iced::{
    window, Background, Border, Color, Element, Font, Length, Point, Shadow, Size, Subscription,
    Task, Theme,
};

use fader::{Fader, Kind};
use style::*;
use style::{key, Look};

use platform::*;

const LOGO: &[u8] = include_bytes!("../assets/logo.png");

pub const RELEASE: &[(u32, &str)] = &[
    (0, "Nie frei"),
    (5, "Frei nach 5 s"),
    (30, "Frei nach 30 s"),
    (120, "Frei nach 2 min"),
];
pub const HIDE_AFTER: &[&str] = &["Beendete", "Nie", "Nach 5 s", "Nach 2 min"];

/// Stored in `ui.json` for "Beendete": hide only programs that are closed.
const CLOSED_ONLY: u64 = u64::MAX;

/// Row before a strip move and the `(output, dB)` pairs the move applied.
type Anchor = (Vec<Gain>, Vec<(usize, f32)>);

/// Samples of the level history: two per second, thirty seconds.
const HIST_LEN: usize = 60;

/// A message in the corner of the window.
pub struct Toast {
    id: u64,
    at: Instant,
    text: String,
    level: &'static str,
}

/// Most messages shown at once.
const MAX_TOASTS: usize = 3;

impl Toast {
    /// How long it stays: errors longest, they are the ones to read.
    fn life(&self) -> Duration {
        Duration::from_secs(match self.level {
            "error" => 14,
            "warn" => 10,
            _ => 6,
        })
    }

    /// Share of its time left, 1 → 0.
    fn left(&self) -> f32 {
        (1.0 - self.at.elapsed().as_secs_f32() / self.life().as_secs_f32()).clamp(0.0, 1.0)
    }
}

pub struct Strip {
    pub cache: canvas::Cache,
    pub label: String,
    pub db: f32,
    pub muted: bool,
    /// Meter as drawn (eased towards `target`).
    pub shown: f32,
    /// Peak mark of the meter and how long it still holds (seconds).
    pub peak: f32,
    pub peak_hold: f32,
    /// Fader position as drawn (0..1, eased towards the real one).
    pub pos: f32,
    /// Speed of the fader glide (the spring's velocity).
    vel: f32,
    target: f32,
    pub connected: bool,
    /// Input device id (`app:name.exe` for programs).
    device: String,
    pub routes: Vec<bool>,
    /// Programs are recorded from one program, devices from a capture device.
    pub program: bool,
    /// A silent program the desk hides until it is shown.
    pub hidden: bool,
    /// Shown on request ("N still, zeigen") until the window closes.
    revealed: bool,
    /// Hidden by hand (the × button); comes back when sound starts again.
    dismissed: bool,
    /// Last time sound was heard from this program.
    heard: Instant,
    /// `gains` row as the engine reports it.
    row: Vec<Gain>,
    /// Level of the last seconds for the strip head, 0..1, oldest first.
    hist: Vec<f32>,
    /// Row before the strip fader started moving, see [`App::move_strip`].
    anchor: Option<Anchor>,
}

pub struct Out {
    pub cache: canvas::Cache,
    pub label: String,
    /// Device state under the name: where it plays, or "Freigegeben".
    pub note: String,
    pub note_on: bool,
    pub hidden: bool,
    pub db: f32,
    pub muted: bool,
    pub shown: f32,
    /// Peak mark of the meter and how long it still holds (seconds).
    pub peak: f32,
    pub peak_hold: f32,
    /// Fader position as drawn (0..1, eased towards the real one).
    pub pos: f32,
    /// Speed of the fader glide (the spring's velocity).
    vel: f32,
    target: f32,
    /// Was playing at the last snapshot (a hidden output returns with sound).
    playing: bool,
}

/// Index the design preview's sample strips carry: messages for it are
/// ignored, so a click in the preview changes nothing.
pub const SAMPLE: usize = usize::MAX;

/// The groups of the appearance page; a click on the preview opens one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignGroup {
    Colors,
    Strips,
    Fader,
    Meter,
    Buttons,
}

impl Strip {
    /// A strip for the design preview.
    fn sample(
        label: &str,
        device: &str,
        program: bool,
        routes: Vec<bool>,
        db: f32,
        shown: f32,
    ) -> Self {
        Self {
            cache: canvas::Cache::new(),
            label: label.into(),
            db,
            muted: false,
            shown,
            peak: shown + 8.0,
            peak_hold: 1.0,
            pos: scale::to_pos(db),
            vel: 0.0,
            target: shown,
            connected: true,
            device: device.into(),
            routes,
            program,
            hidden: false,
            revealed: false,
            dismissed: false,
            heard: Instant::now(),
            row: vec![],
            hist: (0..HIST_LEN)
                .map(|k| 0.45 + 0.35 * (k as f32 * 0.35).sin() * (k as f32 / HIST_LEN as f32))
                .collect(),
            anchor: None,
        }
    }
}

impl Out {
    /// An output for the design preview.
    fn sample(label: &str, note: &str, db: f32, shown: f32) -> Self {
        Self {
            cache: canvas::Cache::new(),
            label: label.into(),
            note: note.into(),
            note_on: true,
            hidden: false,
            db,
            muted: false,
            shown,
            peak: shown + 8.0,
            peak_hold: 1.0,
            pos: scale::to_pos(db),
            vel: 0.0,
            target: shown,
            playing: true,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Fx {
    pub denoise: bool,
    pub denoise_amount: f32,
    pub low_cut: u16,
    pub eq: [f32; 3],
    pub gate: bool,
    pub gate_db: f32,
    pub echo: bool,
    pub echo_ms: f32,
    pub echo_feedback: f32,
    pub echo_mix: f32,
}

impl From<CoreFx> for Fx {
    fn from(f: CoreFx) -> Self {
        Fx {
            denoise: f.denoise,
            denoise_amount: f.denoise_amount,
            low_cut: f.low_cut_hz.round() as u16,
            eq: [f.low_db, f.mid_db, f.high_db],
            gate: f.gate,
            gate_db: f.gate_db,
            echo: f.echo,
            echo_ms: f.echo_ms,
            echo_feedback: f.echo_feedback,
            echo_mix: f.echo_mix,
        }
    }
}

impl From<&Fx> for CoreFx {
    fn from(f: &Fx) -> Self {
        CoreFx {
            denoise: f.denoise,
            denoise_amount: f.denoise_amount,
            low_cut_hz: f.low_cut as f32,
            low_db: f.eq[0],
            mid_db: f.eq[1],
            high_db: f.eq[2],
            gate: f.gate,
            gate_db: f.gate_db,
            echo: f.echo,
            echo_ms: f.echo_ms,
            echo_feedback: f.echo_feedback,
            echo_mix: f.echo_mix,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Desk,
    Matrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Presets,
    Windows,
    Settings,
    Apps,
    Log,
    Selftest,
    Soundboard,
    Help,
    Fx(usize),
}

pub struct App {
    pub view: View,
    /// Compact mode: narrow strips, slim title bar, window sized to fit, on top.
    pub mini: bool,
    /// Window size and pin state to restore when leaving mini mode.
    mini_prev: Option<(Size, bool)>,
    /// The tray popup: a window of its own (compact mixer) that closes when
    /// it loses focus. The main window is not touched by it.
    popup_id: Option<window::Id>,
    /// The settings dialog in a window of its own.
    dialog_win: Option<window::Id>,
    /// Whether the main / dialog window is maximised (for the button's symbol).
    max_main: bool,
    max_dialog: bool,
    /// Its width, so the navigation can shrink to icons when it is narrow.
    dialog_w: f32,
    popup_at: Option<Instant>,
    /// The main window was hidden when the popup opened, and goes back to
    /// hidden when it closes (the engine only sends levels while shown).
    popup_hid_main: bool,
    /// Set while the popup's view is built: the strips use the narrow layout.
    popup_draw: Cell<bool>,
    /// Strips shown when the compact window was last sized.
    mini_count: usize,
    /// Logical window size the user chose, restored after a monitor with a
    /// different scaling changed it (Windows rounds a little on every move).
    /// Native handle of the main window (0 until known).
    hwnd: u64,
    /// When the level history of the strips was last extended.
    hist_at: Instant,
    /// While the saved window rect is put back: when it began, the rect, steps done.
    restore: Option<(Instant, [i32; 4], u8)>,
    /// Started into the tray although the window was maximised: maximise it
    /// when it is first shown.
    pending_max: bool,
    size_keep: Option<Size>,
    /// Last known position of the main window (for the next start).
    pos_keep: Option<Point>,
    /// The window moved or changed size at this time and is not saved yet.
    win_dirty: Option<Instant>,
    /// When the window last changed its scaling or size during a move across
    /// monitors; the size settles after that.
    rescaled_at: Option<Instant>,
    /// When that move across monitors began.
    burst_from: Option<Instant>,
    /// Recent window sizes, to find the one from before a monitor change.
    size_log: Vec<(Instant, Size)>,
    pub pinned: bool,
    pub hide_after: &'static str,
    pub dialog: Option<Dialog>,
    visible: shell::Visible,
    win_id: Option<window::Id>,
    dir: PathBuf,
    prefs: shell::Prefs,
    pub autostart: bool,
    /// Recording device that programs pick after "+ Programm-Mikro".
    pub mic_device: Option<String>,
    /// Last seen change count of the paired network senders.
    net_ver: u64,
    /// Why pairing could not start.
    pub net_error: String,
    pub mic_default: bool,
    /// What is typed in the colour fields of the design dialog.
    pub accent_input: Option<String>,
    pub picker: Option<(Target, (f32, f32, f32))>,
    pub signal_input: Option<String>,
    pub lcd_input: Option<String>,
    pub part_input: Option<(style::Part, String)>,
    /// Tab shown in the design dialog: 0 look, 1 colours, 2 general.
    /// The open group on the appearance page.
    pub design_group: Option<DesignGroup>,
    /// The single part colours are folded in until asked for.
    pub parts_open: bool,
    /// True while a name for an own look is typed.
    pub profile_naming: bool,
    /// "Reset the design" was pressed once and waits for the second press.
    pub reset_armed: bool,
    /// The appearance page lists every design, not only the three basic ones.
    pub all_designs: bool,
    /// Tab shown in the devices dialog: 0 devices, 1 connections, 2 advanced.
    pub devices_tab: u8,
    /// The output chosen for recording, and the running recording with the
    /// label its output had.
    record_output: usize,
    recording: Option<(record::Recorder, String)>,
    /// An entry asked for on the desk, added when the devices are listed.
    pending_add: Option<bool>,
    /// Name typed for a new design profile.
    pub profile_name: String,
    /// The programs window lists every playback device, not only the cables.
    /// Sample strips of the design preview: output, device, program.
    sample: (Out, Strip, Strip),
    logo: image::Handle,
    #[cfg(windows)]
    tray: Option<shell::tray::Tray>,
    update: Option<Update>,
    updating: bool,
    /// A test build is being downloaded ahead of time.
    prefetching: bool,
    /// The test build already downloaded ("<version>/<build>"), so it is not fetched twice.
    prefetched: String,
    checking: bool,
    /// Test builds the repository offers (loaded on demand).
    pub test_builds: Vec<faderust_core::update::TestBuild>,
    last_check: Option<Instant>,
    core: Arc<AppState>,
    notices: Arc<Mutex<Vec<Notice>>>,
    /// Messages for the user, newest last (at most [`MAX_TOASTS`]).
    pub notice: Vec<Toast>,
    next_toast: u64,
    pub strips: Vec<Strip>,
    pub outs: Vec<Out>,
    pub fx: Vec<Fx>,
    /// Ducking per input, like `fx`.
    pub duck: Vec<Duck>,
    pub presets: Vec<String>,
    /// What was there at the last look for presets that load by themselves;
    /// `None` before the first look.
    auto_seen: Option<std::collections::HashSet<String>>,
    /// Some preset waits for a program, and some for a device.
    auto_wants: (bool, bool),
    auto_polling: bool,
    /// Buttons of the soundboard and the sounds decoded so far.
    pub sounds: Vec<faderust_core::config::Sound>,
    sound_cache: std::collections::HashMap<String, Arc<faderust_core::soundboard::Sample>>,
    pub new_preset: String,
    /// Search text and "only switched on" of the programs window.
    pub apps_filter: String,
    /// The strip being dragged to another place.
    drag: Option<usize>,
    pub apps_only_on: bool,
    /// Windows sound dialog.
    pub win: Option<WindowsAudio>,
    /// Programs dialog.
    pub apps_data: Option<Apps>,
    polling_apps: bool,
    /// Devices dialog: devices on offer, the copy being edited, USB cable.
    pub devs: Devices,
    pub draft: Option<CoreConfig>,
    edit_at: Option<Instant>,
    reshaped: bool,
    pub usb: Option<cable::Status>,
    pub usb_busy: bool,
    last_usb: Instant,
    /// Inputs of the configuration, for "is this program an input".
    pub input_devices: Vec<String>,
    /// Error shown inside the open dialog.
    pub dialog_error: String,
    pub log_text: Option<String>,
    /// The log as a read-only editor, so parts of it can be selected and copied.
    pub log_view: iced::widget::text_editor::Content,
    /// What the log page is narrowed to.
    pub log_filter: logview::Filter,
    pub log_search: String,
    pub checks: Option<Vec<Check>>,
    pub deck: Option<StreamDeckStatus>,
    pub deck_error: String,
    /// Background jobs started by the current message.
    jobs: Vec<Task<Message>>,
    last: Instant,
    started: Instant,
    ready: bool,
    shot: Option<String>,
}

/// Applies the saved colours and language.
fn apply_look(p: &shell::Prefs) {
    osd::set_enabled(!p.osd_off);
    faderust_core::log::set_debug(p.debug);
    let accent = if p.accent.is_empty() {
        style::DEFAULT_ACCENT
    } else {
        &p.accent
    };
    let signal = if p.signal.is_empty() {
        style::DEFAULT_SIGNAL
    } else {
        &p.signal
    };
    style::set_theme(&p.mode, accent, signal);
    style::set_parts(&p.part_colors);
    style::set_button_look(&p.button_look);
    style::set_corners(p.corners);
    let lang = if p.lang.is_empty() {
        shell::system_lang()
    } else {
        &p.lang
    };
    faderust_core::lang::set(lang);
}

/// Which colour the picker edits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Accent,
    Signal,
    Lcd,
    Part(style::Part),
}

#[derive(Debug, Clone)]
pub enum Edit {
    /// Opens or closes the colour picker of a colour.
    Picker(Target),
    /// The picker moved: hue, saturation, brightness.
    Hsv(Target, f32, f32, f32),
    /// The picker was let go: save the colour.
    HsvDone,
    Denoise(usize, bool),
    DenoiseAmount(usize, f32),
    LowCut(usize, u16),
    Eq(usize, usize, f32),
    Gate(usize, bool),
    GateDb(usize, f32),
    Echo(usize, bool),
    EchoMs(usize, f32),
    /// Time, repeats and amount of the echo in one go.
    EchoStyle(usize, f32, f32, f32),
    /// Gains of the three EQ bands in one go.
    EqStyle(usize, [f32; 3]),
    EchoFeedback(usize, f32),
    EchoMix(usize, f32),
    ResetFx(usize),
    /// Record input `i` for a few seconds and play it back.
    MicTest(usize),
    /// Which input lowers this one (none = off).
    DuckTrigger(usize, Option<usize>),
    DuckThreshold(usize, f32),
    DuckAmount(usize, f32),
    DuckAttack(usize, f32),
    DuckRelease(usize, f32),
    Refresh,
    AppsFilter(String),
    AppsOnlyOn(bool),
    ProgramOn(String, String, Vec<u32>, Option<String>),
    ProgramOff(String, Vec<u32>),
    AppInput(String, String),
    /// Park the program on a quiet cable, then record it: (program, label, pids, cable id).
    AppInputParked(String, String, Vec<u32>, String),
    WinDefault(String, bool),
    WinVolume(String, f32),
    WinMute(String, bool),
    InLabel(usize, String),
    InDevice(usize, String),
    InAdd,
    InRemove(usize),
    InMove(usize, isize),
    OutLabel(usize, String),
    OutDevice(usize, String),
    OutBuffer(usize, String),
    OutRelease(usize, u32),
    OutAdd,
    MicAdd,
    /// Park the program on a quiet cable, then record it: (program, label, pids, cable id).
    MicDefault(bool),
    OutRemove(usize),
    OutMove(usize, isize),
    UsbSetup,
    UsbEnable(bool),
    UsbCount(u8),
    UsbRemove,
    UsbRepair,
    NetPair,
    NetPairStop,
    NetUnpair(String),
    /// Pause or resume what plays on the paired sender.
    NetMedia(String),
    Autostart(bool),
    OpenLogFolder,
    CopyLog,
    CopyLogAll,
    CopyChecks,
    RecordOutput(usize),
    RecordStart,
    RecordStop,
    RecordFolder,
    ReportProblem,
    InstallDeck,
    Mode(&'static str),
    MeterSegments(bool),
    PeakMark(bool),
    MatrixMeters(bool),
    CapShape(u8),
    Scale(bool),
    Glow(bool),
    OneColor(bool),
    CapValue(bool),
    ThinTrack(bool),
    MeterLine(bool),
    StripColors(bool),
    StripHead(bool),
    StripHistory(bool),
    Knobs(bool),
    EchoButton(bool),
    ButtonRow(bool),
    SlimStrips(bool),
    ButtonLook(&'static str),
    DesignGroup(Option<DesignGroup>),
    PartsOpen(bool),
    ProfileNaming(bool),
    DevicesTab(u8),
    /// The value under the fader: 0 none, 1 number, 2 display.
    Readout(u8),
    Edge(bool),
    Corners(u8),
    UiScale(u16),
    HideChips(bool),
    HideName(bool),
    HideMute(bool),
    HideFx(bool),
    /// Own colour ("" is automatic) of a strip.
    StripColor(String, String),
    /// Own symbol ("" is automatic) of a strip.
    StripSymbol(String, String),
    /// Shape of the meter: 0 bar, 1 segments, 2 dots, 3 blocks, 4 line.
    MeterForm(u8),
    Density(u8),
    ProfileName(String),
    ProfileSave,
    ResetAsk(bool),
    ResetDesign,
    Style(u8),
    AllDesigns(bool),
    ProfileLoad(String),
    ProfileDelete(String),
    /// Takes all looks of the design back to the defaults.
    Relief(bool),
    /// A colour for the LCD display, typed or chosen.
    LcdHex(String),
    /// Typed colour of an element; empty text takes it back to the default.
    PartHex(style::Part, String),
    Lcd(String),
    Osd(bool),
    Debug(bool),
    TestChannel(bool),
    /// The test build to follow, by tag.
    TrayPopup(bool),
    AccentHex(String),
    SignalHex(String),
    Accent(String),
    Signal(String),
    Lang(&'static str),
    HideAfter(&'static str),
    /// Fine adjustment of the input meters against the outputs, in ms.
    NewPreset(String),
    SavePreset,
    LoadPreset(String),
    ExportPreset(String),
    ImportPreset,
    DeletePreset(String),
    /// What loads a preset by itself; empty is nothing.
    PresetTrigger(String, String),
    Soundboard(bool),
    SoundPlay(usize),
    SoundStop,
    SoundAdd,
    SoundRemove(usize),
    HideOut(usize, bool),
    ShowSilent,
    /// Hide a program by hand.
    Dismiss(usize),
    /// Show one hidden program.
    ShowOne(usize),
}

#[derive(Debug, Clone)]
pub enum Message {
    SetView(View),
    WinId(Option<window::Id>),
    Hwnd(u64),
    /// Enter or leave compact mode.
    ToggleMini,
    /// The window size is known: enter mini mode.
    MiniEnter(Size),
    DismissNotice(u64),
    TogglePin,
    CloseRequested,
    /// A window asked to close (the popup closes, the main window hides).
    WindowClose(window::Id),
    ClosePopup,
    PopupOpened(window::Id),
    DialogHwnd(u64),
    /// Pause / play on the computer that sends the network sound.
    NetPlayPause,
    Minimize,
    ToggleMax,
    Drag,
    /// Selecting in the log.
    LogAction(iced::widget::text_editor::Action),
    LogFilter(logview::Filter),
    LogSearch(String),
    /// The window got another size (logical).
    Resized(window::Id, Size),
    Maxed(window::Id, bool),
    Moved(window::Id, Point),
    /// The window lost focus (closes the tray popup).
    Unfocused(window::Id),
    /// Tray popup: the screen size, to place the window at its corner.
    PopupAt(Option<Size>),
    /// The window moved to a monitor with another scaling.
    Rescaled(window::Id),
    /// Start resizing the window from an edge or corner.
    Resize(window::Direction),
    DialogDrag,
    DialogMin,
    DialogMax,
    DialogResize(window::Direction),
    Quit,
    /// Drag and drop of a strip: pressed on its head, moved over another, released.
    DragStart(usize),
    DragOver(usize),
    DragEnd,
    CheckUpdate,
    /// The button of the test builds: a release or a newer test build.
    CheckTest,
    UpdateChecked(Result<Option<Update>, String>, bool),
    TestBuildsLoaded(Result<Vec<faderust_core::update::TestBuild>, String>),
    /// A press on an output's device line: release it, or open it again.
    ToggleRelease(usize),
    InstallUpdate,
    UpdateInstalled(Result<(), String>),
    /// The test build was downloaded ahead of time (its key, the outcome).
    Prefetched(String, Result<(), String>),
    Open(Option<Dialog>),
    /// "+ Eingang" / "+ Ausgang" on the desk (`true` = output).
    AddEntry(bool),
    Edit(Edit),
    Route(usize, usize),
    Level(usize, f32),
    /// One input on one output: (input, output, slider position 0..1).
    Cell(usize, usize, f32),
    Master(usize, f32),
    Mute(usize),
    MasterMute(usize),
    Frame(Instant),
    /// Refreshes the list of open programs (only while "Beendete" is chosen).
    PollApps,
    /// Time to look for programs and devices that load a preset.
    PollAuto,
    AutoSeen(Option<std::collections::HashSet<String>>),
    Shot(window::Screenshot),
    Id(Option<window::Id>),
    Loaded(Loaded),
    Failed(String),
}

impl Message {
    /// A press or move on one of the design preview's sample strips.
    fn is_for_sample(&self) -> bool {
        matches!(
            self,
            Message::Route(SAMPLE, _)
                | Message::Level(SAMPLE, _)
                | Message::Mute(SAMPLE)
                | Message::Master(SAMPLE, _)
                | Message::MasterMute(SAMPLE)
                | Message::ToggleRelease(SAMPLE)
                | Message::Open(Some(Dialog::Fx(SAMPLE)))
                | Message::Edit(
                    Edit::Dismiss(SAMPLE) | Edit::Echo(SAMPLE, _) | Edit::HideOut(SAMPLE, _)
                )
        )
    }
}

/// What a background job brings back.
#[derive(Debug, Clone)]
pub enum Loaded {
    Windows(Result<WindowsAudio, String>),
    Apps(Result<Apps, String>),
    Devices(Result<Devices, String>),
    Usb(cable::Status),
    Log(String),
    /// The whole log file, on its way to the clipboard.
    LogAll(String),
    /// The problem report, on its way to the clipboard.
    Report(String),
    Selftest(Result<Vec<Check>, String>),
    Deck(StreamDeckStatus),
    /// A sound decoded for the soundboard: plays at once.
    Sound(
        String,
        Result<Arc<faderust_core::soundboard::Sample>, String>,
    ),
    Done(Then, Result<(), String>),
}

/// What to do after a command finished.
#[derive(Debug, Clone, Copy)]
pub enum Then {
    Nothing,
    Windows,
    Apps,
    Usb,
    Presets,
    Sounds,
}

/// The audio thread tells the window through the shared snapshot, so only
/// notices need a queue.
struct GuiHost {
    notices: Arc<Mutex<Vec<Notice>>>,
    visible: shell::Visible,
}

impl Host for GuiHost {
    fn state(&self, _: UiState) {}
    fn notice(&self, notice: Notice) {
        self.notices
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(notice);
    }
    fn visible(&self) -> bool {
        shell::is_visible(&self.visible)
    }
    fn osd(&self, label: &str, text: &str, level: Option<f32>) {
        osd::show(label, text, level);
    }
}

/// Name of Faderust's data folder (settings, log, remote token).
const DATA_DIR: &str = "Faderust";
/// The name before 0.8, after the app id; its files move to [`DATA_DIR`].
const OLD_DATA_DIR: &str = "io.github.niklas970.faderust";

fn config_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    data_dir_in(&base.unwrap_or_else(std::env::temp_dir))
}

/// The data folder below `base`. An existing folder under the old name moves
/// along, so nothing is lost; if it cannot be renamed (a file in use), its
/// files are copied.
fn data_dir_in(base: &Path) -> PathBuf {
    let new = base.join(DATA_DIR);
    let old = base.join(OLD_DATA_DIR);
    if new.exists() || !old.is_dir() || std::fs::rename(&old, &new).is_ok() {
        return new;
    }
    // Could not rename (a file in use): copy what is there.
    if std::fs::create_dir_all(&new).is_ok() {
        if let Ok(entries) = std::fs::read_dir(&old) {
            for e in entries.flatten().filter(|e| e.path().is_file()) {
                let _ = std::fs::copy(e.path(), new.join(e.file_name()));
            }
        }
    }
    new
}

/// A file shipped next to the program (`resources/`), when there is one.
fn resource(name: &str) -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [dir.join("resources").join(name), dir.join(name)]
        .into_iter()
        .find(|p| p.is_file())
}

fn bundled_plugin_version() -> Option<String> {
    resource(faderust_core::PLUGIN_VERSION_FILE)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Seconds of silence after which a program leaves the desk (0 = never).
fn hide_secs(label: &str) -> u64 {
    match label {
        "Nach 5 s" => 5,
        "Nach 2 min" => 120,
        _ => 0,
    }
}

/// "Beendete": silent programs stay as long as they are open, only closed ones leave.
fn hide_closed(label: &str) -> bool {
    label == "Beendete"
}

/// Meter smoothing: fast up, a little slower down. Strips and outputs use
/// this same curve, so their bars move in step.
fn ease(shown: f32, target: f32, dt: f32) -> f32 {
    if target > shown {
        shown + (target - shown) * (1.0 - (-dt / 0.025).exp())
    } else {
        target.max(shown - 20.0 * dt)
    }
}

/// Peak mark: jumps up with the level, holds for a second, then falls.
fn peak_step(peak: &mut f32, hold: &mut f32, shown: f32, dt: f32) {
    if shown >= *peak {
        *peak = shown;
        *hold = 1.0;
    } else if *hold > 0.0 {
        *hold -= dt;
    } else {
        *peak = (*peak - 14.0 * dt).max(shown);
    }
}

/// Glides the drawn fader position towards the real one with a critically
/// damped spring (soft start, soft stop); true while it moves.
/// Seconds a fader takes to glide to a new place.
const GLIDE_SMOOTH: f32 = 0.08;

fn glide(pos: &mut f32, vel: &mut f32, db: f32, dt: f32, smooth: f32) -> bool {
    let want = scale::to_pos(db);
    if *pos == want {
        return false;
    }
    if smooth <= 0.0 {
        *pos = want;
        *vel = 0.0;
        return true;
    }
    let change = *pos - want;
    if change.abs() < 0.0003 && vel.abs() < 0.01 {
        *pos = want;
        *vel = 0.0;
        return true;
    }
    // Smooth damping: reaches the target in about `SMOOTH` seconds.
    let omega = 2.0 / smooth;
    let x = omega * dt;
    let k = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
    let temp = (*vel + omega * change) * dt;
    *vel = (*vel - omega * temp) * k;
    *pos = want + (change + temp) * k;
    true
}

/// True while a fader is still gliding.
fn gliding(pos: f32, db: f32) -> bool {
    pos != scale::to_pos(db)
}

fn level_of(db: f32) -> f32 {
    if db.is_finite() {
        db
    } else {
        -120.0
    }
}

/// Runs `f` off the UI thread (the device calls can take a while and want
/// their own COM apartment) and turns its result into a message.
/// Case-insensitive "name contains pattern" for a configured device pattern.
pub fn contains(name: &str, pattern: &str) -> bool {
    !pattern.is_empty() && name.to_lowercase().contains(&pattern.to_lowercase())
}

fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
    then: impl Fn(T) -> Message + Send + 'static,
) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(f)
                .await
                .map_err(|e| e.to_string())
        },
        move |r| match r {
            Ok(v) => then(v),
            Err(e) => Message::Failed(e),
        },
    )
}

impl App {
    fn load_test_builds(&self) -> Task<Message> {
        blocking(faderust_core::update::list_tests, Message::TestBuildsLoaded)
    }

    /// `test`: also look for a test build (only the test builds' own button).
    fn check_update(&mut self, manual: bool, test: bool) -> Task<Message> {
        if self.checking || self.updating {
            return Task::none();
        }
        self.checking = true;
        self.last_check = Some(Instant::now());
        // Releases only, unless the test builds' own button asked.
        let test = (test && self.prefs.test_channel).then(|| "main".to_string());
        blocking(
            move || faderust_core::update::check(env!("CARGO_PKG_VERSION"), test.as_deref()),
            move |r| Message::UpdateChecked(r, manual),
        )
    }

    /// With test versions on, a test build that was found is downloaded in
    /// the background: installing it later needs no network.
    fn prefetch_update(&mut self) -> Option<Task<Message>> {
        let u = self.update.clone()?;
        let key = format!("{}/{}", u.version, u.build);
        if !self.prefs.test_channel
            || u.build.is_empty()
            || self.prefetching
            || self.updating
            || self.prefetched == key
        {
            return None;
        }
        self.prefetching = true;
        Some(blocking(
            move || faderust_core::update::prefetch(&u),
            move |r| Message::Prefetched(key.clone(), r),
        ))
    }

    /// A cable's playback end that is no output yet and whose recording end
    /// is no input (that would loop).
    pub fn mic_cable(&self) -> Option<String> {
        use faderust_core::names::{cable_counterpart, is_cable, own_cable};
        let draft = self.draft.as_ref()?;
        let matches = |name: &str, pattern: &str| {
            !pattern.is_empty() && name.to_lowercase().contains(&pattern.to_lowercase())
        };
        let recordings: Vec<String> = self.devs.inputs.iter().map(|d| d.name.clone()).collect();
        self.devs
            .outputs
            .iter()
            .find(|d| {
                is_cable(&d.name)
                    && (d.name.to_lowercase().contains("input") || own_cable(&d.name).is_some())
                    && !draft.outputs.iter().any(|o| matches(&d.name, &o.device))
                    && !draft
                        .inputs
                        .iter()
                        .any(|i| matches(&cable_counterpart(&d.name, &recordings), &i.device))
            })
            .map(|d| d.name.clone())
    }

    fn cable_inputs(&self) -> Vec<String> {
        self.devs
            .inputs
            .iter()
            .filter(|d| faderust_core::names::is_cable(&d.name))
            .map(|d| d.name.clone())
            .collect()
    }

    /// A cable nobody hears: Faderust neither records its other end nor
    /// plays on it. A program input parked there is heard only through its fader.
    pub fn quiet_cable(&self) -> Option<faderust_core::RenderDevice> {
        let data = self.apps_data.as_ref()?;
        let cfg = self.config();
        let cables = self.cable_inputs();
        data.devices
            .iter()
            .find(|d| self.is_quiet(d, &cfg, &cables))
            .cloned()
    }

    fn is_quiet(
        &self,
        d: &faderust_core::RenderDevice,
        cfg: &CoreConfig,
        cables: &[String],
    ) -> bool {
        let counterpart = faderust_core::names::cable_counterpart(&d.name, cables);
        d.cable
            && !cfg.inputs.iter().any(|i| contains(&counterpart, &i.device))
            && !cfg.outputs.iter().any(|o| contains(&d.name, &o.device))
    }

    /// Cable capture devices no input uses yet. Not offered when Faderust
    /// plays on the cable's other end (that would loop) or a program input
    /// is parked on it (heard twice otherwise).
    pub fn unused_cables(&self) -> Vec<String> {
        use faderust_core::names::own_cable;
        let Some(data) = &self.apps_data else {
            return vec![];
        };
        let cfg = self.config();
        let cables = self.cable_inputs();
        cables
            .iter()
            .filter(|c| {
                let playback = match own_cable(c) {
                    None => c.to_lowercase().replace("output", "input"),
                    Some(own) => data
                        .devices
                        .iter()
                        .find(|d| own_cable(&d.name).as_deref() == Some(own.as_str()))
                        .map(|d| d.name.to_lowercase())
                        .unwrap_or_default(),
                };
                !cfg.inputs.iter().any(|i| contains(c, &i.device))
                    && !cfg.outputs.iter().any(|o| contains(&playback, &o.device))
                    && !data.apps.iter().any(|a| {
                        let program = format!("app:{}", a.exe.to_lowercase());
                        cfg.inputs.iter().any(|i| i.device == program)
                            && a.device.as_ref().is_some_and(|id| {
                                data.devices.iter().find(|d| &d.id == id).is_some_and(|d| {
                                    &faderust_core::names::cable_counterpart(&d.name, &cables) == *c
                                })
                            })
                    })
            })
            .cloned()
            .collect()
    }

    pub fn has_cable(&self) -> bool {
        self.devs
            .outputs
            .iter()
            .any(|d| faderust_core::names::is_cable(&d.name))
    }

    pub fn accent(&self) -> String {
        if self.prefs.accent.is_empty() {
            style::DEFAULT_ACCENT.into()
        } else {
            self.prefs.accent.clone()
        }
    }

    pub fn signal(&self) -> String {
        if self.prefs.signal.is_empty() {
            style::DEFAULT_SIGNAL.into()
        } else {
            self.prefs.signal.clone()
        }
    }

    pub fn mode(&self) -> &str {
        match self.prefs.mode.as_str() {
            "light" => "light",
            "system" => "system",
            "carbon" => "carbon",
            "github" => "github",
            "midnight" => "midnight",
            "sunset" => "sunset",
            "terminal" => "terminal",
            "paper" => "paper",
            "neon" => "neon",
            _ => "dark",
        }
    }

    pub fn lang(&self) -> &str {
        match self.prefs.lang.as_str() {
            "en" => "en",
            "de" => "de",
            _ if faderust_core::lang::is_english() => "en",
            _ => "de",
        }
    }

    /// Changes colours or language: saves, applies and redraws everything.
    fn set_look(&mut self, change: impl FnOnce(&mut shell::Prefs)) {
        let mut p = self.prefs.clone();
        change(&mut p);
        apply_look(&p);
        shell::save_prefs(&self.dir, &p);
        self.prefs = p;
        self.clear_caches();
    }

    fn clear_caches(&self) {
        self.sample.0.cache.clear();
        self.sample.1.cache.clear();
        self.sample.2.cache.clear();
        for s in &self.strips {
            s.cache.clear();
        }
        for o in &self.outs {
            o.cache.clear();
        }
    }
}

fn main() -> iced::Result {
    cpu::name_this_thread("faderust-gui");
    // A second start only brings the running window to the front.
    match shell::single_instance() {
        Ok(rx) => *INSTANCE.lock().unwrap_or_else(|e| e.into_inner()) = Some(rx),
        Err(()) => return Ok(()),
    }
    faderust_core::priority::keep_full_speed();
    iced::daemon(App::new, App::update, App::view_of)
        .subscription(App::subscription)
        .theme(|app: &App, _| theme(app))
        .scale_factor(App::scale_of)
        .title(|app: &App, id| app.window_title(id))
        .run()
}

#[cfg(test)]
mod glide_tests {
    use super::*;

    #[test]
    fn fader_glides_without_overshoot_and_settles() {
        let (mut pos, mut vel) = (0.2_f32, 0.0_f32);
        let want = scale::to_pos(0.0);
        let mut last = pos;
        for _ in 0..300 {
            glide(&mut pos, &mut vel, 0.0, 1.0 / 90.0, 0.08);
            assert!(pos >= last - 1e-6 && pos <= want + 1e-4, "overshoot");
            last = pos;
        }
        assert_eq!(pos, want);
        assert!(!glide(&mut pos, &mut vel, 0.0, 1.0 / 90.0, 0.08));
    }
}

#[cfg(test)]
mod screen_tests {
    use super::*;

    #[test]
    fn the_window_is_put_on_the_screen_it_was_maximised_on() {
        let second = [1920, 0, 2560, 1400];
        // Already there: stays.
        assert_eq!(
            rect_on_screen(Some([2000, 100, 800, 600]), second),
            [2000, 100, 800, 600]
        );
        // On the other screen: same size, in the middle of this one.
        assert_eq!(
            rect_on_screen(Some([100, 100, 800, 600]), second),
            [2800, 400, 800, 600]
        );
        assert_eq!(rect_on_screen(None, second), [2240, 175, 1920, 1050]);
    }
}

#[cfg(test)]
mod data_dir_tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("faderust-dd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn old_folder_moves_to_the_new_name() {
        let base = temp("move");
        std::fs::create_dir_all(base.join(OLD_DATA_DIR)).unwrap();
        std::fs::write(base.join(OLD_DATA_DIR).join("config.toml"), "x").unwrap();
        let dir = data_dir_in(&base);
        assert_eq!(dir, base.join("Faderust"));
        assert_eq!(
            std::fs::read_to_string(dir.join("config.toml")).unwrap(),
            "x"
        );
        assert!(!base.join(OLD_DATA_DIR).exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_existing_new_folder_is_left_alone() {
        let base = temp("keep");
        std::fs::create_dir_all(base.join(OLD_DATA_DIR)).unwrap();
        std::fs::create_dir_all(base.join("Faderust")).unwrap();
        std::fs::write(base.join("Faderust").join("config.toml"), "new").unwrap();
        std::fs::write(base.join(OLD_DATA_DIR).join("config.toml"), "old").unwrap();
        let dir = data_dir_in(&base);
        assert_eq!(
            std::fs::read_to_string(dir.join("config.toml")).unwrap(),
            "new"
        );
        assert!(base.join(OLD_DATA_DIR).exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_fresh_start_just_names_the_folder() {
        let base = temp("fresh");
        assert_eq!(data_dir_in(&base), base.join("Faderust"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
