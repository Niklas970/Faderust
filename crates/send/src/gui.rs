//! The window of `faderust-send`: pick the sound, pick the computer, pair once
//! with its code, press start.

use std::time::Duration;

use iced::widget::{
    button, column, container, image, mouse_area, progress_bar, row, space, stack, text,
};
use iced::{window, Background, Element, Length, Subscription, Task, Theme};

use crate::link::{self, Found};
use crate::media;
use crate::source::{open, pick, sources, Running};
use crate::style::{
    self, accent, border, card_bg, danger, muted_color, signal, text_color, Look, BOLD,
};
use crate::update;
use crate::virt;

/// The same logo the mixer shows.
const LOGO: &[u8] = include_bytes!("../../gui/assets/logo.png");

/// The entry of the second list that sends nothing.
const OFF: &str = "— aus —";

/// One line of a list: the whole name, and what fits into the box.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice {
    full: String,
    shown: String,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.shown)
    }
}

/// `name` for a box that holds `max` characters. The middle is left out, as
/// devices mostly differ at the end ("… HDMI", "… Analog Stereo").
fn choice(name: &str, max: usize) -> Choice {
    // Every sound is computer sound: the prefix only takes room.
    let text = name.strip_prefix("Computer-Audio: ").unwrap_or(name);
    let chars: Vec<char> = text.chars().collect();
    let shown = if chars.len() <= max {
        text.to_string()
    } else {
        let tail = max.saturating_sub(1) / 2;
        let head = max.saturating_sub(1 + tail);
        let start: String = chars[..head].iter().collect();
        let end: String = chars[chars.len() - tail..].iter().collect();
        format!("{}…{}", start.trim_end(), end.trim_start())
    };
    Choice {
        full: name.to_string(),
        shown,
    }
}

/// How many characters fit into a list that is `room` pixels narrower than
/// the window. A cautious width per character: lists do not clip their text.
fn fitting(window: f32, room: f32) -> usize {
    ((window - room) / 10.0).max(12.0) as usize
}

/// What the window remembers between runs: sounds, computer, typed address.
#[derive(Default)]
struct Remembered {
    device: Option<String>,
    second: Option<String>,
    computer: Option<String>,
    address: String,
    virtual_devices: bool,
}

fn settings_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    Some(base.join("faderust-send").join("window.txt"))
}

fn load_remembered() -> Remembered {
    let text = settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let mut r = Remembered::default();
    for line in text.lines() {
        match line.split_once('=') {
            Some(("device", v)) if !v.is_empty() => r.device = Some(v.to_string()),
            Some(("second", v)) if !v.is_empty() => r.second = Some(v.to_string()),
            Some(("virtual", v)) => r.virtual_devices = v == "1",
            Some(("computer", v)) if !v.is_empty() => r.computer = Some(v.to_string()),
            Some(("address", v)) => r.address = v.to_string(),
            _ => {}
        }
    }
    r
}

fn save_remembered(s: &Sender) {
    let Some(path) = settings_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text = format!(
        "device={}\nsecond={}\nvirtual={}\ncomputer={}\naddress={}\n",
        s.device.clone().unwrap_or_default(),
        s.second.clone().unwrap_or_default(),
        u8::from(s.virtual_devices),
        s.computer.clone().unwrap_or_default(),
        s.address.trim()
    );
    let _ = std::fs::write(path, text);
}

/// How the status line is coloured.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tone {
    #[default]
    Info,
    Good,
    Bad,
}

/// What the window shows and does.
#[derive(Default)]
pub struct Sender {
    devices: Vec<String>,
    device: Option<String>,
    /// A second sound, sent to Faderust's second network input.
    second: Option<String>,
    /// Linux: create the two virtual outputs "Faderust-1" and "Faderust-2".
    virtual_devices: bool,
    found: Vec<Found>,
    saved: Vec<(String, String, String)>,
    computer: Option<String>,
    code: String,
    /// An address typed by hand (optional), searched in addition.
    address: String,
    searching: bool,
    stream: Option<Running>,
    second_stream: Option<Running>,
    /// Listens for pause / play from Faderust while sending.
    listener: Option<media::Listener>,
    /// Where to send pause / play to: Faderust's address, the pairing token and key.
    peer: Option<(std::net::IpAddr, String, [u8; 32])>,
    /// What the sound was like a moment ago, 0.0..=1.0 (for the level bar).
    level: f32,
    second_level: f32,
    /// Counts the streams started, so the end of an old one is ignored.
    generation: u32,
    status: String,
    tone: Tone,
    /// A newer sender on offer, and whether a manual check is running.
    update: Option<update::Update>,
    checking: bool,
    test_channel: bool,
    /// The logo in the title bar, decoded once.
    logo: Option<image::Handle>,
    /// The window's width, which decides how long a name in a list may be.
    width: f32,
}

impl Sender {
    /// Stops the sound and everything that belongs to it.
    fn halt(&mut self) {
        self.stream = None;
        self.second_stream = None;
        // The other stream reports its end too; that is old news then.
        self.generation += 1;
        self.listener = None;
        self.peer = None;
        self.level = 0.0;
        self.second_level = 0.0;
    }

    fn say(&mut self, tone: Tone, text: impl Into<String>) {
        self.tone = tone;
        self.status = text.into();
    }

    /// Reads the list of sounds again and keeps the choice if it is still there.
    fn refresh_devices(&mut self) {
        let host = cpal::default_host();
        self.devices = sources(&host).into_iter().map(|s| s.label).collect();
        let keep = self
            .device
            .as_ref()
            .filter(|d| self.devices.contains(d))
            .cloned();
        self.device = keep.or_else(|| self.devices.first().cloned());
        // A second sound that is gone is off, not replaced by another one.
        self.second = self.second.take().filter(|d| self.devices.contains(d));
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Search,
    Searched(Result<Vec<Found>, String>),
    Device(String),
    Second(String),
    VirtualDevices(bool),
    Computer(String),
    Code(String),
    Address(String),
    Start,
    Paired(Result<(String, String, String), String>),
    Stop,
    /// Pause / play on the Faderust computer.
    RemoteMedia,
    Ended(u32, String),
    Tick,
    /// The window has its own title bar: move, minimize, close, resize.
    Drag,
    Minimize,
    Close,
    Resize,
    Width(f32),
    Check,
    Checked(Result<Option<update::Update>, String>),
    TestChannel(bool),
    Install,
    Installed(Result<std::path::PathBuf, String>),
}

/// Under Wayland the taskbar takes the icon from a desktop entry with the
/// window's name, not from the window. This program is a single file without
/// an installer, so it writes that entry itself.
#[cfg(target_os = "linux")]
fn install_launcher() {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
        });
    let (Some(data), Ok(exe)) = (data, std::env::current_exe()) else {
        return;
    };
    let icon = data.join("faderust-send/logo.png");
    let entry = data.join("applications/faderust-send.desktop");
    let text = launcher(&exe.to_string_lossy(), &icon.to_string_lossy());
    for (path, content) in [(icon, LOGO), (entry, text.as_bytes())] {
        if std::fs::read(&path).is_ok_and(|old| old == content) {
            continue;
        }
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, content);
    }
}

/// The desktop entry for the program at `exe`.
#[cfg(target_os = "linux")]
fn launcher(exe: &str, icon: &str) -> String {
    // Inside quotes these need a backslash, and a percent sign is doubled.
    let mut quoted = String::new();
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' | '\\' => quoted.extend(['\\', c]),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Faderust Sender\nExec=\"{quoted}\"\n\
         Icon={icon}\nTerminal=false\nCategories=AudioVideo;Audio;\n\
         StartupWMClass=faderust-send\n"
    )
}

/// The width the window opens with.
const WIDTH: f32 = 460.0;

pub fn run() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    install_launcher();
    #[allow(unused_mut)]
    let mut settings = window::Settings {
        size: iced::Size::new(WIDTH, 720.0),
        min_size: Some(iced::Size::new(380.0, 480.0)),
        icon: window::icon::from_file_data(LOGO, None).ok(),
        decorations: false,
        ..window::Settings::default()
    };
    #[cfg(target_os = "linux")]
    {
        settings.platform_specific.application_id = "faderust-send".to_string();
    }
    iced::application(boot, update, view)
        .title("Faderust Sender")
        .theme(theme)
        .subscription(subscription)
        .window(settings)
        .run()
        .map_err(|e| e.to_string())?;
    // Without the sender nobody hears the virtual outputs.
    let _ = virt::remove();
    Ok(())
}

/// The Faderust look: the same palette functions the mixer uses.
fn theme(_: &Sender) -> Theme {
    Theme::custom(
        "Faderust".to_string(),
        iced::theme::Palette {
            background: style::bg(),
            text: text_color(),
            primary: accent(),
            success: signal(),
            warning: style::amber(),
            danger: danger(),
        },
    )
}

/// The level bar is read a few times a second while sending.
fn subscription(s: &Sender) -> Subscription<Message> {
    let width = window::resize_events().map(|(_, size)| Message::Width(size.width));
    if s.stream.is_some() {
        Subscription::batch([width, Subscription::run(ticks)])
    } else {
        width
    }
}

/// A tick every 60 ms. iced's own timer needs an async runtime this program
/// does not carry, so a small thread counts the time.
fn ticks() -> impl iced::futures::Stream<Item = Message> {
    use iced::futures::{SinkExt, StreamExt};
    iced::stream::channel(1, async |mut out| {
        let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<()>();
        std::thread::spawn(move || {
            while tx.unbounded_send(()).is_ok() {
                std::thread::sleep(Duration::from_millis(60));
            }
        });
        while rx.next().await.is_some() {
            let _ = out.send(Message::Tick).await;
        }
    })
}

fn boot() -> (Sender, Task<Message>) {
    let remembered = load_remembered();
    let mut state = Sender {
        device: remembered.device,
        second: remembered.second,
        virtual_devices: remembered.virtual_devices,
        computer: remembered.computer,
        address: remembered.address,
        saved: link::saved(),
        test_channel: update::test_channel(),
        searching: true,
        logo: Some(image::Handle::from_bytes(LOGO)),
        width: WIDTH,
        ..Sender::default()
    };
    if state.virtual_devices {
        // They are gone after a restart of the computer.
        let _ = virt::create();
    }
    state.refresh_devices();
    state.say(Tone::Info, "Suche Faderust im Netz …");
    let extra = state.address.trim().parse::<std::net::IpAddr>().ok();
    (
        state,
        Task::batch([
            Task::perform(async move { link::search(extra) }, Message::Searched),
            Task::perform(async { update::check() }, Message::Checked),
        ]),
    )
}

fn update(s: &mut Sender, m: Message) -> Task<Message> {
    match m {
        Message::Width(w) => {
            s.width = w;
            Task::none()
        }
        Message::Drag => window::oldest().and_then(window::drag),
        Message::Minimize => window::oldest().and_then(|id| window::minimize(id, true)),
        Message::Close => iced::exit(),
        Message::Resize => {
            window::oldest().and_then(|id| window::drag_resize(id, window::Direction::SouthEast))
        }
        Message::Search => {
            s.searching = true;
            s.refresh_devices();
            s.say(Tone::Info, "Suche Faderust im Netz …");
            let extra = s.address.trim().parse::<std::net::IpAddr>().ok();
            Task::perform(async move { link::search(extra) }, Message::Searched)
        }
        Message::Address(a) => {
            s.address = a;
            save_remembered(s);
            Task::none()
        }
        Message::Searched(res) => {
            s.searching = false;
            match res {
                Ok(found) => {
                    if found.is_empty() {
                        s.say(
                            Tone::Bad,
                            "Faderust nicht gefunden. In Faderust den Netzwerk-Eingang \
                             einrichten, Firewall (UDP 6981) prüfen oder die IP eintragen.",
                        );
                    } else {
                        s.say(Tone::Good, "Faderust gefunden.");
                    }
                    // Keep the chosen computer if it answered again.
                    let keep = s
                        .computer
                        .as_ref()
                        .filter(|c| found.iter().any(|f| &f.name == *c))
                        .cloned();
                    s.computer = keep.or_else(|| found.first().map(|f| f.name.clone()));
                    s.found = found;
                }
                Err(e) => s.say(Tone::Bad, e),
            }
            Task::none()
        }
        Message::Device(d) => {
            s.device = Some(d);
            save_remembered(s);
            restart(s)
        }
        Message::Second(d) => {
            s.second = (d != OFF).then_some(d);
            save_remembered(s);
            restart(s)
        }
        Message::VirtualDevices(on) => {
            let done = if on { virt::create() } else { virt::remove() };
            if let Err(e) = done {
                s.say(Tone::Bad, e);
                return Task::none();
            }
            s.virtual_devices = on;
            s.refresh_devices();
            if on {
                // Both are picked at once, ready to start.
                let find = |name: &str| s.devices.iter().find(|d| d.ends_with(name)).cloned();
                let (first, second) = (find(virt::FIRST), find(virt::SECOND));
                s.device = first.or_else(|| s.device.clone());
                s.second = second;
            }
            save_remembered(s);
            restart(s)
        }
        Message::Computer(c) => {
            s.computer = Some(c);
            save_remembered(s);
            Task::none()
        }
        Message::Code(c) => {
            s.code = c.chars().filter(char::is_ascii_digit).take(6).collect();
            Task::none()
        }
        Message::Start => start(s),
        Message::Paired(res) => match res {
            Ok((computer, token, key)) => {
                let _ = link::save(&computer, &token, &key);
                s.saved = link::saved();
                s.code.clear();
                start(s)
            }
            Err(e) => {
                s.say(Tone::Bad, e);
                Task::none()
            }
        },
        Message::Tick => {
            if let Some(running) = &s.stream {
                // Falls slowly, rises at once.
                let now = running.take_level();
                s.level = if now > s.level { now } else { s.level * 0.85 };
            }
            if let Some(running) = &s.second_stream {
                let now = running.take_level();
                s.second_level = if now > s.second_level {
                    now
                } else {
                    s.second_level * 0.85
                };
            }
            Task::none()
        }
        Message::Check => {
            s.checking = true;
            s.say(Tone::Info, "Suche nach Updates …");
            Task::perform(async { update::check() }, Message::Checked)
        }
        Message::Checked(res) => {
            let manual = std::mem::take(&mut s.checking);
            match res {
                Ok(Some(u)) => {
                    s.say(Tone::Good, format!("Update {} verfügbar.", u.version));
                    s.update = Some(u);
                }
                Ok(None) => {
                    s.update = None;
                    if manual {
                        s.say(Tone::Good, "Der Sender ist aktuell.");
                    }
                }
                Err(e) => {
                    if manual {
                        s.say(Tone::Bad, e);
                    }
                }
            }
            Task::none()
        }
        Message::TestChannel(on) => {
            s.test_channel = on;
            if let Err(e) = update::set_test_channel(on) {
                s.say(Tone::Bad, e);
            }
            s.update = None;
            s.checking = true;
            Task::perform(async { update::check() }, Message::Checked)
        }
        Message::Install => {
            let Some(u) = s.update.clone() else {
                return Task::none();
            };
            // The sound stops: the program starts again with the new version.
            s.halt();
            s.say(Tone::Info, format!("Installiere {} …", u.version));
            Task::perform(async move { update::install(&u) }, Message::Installed)
        }
        Message::Installed(res) => {
            match res {
                Ok(exe) => {
                    if std::process::Command::new(exe).spawn().is_ok() {
                        std::process::exit(0);
                    }
                    s.say(
                        Tone::Good,
                        "Update installiert. Bitte faderust-send neu starten.",
                    );
                }
                Err(e) => s.say(Tone::Bad, e),
            }
            Task::none()
        }
        Message::Stop => {
            s.halt();
            s.say(Tone::Info, "Gestoppt.");
            Task::none()
        }
        Message::RemoteMedia => {
            if let Some((ip, token, key)) = &s.peer {
                match media::send_to_faderust(
                    *ip,
                    token,
                    key,
                    faderust_engine::net::media::Cmd::Toggle,
                ) {
                    Ok(()) => s.say(Tone::Info, "Pause / Weiter an Windows geschickt."),
                    Err(e) => s.say(Tone::Bad, e),
                }
            }
            Task::none()
        }
        Message::Ended(gen, e) => {
            if gen == s.generation {
                s.halt();
                if e.is_empty() {
                    s.say(Tone::Info, "Gestoppt.");
                } else {
                    s.say(Tone::Bad, format!("Gestoppt: {e}"));
                }
            }
            Task::none()
        }
    }
}

/// A changed choice of sounds counts at once while sending.
fn restart(s: &mut Sender) -> Task<Message> {
    if s.stream.is_none() {
        return Task::none();
    }
    s.halt();
    start(s)
}

/// Starts sending: with the saved pairing at once, otherwise pairs first.
fn start(s: &mut Sender) -> Task<Message> {
    let Some(computer) = s.computer.clone() else {
        s.say(Tone::Bad, "Kein Rechner gewählt. Erst suchen.");
        return Task::none();
    };
    let Some(found) = s.found.iter().find(|f| f.name == computer).cloned() else {
        s.say(Tone::Bad, "Der Rechner antwortet nicht. Erneut suchen?");
        return Task::none();
    };
    if let Some((_, token, key)) = s.saved.iter().find(|(c, _, _)| *c == computer).cloned() {
        return begin(s, found, token, key);
    }
    if s.code.len() != 6 {
        s.say(
            Tone::Bad,
            format!("Koppeln: Code von \"{computer}\" eingeben (6 Ziffern)."),
        );
        return Task::none();
    }
    let code = s.code.clone();
    s.say(Tone::Info, "Koppeln …");
    Task::perform(
        async move {
            let (token, key) = link::pair(found.ip, &computer, &code, &link::own_name())?;
            Ok((computer, token, key))
        },
        Message::Paired,
    )
}

fn begin(s: &mut Sender, found: Found, token: String, key: String) -> Task<Message> {
    let host = cpal::default_host();
    let Ok(source) = pick(&host, s.device.as_deref()) else {
        s.say(Tone::Bad, "Keine Tonquelle gefunden.");
        return Task::none();
    };
    let addr = std::net::SocketAddr::new(found.ip, faderust_engine::net::PORT);
    let key_bytes: Option<[u8; 32]> =
        faderust_engine::net::secure::from_hex(&key).and_then(|k| k.try_into().ok());
    let token_copy = token.clone();
    // The same sound twice would only be twice as loud.
    let second = s.second.clone().filter(|d| Some(d) != s.device.as_ref());
    let second = match second {
        None => None,
        Some(label) => {
            let addr = std::net::SocketAddr::new(found.ip, faderust_engine::net::PORT_2);
            let opened = pick(&host, Some(&label))
                .and_then(|src| open(&src, addr, token.clone(), key.clone()));
            match opened {
                Ok(second) => Some(second),
                Err(e) => {
                    s.say(Tone::Bad, format!("2. Gerät: {e}"));
                    return Task::none();
                }
            }
        }
    };
    match open(&source, addr, token, key) {
        Ok((running, errors)) => {
            s.stream = Some(running);
            // Pause / play both ways; the sound still goes if this fails.
            s.listener = key_bytes
                .and_then(|k| media::Listener::start(found.ip, token_copy.clone(), k).ok());
            s.peer = key_bytes.map(|k| (found.ip, token_copy, k));
            s.generation += 1;
            s.level = 0.0;
            s.say(Tone::Good, format!("Sendet an \"{}\".", found.name));
            let gen = s.generation;
            let ended = |errors: std::sync::mpsc::Receiver<String>| {
                Task::perform(
                    async move { (gen, errors.recv().unwrap_or_default()) },
                    |(gen, e)| Message::Ended(gen, e),
                )
            };
            let mut tasks = vec![ended(errors)];
            if let Some((running, errors)) = second {
                s.second_stream = Some(running);
                tasks.push(ended(errors));
            }
            Task::batch(tasks)
        }
        Err(e) => {
            s.say(Tone::Bad, e);
            Task::none()
        }
    }
}

/// A dark card with a small heading.
fn card<'a>(title: &'a str, body: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(
        column![
            text(title).size(12).font(BOLD).color(muted_color()),
            body.into()
        ]
        .spacing(10)
        .width(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(card_bg())),
        border: iced::Border {
            color: border(),
            width: 1.0,
            radius: 4.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

fn view(s: &Sender) -> Element<'_, Message> {
    let sending = s.stream.is_some();
    // Card padding and the arrow take this much; the computer list also has
    // the dot and the search button beside it.
    let sounds = fitting(s.width, 120.0);
    let names = fitting(s.width, 230.0);
    let computers: Vec<Choice> = s.found.iter().map(|f| choice(&f.name, names)).collect();
    let list: Vec<Choice> = s.devices.iter().map(|d| choice(d, sounds)).collect();
    let need_code = !sending
        && s.computer
            .as_ref()
            .is_some_and(|c| !s.saved.iter().any(|(n, _, _)| n == c));

    // The bar shows that sound is going out, like the LEDs in Faderust.
    let meter = |level: f32| {
        progress_bar(0.0..=1.0, level.sqrt())
            .girth(8)
            .style(|_: &Theme| progress_bar::Style {
                background: Background::Color(style::well()),
                bar: Background::Color(signal()),
                border: iced::Border {
                    color: border(),
                    width: 1.0,
                    radius: 2.0.into(),
                },
            })
    };
    let label = |t: &'static str| text(t).size(12).color(muted_color());
    let mut source = column![
        label("Gerät 1 → Netzwerk"),
        style::pick(
            list.clone(),
            s.device.as_deref().map(|d| choice(d, sounds)),
            |c: Choice| Message::Device(c.full),
        )
        .placeholder("Kein Ausgang gefunden")
        .width(Length::Fill)
    ]
    .spacing(8);
    if sending {
        source = source.push(meter(s.level));
    }
    let mut choices = vec![choice(OFF, sounds)];
    choices.extend(list);
    source = source.push(label("Gerät 2 → Netzwerk 2")).push(
        style::pick(
            choices,
            Some(choice(s.second.as_deref().unwrap_or(OFF), sounds)),
            |c: Choice| Message::Second(c.full),
        )
        .width(Length::Fill),
    );
    if s.second_stream.is_some() {
        source = source.push(meter(s.second_level));
    }
    if cfg!(target_os = "linux") {
        source = source.push(
            style::check(s.virtual_devices)
                .label("Zwei virtuelle Ausgänge anlegen (Faderust-1 und -2)")
                .size(16)
                .text_size(12)
                .on_toggle(Message::VirtualDevices),
        );
    }

    let dot = |on: bool| {
        text("●")
            .size(14)
            .color(if on { signal() } else { muted_color() })
    };
    let mut target = column![row![
        dot(!s.found.is_empty()),
        style::pick(
            computers,
            s.computer.as_deref().map(|c| choice(c, names)),
            |c: Choice| Message::Computer(c.full),
        )
        .placeholder(if s.searching {
            "Suche …"
        } else {
            "Nichts gefunden"
        })
        .width(Length::Fill),
        button(
            text(if s.searching { "…" } else { "Suchen" })
                .size(13)
                .font(BOLD)
        )
        .style(style::flat(Look::Secondary))
        .on_press_maybe((!s.searching).then_some(Message::Search)),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)]
    .spacing(10);
    if need_code {
        target = target.push(
            style::input("Code aus Faderust (6 Ziffern)", &s.code)
                .on_input(Message::Code)
                .on_submit(Message::Start)
                .width(Length::Fill),
        );
    }
    target = target.push(
        style::input(
            "IP, falls Faderust nicht gefunden wird (optional)",
            &s.address,
        )
        .on_input(Message::Address)
        .on_submit(Message::Search)
        .size(13)
        .width(Length::Fill),
    );

    let media_button = sending.then(|| {
        button(text("Windows: Pause / Weiter").size(13).font(BOLD))
            .style(style::flat(Look::Secondary))
            .on_press(Message::RemoteMedia)
    });
    let go = if sending {
        button(
            text("STOPP")
                .size(15)
                .font(BOLD)
                .width(Length::Fill)
                .center(),
        )
        .style(style::key(Look::Danger))
        .on_press(Message::Stop)
    } else {
        button(
            text("START")
                .size(15)
                .font(BOLD)
                .width(Length::Fill)
                .center(),
        )
        .style(style::key(Look::Primary))
        .on_press_maybe((s.computer.is_some() && !s.devices.is_empty()).then_some(Message::Start))
    }
    .width(Length::Fill)
    .padding(10);

    let colour = match s.tone {
        Tone::Info => muted_color(),
        Tone::Good => signal(),
        Tone::Bad => danger(),
    };
    let status = text(s.status.clone()).size(13).color(colour);

    let update_button = match &s.update {
        Some(u) => button(
            text(format!("Installieren {}", u.version))
                .size(12)
                .font(BOLD),
        )
        .style(style::flat(Look::Primary))
        .on_press(Message::Install),
        None => button(text("Nach Updates suchen").size(12).font(BOLD))
            .style(style::flat(Look::Secondary))
            .on_press_maybe((!s.checking).then_some(Message::Check)),
    };
    let footer = row![
        update_button,
        style::check(s.test_channel)
            .label("Testversionen")
            .size(16)
            .text_size(12)
            .on_toggle(Message::TestChannel),
    ]
    .spacing(16)
    .align_y(iced::Alignment::Center);

    let body = column![
        card("TON", source),
        card("FADERUST-RECHNER", target),
        go,
        status,
        column(media_button.into_iter().map(Element::from)),
        space::vertical(),
        footer,
    ]
    .spacing(14)
    .padding(20);

    // Without system decorations the window is resized at this corner.
    let grip = container(
        mouse_area(container(text("◢").size(11).color(muted_color())).padding(2))
            .on_press(Message::Resize)
            .interaction(iced::mouse::Interaction::ResizingDiagonallyDown),
    )
    .align_bottom(Length::Fill)
    .align_right(Length::Fill);

    let page = column![titlebar(s), body];
    container(stack![page, grip])
        .style(|_| container::Style {
            border: iced::Border {
                color: border(),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        })
        .padding(1)
        .into()
}

/// The window's own title bar, like the mixer's: logo and name, and the
/// buttons to minimize and close. Dragging it moves the window.
fn titlebar(s: &Sender) -> Element<'_, Message> {
    let mut brand = row![].spacing(8).align_y(iced::Alignment::Center);
    if let Some(logo) = &s.logo {
        brand = brand.push(image(logo.clone()).width(28).height(28));
    }
    brand = brand
        .push(text("FADERUST").size(13).font(BOLD).color(text_color()))
        .push(text("SENDER").size(13).font(BOLD).color(accent()))
        .push(
            text(format!("v{}", env!("CARGO_PKG_VERSION")))
                .size(12)
                .color(muted_color()),
        );
    let drag = mouse_area(
        container(row![brand, space::horizontal()])
            .padding([0, 12])
            .center_y(Length::Fill),
    )
    .on_press(Message::Drag);
    let key = |glyph: &'static str, message: Message, close: bool| {
        button(text(glyph).size(18).center().width(Length::Fill))
            .width(44)
            .height(Length::Fill)
            .padding([8, 0])
            .on_press(message)
            .style(move |_, status| {
                let hot = matches!(status, button::Status::Hovered);
                button::Style {
                    background: hot
                        .then(|| Background::Color(if close { danger() } else { style::well() })),
                    text_color: if hot { text_color() } else { muted_color() },
                    ..button::Style::default()
                }
            })
    };
    container(row![
        drag,
        key("–", Message::Minimize, false),
        key("×", Message::Close, true),
    ])
    .height(44)
    .style(|_| container::Style {
        background: Some(Background::Color(card_bg())),
        ..container::Style::default()
    })
    .into()
}

#[cfg(test)]
mod name_tests {
    #[test]
    fn a_long_name_keeps_both_ends() {
        let c = super::choice(
            "Computer-Audio: Family 17h HD Audio Controller Digital Stereo (IEC958)",
            30,
        );
        assert_eq!(c.shown.chars().count(), 30);
        assert!(c.shown.starts_with("Family 17h"));
        assert!(c.shown.ends_with("(IEC958)"));
        assert_eq!(
            super::choice("Computer-Audio: Headset", 30).shown,
            "Headset"
        );
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn the_desktop_entry_quotes_the_program_path() {
        let entry = super::launcher("/home/a b/50%/\"x\"", "/i.png");
        assert!(entry.contains("Exec=\"/home/a b/50%%/\\\"x\\\"\"\n"));
        assert!(entry.contains("Icon=/i.png\n"));
    }
}
