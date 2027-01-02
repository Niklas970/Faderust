//! Start-up and the handling of messages.

use super::*;

impl App {
    pub(crate) fn new() -> (Self, Task<Message>) {
        let notices = Arc::new(Mutex::new(Vec::new()));
        #[cfg(windows)]
        cpu::start();
        let minimized = std::env::args().any(|a| a == shell::MINIMIZED_ARG);
        let visible: shell::Visible = Arc::new(AtomicBool::new(!minimized));
        let dir = config_dir();
        let core = faderust_core::start(
            Arc::new(GuiHost {
                notices: Arc::clone(&notices),
                visible: Arc::clone(&visible),
            }),
            &dir,
        );
        {
            // After an update that paused the playback: play it again, once
            // the engine can carry the sound.
            let dir = dir.clone();
            let engine = core.last_state.clone();
            let _ = std::thread::Builder::new()
                .name("faderust-media-resume".into())
                .spawn(move || media::resume(&dir, &engine));
        }
        // No settings file yet: the first start, so show the first steps.
        let first_start = !shell::prefs_path(&dir).exists();
        let prefs = shell::load_prefs(&dir);
        faderust_core::net::pair::load(
            prefs
                .net_paired
                .iter()
                .map(|p| (p[0].clone(), p[1].clone(), p[2].clone()))
                .collect(),
        );
        // A paired sender can pause and resume what plays on this computer.
        faderust_core::net::pair::set_media_handler(|cmd| {
            let _ = std::thread::Builder::new()
                .name("faderust-media".into())
                .spawn(move || media::command(cmd));
        });
        faderust_core::net::pair::set_computer(
            &std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "Faderust".into()),
        );
        apply_look(&prefs);
        let dialog = std::env::var("FADERUST_DIALOG")
            .ok()
            .and_then(|d| match d.as_str() {
                "presets" => Some(Dialog::Presets),
                "windows" => Some(Dialog::Windows),
                "settings" => Some(Dialog::Settings),
                // The appearance page of the settings.
                "design" => Some(Dialog::Settings),
                "apps" => Some(Dialog::Apps),
                "fx" => Some(Dialog::Fx(0)),
                "log" => Some(Dialog::Log),
                "selftest" => Some(Dialog::Selftest),
                "soundboard" => Some(Dialog::Soundboard),
                "help" => Some(Dialog::Help),
                _ => None,
            })
            .or(first_start.then_some(Dialog::Help));
        let mut app = App {
            view: if std::env::var("FADERUST_VIEW").as_deref() == Ok("matrix")
                || prefs.view == "matrix"
            {
                View::Matrix
            } else {
                View::Desk
            },
            mini: std::env::var_os("FADERUST_MINI").is_some(),
            mini_prev: None,
            popup_id: None,
            dialog_win: None,
            max_main: false,
            max_dialog: false,
            dialog_w: 1400.0,
            popup_at: None,
            popup_hid_main: false,
            popup_draw: Cell::new(false),
            mini_count: 0,
            hwnd: 0,
            hist_at: Instant::now(),
            restore: None,
            pending_max: false,
            size_keep: Some(Size::new(1400.0, 860.0)),
            pos_keep: None,
            win_dirty: None,
            rescaled_at: None,
            burst_from: None,
            size_log: Vec::new(),
            pinned: prefs.pinned,
            hide_after: match prefs.hide_after {
                // Standard: only closed programs leave the desk.
                None | Some(CLOSED_ONLY) => HIDE_AFTER[0],
                Some(0) => HIDE_AFTER[1],
                Some(5) => HIDE_AFTER[2],
                _ => HIDE_AFTER[3],
            },
            visible,
            win_id: None,
            dir,
            autostart: shell::autostart_enabled(),
            mic_device: None,
            net_ver: 0,
            net_error: String::new(),
            mic_default: true,
            accent_input: None,
            picker: None,
            signal_input: None,
            lcd_input: None,
            part_input: None,
            design_group: None,
            parts_open: false,
            profile_naming: false,
            reset_armed: false,
            pending_add: None,
            devices_tab: if std::env::var("FADERUST_DIALOG").as_deref() == Ok("design") {
                3
            } else {
                0
            },
            all_designs: false,
            profile_name: String::new(),
            sample: (
                Out::sample("Lautsprecher", "Kopfhörer (EarFun)", -6.0, -20.0),
                Strip::sample(
                    "Netzwerk",
                    faderust_core::net::ID,
                    false,
                    vec![true, true, false, false],
                    -8.0,
                    -26.0,
                ),
                Strip::sample(
                    "Brave",
                    "app:brave.exe",
                    true,
                    vec![false, false, true, true],
                    3.0,
                    -16.0,
                ),
            ),
            logo: image::Handle::from_bytes(LOGO),
            #[cfg(windows)]
            tray: tray_icon(),
            record_output: 0,
            recording: None,
            update: None,
            updating: false,
            prefetching: false,
            prefetched: String::new(),
            checking: false,
            test_builds: Vec::new(),
            last_check: None,
            prefs,
            dialog: None,
            core,
            notices,
            notice: vec![],
            next_toast: 0,
            strips: vec![],
            outs: vec![],
            fx: vec![],
            duck: vec![],
            presets: vec![],
            auto_seen: None,
            auto_wants: (false, false),
            auto_polling: false,
            sounds: vec![],
            sound_cache: Default::default(),
            new_preset: String::new(),
            apps_filter: String::new(),
            drag: None,
            apps_only_on: false,
            win: None,
            apps_data: None,
            polling_apps: false,
            devs: Devices {
                inputs: vec![],
                outputs: vec![],
            },
            draft: None,
            edit_at: None,
            reshaped: false,
            usb: None,
            usb_busy: false,
            last_usb: Instant::now(),
            input_devices: vec![],
            dialog_error: String::new(),
            log_text: None,
            log_view: Default::default(),
            log_filter: Default::default(),
            log_search: String::new(),
            checks: None,
            deck: None,
            deck_error: String::new(),
            jobs: vec![],
            last: Instant::now(),
            started: Instant::now(),
            ready: false,
            shot: std::env::var("FADERUST_SHOT").ok(),
        };
        app.refresh_presets();
        app.refresh_sounds();
        faderust_core::log::write(&match app.prefs.win {
            Some(w) => format!(
                "Fenster beim Start: gemerkt {:.0},{:.0} {:.0}x{:.0}",
                w[0], w[1], w[2], w[3]
            ),
            None => "Fenster beim Start: nichts gemerkt".to_string(),
        });
        app.pos_keep = app.prefs.win.map(|w| Point::new(w[0], w[1]));
        if let Some(w) = app.prefs.win {
            app.size_keep = Some(Size::new(w[2], w[3]));
        }
        // With a known screen the window is moved there first and maximised
        // afterwards (see `Message::Hwnd`); a logical position does not hit
        // the right screen reliably.
        let maximized = app.prefs.win_max && max_screen(&app.prefs).is_none();
        let (main_id, open) = window::open(main_window(app.prefs.win, maximized));
        app.win_id = Some(main_id);
        let mut tasks = vec![app.open(dialog), open.map(|id| Message::WinId(Some(id)))];
        if hide_closed(app.hide_after) {
            tasks.push(app.load_apps());
        }
        let task = Task::batch(tasks);
        (app, task)
    }

    pub(crate) fn send(&mut self, cmd: Command) {
        if let Err(e) = faderust_core::send(&self.core, cmd) {
            self.say("error", e);
        }
    }

    pub(crate) fn say(&mut self, level: &'static str, text: String) {
        // The same message again only starts its time over.
        if let Some(t) = self.notice.iter_mut().find(|t| t.text == text) {
            t.at = Instant::now();
            t.level = level;
            return;
        }
        self.next_toast += 1;
        self.notice.push(Toast {
            id: self.next_toast,
            at: Instant::now(),
            text,
            level,
        });
        if self.notice.len() > MAX_TOASTS {
            self.notice.remove(0);
        }
    }

    pub(crate) fn refresh_sounds(&mut self) {
        self.sounds = self.config().sounds;
        // Forget sounds that are no longer on the board.
        let paths: Vec<&String> = self.sounds.iter().map(|s| &s.path).collect();
        self.sound_cache.retain(|p, _| paths.contains(&p));
    }

    /// The soundboard strip on the desk, wanted while the board is on.
    pub(crate) fn set_soundboard(&mut self, on: bool) {
        let id = faderust_core::soundboard::ID;
        let mut next = self.config();
        let has = next.inputs.iter().any(|i| i.device == id);
        if on && !has {
            if let Err(e) = self.add_input(id.into(), "Soundboard".into()) {
                self.dialog_error = e;
                return;
            }
        } else if !on && has {
            while let Some(i) = next.inputs.iter().position(|i| i.device == id) {
                next.inputs.remove(i);
                next.duck_after_remove(i);
                if i < next.gains.len() {
                    next.gains.remove(i);
                }
                for p in &mut next.presets {
                    if i < p.gains.len() {
                        p.gains.remove(i);
                    }
                }
            }
            faderust_core::soundboard::stop_all();
            if let Err(e) = faderust_core::save_config(next, &self.core) {
                self.dialog_error = e;
                return;
            }
        }
        self.set_look(|p| p.soundboard = on);
    }

    pub(crate) fn config_preset_trigger(&self, name: &str) -> Option<String> {
        let config = self.core.config.lock().unwrap_or_else(|e| e.into_inner());
        let preset = config.presets.iter().find(|p| p.name == name)?;
        preset.when.clone()
    }

    pub(crate) fn refresh_presets(&mut self) {
        let cfg = self.core.config.lock().unwrap_or_else(|e| e.into_inner());
        self.presets = cfg.presets.iter().map(|p| p.name.clone()).collect();
        let wants = |kind: &str| {
            cfg.presets
                .iter()
                .any(|p| p.when.as_ref().is_some_and(|w| w.starts_with(kind)))
        };
        self.auto_wants = (wants("app:"), wants("device:"));
        // Look afresh: what is already there must not count as new.
        self.auto_seen = None;
    }

    /// Loads the preset whose program or device has just appeared.
    fn auto_load(&mut self, now: std::collections::HashSet<String>) {
        let Some(before) = self.auto_seen.replace(now) else {
            return;
        };
        let name = {
            let config = self.core.config.lock().unwrap_or_else(|e| e.into_inner());
            let now = self.auto_seen.as_ref().expect("just set");
            faderust_core::auto::fired(&config.presets, &before, now).map(str::to_owned)
        };
        let Some(name) = name else {
            return;
        };
        faderust_core::log::write(&format!("preset loaded by itself: {name}"));
        match faderust_core::load_preset(name.clone(), &self.core) {
            Ok(()) => self.say(
                "info",
                format!("{} {name}", i18n::tr("Preset automatisch geladen:")),
            ),
            Err(e) => self.say("error", e),
        }
    }

    /// Takes the engine's latest snapshot into the strips and outputs.
    pub(crate) fn apply(&mut self, snap: &UiState, dt: f32) {
        let smooth = GLIDE_SMOOTH;
        let now = Instant::now();
        let secs = hide_secs(self.hide_after);
        let closed_only = hide_closed(self.hide_after);
        let startup = now.duration_since(self.started) < Duration::from_secs(4);
        while self.strips.len() < snap.inputs.len() {
            self.strips.push(Strip {
                cache: canvas::Cache::new(),
                label: String::new(),
                db: 0.0,
                muted: false,
                shown: -120.0,
                peak: -120.0,
                peak_hold: 0.0,
                pos: 0.75,
                vel: 0.0,
                target: -120.0,
                connected: false,
                device: String::new(),
                routes: vec![],
                program: false,
                hidden: false,
                revealed: false,
                dismissed: false,
                // Not heard yet counts as heard a moment ago only, so silent
                // programs are gone a few seconds after the start.
                heard: now - Duration::from_secs(secs.saturating_sub(if startup { 0 } else { 5 })),
                row: vec![],
                hist: Vec::new(),
                anchor: None,
            });
            self.fx.push(CoreFx::default().into());
            self.duck.push(Duck::default());
        }
        self.strips.truncate(snap.inputs.len());
        self.fx.truncate(snap.inputs.len());
        self.duck.truncate(snap.inputs.len());
        for (i, (s, d)) in self.strips.iter_mut().zip(&snap.inputs).enumerate() {
            let row: Vec<Gain> = (0..snap.outputs.len())
                .map(|o| {
                    snap.gains
                        .get(i)
                        .and_then(|r| r.get(o))
                        .copied()
                        .unwrap_or(Gain {
                            db: 0.0,
                            muted: true,
                        })
                })
                .collect();
            let db = scale::strip_value(&row);
            let muted = d.muted.unwrap_or(false);
            if s.label != d.label || s.db != db || s.muted != muted || s.connected != d.connected {
                s.cache.clear();
            }
            s.label.clone_from(&d.label);
            s.db = db;
            s.muted = muted;
            s.connected = d.connected;
            s.routes = row.iter().map(|g| !g.muted).collect();
            s.row = row;
            s.program = d.device.starts_with("app:");
            if s.device != d.device {
                s.device.clone_from(&d.device);
            }
            s.target = level_of(d.level_db);
            if s.connected && s.target > -60.0 {
                s.heard = now;
            }
            if s.connected && s.target > -60.0 {
                s.dismissed = false;
            }
            // Open = Windows still lists an audio session of the program.
            let closed = closed_only
                && self.apps_data.as_ref().is_some_and(|data| {
                    let exe = s.device.strip_prefix("app:").unwrap_or_default();
                    !data.apps.iter().any(|a| a.exe.eq_ignore_ascii_case(exe))
                });
            s.hidden = s.program
                && (s.dismissed
                    || (closed && !s.revealed)
                    || (secs > 0
                        && !s.revealed
                        && now.duration_since(s.heard) >= Duration::from_secs(secs)));
            if self.dialog != Some(Dialog::Fx(i)) {
                if let Some(fx) = d.fx {
                    self.fx[i] = fx.into();
                }
                if let Some(duck) = d.duck {
                    self.duck[i] = duck;
                }
            }
            s.shown = ease(s.shown, s.target, dt);
            peak_step(&mut s.peak, &mut s.peak_hold, s.shown, dt);
            if glide(&mut s.pos, &mut s.vel, s.db, dt, smooth) {
                s.cache.clear();
            }
        }
        while self.outs.len() < snap.outputs.len() {
            self.outs.push(Out {
                cache: canvas::Cache::new(),
                label: String::new(),
                note: String::new(),
                note_on: false,
                hidden: false,
                db: 0.0,
                muted: false,
                shown: -120.0,
                peak: -120.0,
                peak_hold: 0.0,
                pos: 0.75,
                vel: 0.0,
                target: -120.0,
                playing: false,
            });
        }
        self.outs.truncate(snap.outputs.len());
        for (m, d) in self.outs.iter_mut().zip(&snap.outputs) {
            if m.label.is_empty() {
                m.hidden = self.prefs.hidden_outputs.contains(&d.label);
            }
            let master = d.master.unwrap_or_default();
            let note = if d.released {
                "Freigegeben".to_string()
            } else {
                d.device_name.clone().unwrap_or_else(|| d.device.clone())
            };
            if m.label != d.label || m.db != master.db || m.muted != master.muted || m.note != note
            {
                m.cache.clear();
            }
            m.label.clone_from(&d.label);
            m.db = master.db;
            m.muted = master.muted;
            m.note = note;
            m.note_on = d.connected && !d.released;
            m.target = level_of(d.level_db);
            // A hidden output comes back when sound starts on it again.
            let playing = m.target > -60.0;
            if m.hidden && playing && !m.playing {
                m.hidden = false;
            }
            m.playing = playing;
            m.shown = ease(m.shown, m.target, dt);
            peak_step(&mut m.peak, &mut m.peak_hold, m.shown, dt);
            if glide(&mut m.pos, &mut m.vel, m.db, dt, smooth) {
                m.cache.clear();
            }
        }
    }

    /// Moving a strip shifts all its outputs by the same amount. The levels
    /// from before the move are kept while only the strip fader moves them,
    /// so pulling it down and up again restores the differences between
    /// outputs.
    pub(crate) fn move_strip(&mut self, i: usize, db: f32) {
        let Some(s) = self.strips.get_mut(i) else {
            return;
        };
        let now = s.row.clone();
        let untouched = s.anchor.as_ref().is_some_and(|(base, applied)| {
            applied.len() == now.len()
                && base.iter().zip(&now).all(|(b, n)| b.muted == n.muted)
                && applied.iter().all(|&(o, v)| now[o].db == v)
        });
        let base = match (&s.anchor, untouched) {
            (Some((base, _)), true) => base.clone(),
            _ => now,
        };
        let changes = scale::strip_changes(&base, db);
        for &(o, v) in &changes {
            s.row[o].db = v;
        }
        s.db = db;
        s.cache.clear();
        s.anchor = Some((base, changes.clone()));
        for (o, v) in changes {
            self.send(Command::SetGain(i, o, v));
        }
    }

    /// One cell of the matrix: an input's level on a single output.
    pub(crate) fn set_cell(&mut self, i: usize, o: usize, db: f32) {
        let Some(s) = self.strips.get_mut(i) else {
            return;
        };
        let Some(g) = s.row.get_mut(o) else {
            return;
        };
        if g.db == db {
            return;
        }
        g.db = db;
        s.db = scale::strip_value(&s.row);
        s.anchor = None;
        s.cache.clear();
        self.send(Command::SetGain(i, o, db));
    }

    /// Switching an output on that sits at -inf brings it to the strip's level.
    pub(crate) fn toggle_route(&mut self, i: usize, o: usize) {
        let Some(g) = self.strips.get(i).and_then(|s| s.row.get(o)).copied() else {
            return;
        };
        if !g.muted {
            self.strips[i].row[o].muted = true;
            return self.send(Command::SetMuted(i, o, true));
        }
        if g.db <= scale::OFF {
            let level = scale::strip_value(&self.strips[i].row);
            let db = if level > scale::OFF { level } else { 0.0 };
            self.strips[i].row[o].db = db;
            self.send(Command::SetGain(i, o, db));
        }
        self.strips[i].row[o].muted = false;
        self.send(Command::SetMuted(i, o, false));
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        // The design preview's sample strips only look like strips.
        if message.is_for_sample() {
            return Task::none();
        }
        let direct = self.handle(message);
        let mut jobs = std::mem::take(&mut self.jobs);
        jobs.push(direct);
        jobs.push(self.sync_dialog_window());
        Task::batch(jobs)
    }

    pub(crate) fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SetView(v) => {
                self.view = v;
                self.save_prefs();
            }
            Message::WinId(id) => {
                self.win_id = id;
                let mut tasks = Vec::new();
                if let Some(id) = id {
                    tasks.push(window::raw_id::<Message>(id).map(Message::Hwnd));
                    if self.pinned {
                        tasks.push(window::set_level(id, window::Level::AlwaysOnTop));
                    }
                }
                return Task::batch(tasks);
            }
            Message::Hwnd(h) => {
                self.hwnd = h;
                if let Some(screen) = max_screen(&self.prefs) {
                    let rect = rect_on_screen(self.prefs.win_px, screen);
                    faderust_core::log::write(&format!(
                        "Fenster maximieren auf Bildschirm {},{} {}x{}",
                        screen[0], screen[1], screen[2], screen[3]
                    ));
                    // Twice: a screen with another scaling resizes the window
                    // as it arrives.
                    set_win_rect(h, rect);
                    set_win_rect(h, rect);
                    if std::env::args().any(|a| a == shell::MINIMIZED_ARG) {
                        self.pending_max = true;
                    } else if let Some(id) = self.win_id {
                        return window::maximize(id, true);
                    }
                } else if let (Some(rect), false) = (self.prefs.win_px, self.prefs.win_max) {
                    if px_on_screen(rect) {
                        faderust_core::log::write(&format!(
                            "Fenster setzen (Pixel): {},{} {}x{}",
                            rect[0], rect[1], rect[2], rect[3]
                        ));
                        set_win_rect(h, rect);
                        self.restore = Some((Instant::now(), rect, 0));
                    } else {
                        faderust_core::log::write(
                            "Gemerktes Fenster (Pixel) liegt auf keinem Bildschirm",
                        );
                    }
                }
            }
            Message::NetPlayPause => {
                // Every paired sender that is running; one answer is enough.
                let results: Vec<Result<(), String>> = self
                    .prefs
                    .net_paired
                    .iter()
                    .map(|p| {
                        faderust_core::net::pair::send_media(
                            &p[0],
                            faderust_core::net::media::Cmd::Toggle,
                        )
                    })
                    .collect();
                if results.iter().all(Result::is_err) {
                    if let Some(Err(e)) = results.into_iter().next() {
                        self.say("error", e);
                    }
                }
            }
            Message::DismissNotice(id) => self.notice.retain(|t| t.id != id),
            Message::Unfocused(id) => {
                // Not right after opening: the window is still taking focus.
                let fresh = self
                    .popup_at
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                if self.popup_id == Some(id) && !fresh {
                    return self.close_popup();
                }
            }
            Message::PopupAt(screen) => return self.open_popup(screen),
            Message::PopupOpened(_) => {}
            Message::DialogHwnd(h) => {
                center_over(self.hwnd, h);
            }
            Message::ClosePopup => return self.close_popup(),
            Message::WindowClose(id) => {
                if self.dialog_win == Some(id) {
                    self.dialog_win = None;
                    return Task::batch([self.open(None), window::close(id)]);
                }
                return if self.popup_id == Some(id) {
                    self.close_popup()
                } else {
                    self.hide()
                };
            }
            Message::ToggleMini => {
                if self.mini {
                    self.mini = false;
                    self.clear_caches();
                    let (size, was_pinned) = self
                        .mini_prev
                        .take()
                        .unwrap_or((Size::new(1400.0, 860.0), self.pinned));
                    self.pinned = was_pinned;
                    if let Some(id) = self.win_id {
                        return Task::batch([
                            window::resize(id, size),
                            window::set_level(
                                id,
                                if was_pinned {
                                    window::Level::AlwaysOnTop
                                } else {
                                    window::Level::Normal
                                },
                            ),
                        ]);
                    }
                } else if let Some(id) = self.win_id {
                    return window::size(id).map(Message::MiniEnter);
                }
            }
            Message::MiniEnter(size) => {
                self.mini_prev = Some((size, self.pinned));
                self.mini = true;
                self.dialog = None;
                self.pinned = true;
                self.clear_caches();
                if let Some(id) = self.win_id {
                    // Room for every visible strip in the narrow layout.
                    let count = self.shown_count();
                    self.mini_count = count;
                    return Task::batch([
                        window::resize(id, Size::new(Self::mini_width(count), 360.0)),
                        window::set_level(id, window::Level::AlwaysOnTop),
                    ]);
                }
            }
            Message::TogglePin => {
                self.pinned = !self.pinned;
                self.save_prefs();
                if let Some(id) = self.win_id {
                    return window::set_level(
                        id,
                        if self.pinned {
                            window::Level::AlwaysOnTop
                        } else {
                            window::Level::Normal
                        },
                    );
                }
            }
            Message::CloseRequested => return self.hide(),
            Message::Minimize => {
                if let Some(id) = self.win_id {
                    return window::minimize(id, true);
                }
            }
            Message::ToggleMax => {
                if let Some(id) = self.win_id {
                    return window::toggle_maximize(id);
                }
            }
            Message::Resize(direction) => {
                if let Some(id) = self.win_id {
                    return window::drag_resize(id, direction);
                }
            }
            Message::Moved(id, p) => {
                // A minimised window reports a position far off screen.
                if Some(id) == self.win_id
                    && !self.mini
                    && self.restore.is_none()
                    && p.x > -10000.0
                    && p.y > -10000.0
                {
                    self.pos_keep = Some(p);
                    self.win_dirty = Some(Instant::now());
                }
            }
            Message::Maxed(id, max) => {
                if Some(id) == self.win_id {
                    self.max_main = max;
                } else if Some(id) == self.dialog_win {
                    self.max_dialog = max;
                }
            }
            Message::Resized(id, size) => {
                if Some(id) == self.win_id || Some(id) == self.dialog_win {
                    self.jobs
                        .push(window::is_maximized(id).map(move |m| Message::Maxed(id, m)));
                }
                if Some(id) == self.dialog_win && size.width >= 200.0 {
                    self.dialog_w = size.width;
                }
                if Some(id) != self.win_id || self.restore.is_some() {
                    return Task::none();
                }
                // Sizes during a scaling change are Windows' rounding, not a wish.
                // (A minimised window reports no size at all.)
                if !self.mini && size.width >= 200.0 && size.height >= 200.0 {
                    if self.rescaled_at.is_none() {
                        self.size_keep = Some(size);
                        self.win_dirty = Some(Instant::now());
                        self.size_log.push((Instant::now(), size));
                        if self.size_log.len() > 256 {
                            self.size_log.remove(0);
                        }
                    } else {
                        // Still moving across monitors: wait on.
                        self.rescaled_at = Some(Instant::now());
                    }
                }
            }
            Message::Rescaled(id) => {
                if Some(id) != self.win_id || self.restore.is_some() {
                    return Task::none();
                }
                let now = Instant::now();
                if self.rescaled_at.is_none() {
                    self.burst_from = Some(now);
                }
                self.rescaled_at = Some(now);
            }
            Message::LogAction(action) => {
                // Read-only: selecting and copying only.
                if !action.is_edit() {
                    self.log_view.perform(action);
                }
            }
            Message::LogFilter(f) => {
                self.log_filter = f;
                self.show_log();
            }
            Message::LogSearch(t) => {
                self.log_search = t;
                self.show_log();
            }
            Message::Drag => {
                if let Some(id) = self.win_id {
                    return window::drag(id);
                }
            }
            Message::DialogDrag => {
                if let Some(id) = self.dialog_win {
                    return window::drag(id);
                }
            }
            Message::DialogMin => {
                if let Some(id) = self.dialog_win {
                    return window::minimize(id, true);
                }
            }
            Message::DialogMax => {
                if let Some(id) = self.dialog_win {
                    return window::toggle_maximize(id);
                }
            }
            Message::DialogResize(direction) => {
                if let Some(id) = self.dialog_win {
                    return window::drag_resize(id, direction);
                }
            }
            Message::DragStart(i) => self.drag = Some(i),
            Message::DragOver(j) => {
                if let Some(i) = self.drag {
                    self.move_strip_to(i, j);
                }
            }
            Message::DragEnd => {
                if self.drag.take().is_some() {
                    self.save_prefs();
                }
            }
            Message::CheckUpdate => {
                let check = self.check_update(true);
                if !self.prefs.test_channel {
                    return check;
                }
                return Task::batch([check, self.load_test_builds()]);
            }
            Message::TestBuildsLoaded(r) => match r {
                Ok(list) => self.test_builds = list,
                Err(e) => self.say("warn", format!("Test-Builds laden fehlgeschlagen: {e}")),
            },
            Message::UpdateChecked(r, manual) => {
                self.checking = false;
                match r {
                    Ok(u) => {
                        if manual && u.is_none() {
                            self.say("info", "Faderust ist aktuell".into());
                        }
                        self.update = u.or(self.update.take());
                        if let Some(t) = self.prefetch_update() {
                            return t;
                        }
                    }
                    Err(e) if manual => {
                        self.say("warn", format!("Update-Suche fehlgeschlagen: {e}"))
                    }
                    Err(_) => {}
                }
            }
            Message::Prefetched(key, r) => {
                self.prefetching = false;
                // A failure is not reported: installing downloads it again.
                if r.is_ok() {
                    self.prefetched = key;
                }
            }
            Message::InstallUpdate => {
                if let (Some(u), false) = (self.update.clone(), self.updating) {
                    self.updating = true;
                    self.remember_window();
                    let dir = self.dir.clone();
                    let engine = self.core.last_state.clone();
                    return blocking(
                        move || {
                            faderust_core::update::prefetch(&u)?;
                            // Download first, so nothing stays paused while
                            // it runs. Then pause video and music; the restarted Faderust
                            // plays them again (or this, if the setup fails).
                            let paused = media::pause_playing(&dir);
                            if paused > 0 {
                                faderust_core::log::write(&format!(
                                    "Update: {paused} Wiedergabe(n) pausiert"
                                ));
                            }
                            let r = faderust_core::update::install(&u);
                            if r.is_err() {
                                media::resume(&dir, &engine);
                            }
                            r
                        },
                        Message::UpdateInstalled,
                    );
                }
            }
            Message::UpdateInstalled(r) => {
                self.updating = false;
                match r {
                    Ok(()) => return self.handle(Message::Quit),
                    Err(e) => self.say("error", format!("Update fehlgeschlagen: {e}")),
                }
            }
            Message::Quit => {
                self.stop_recording();
                self.remember_window();
                // A recording still in its first seconds would otherwise look
                // like a crash at the next start and be skipped.
                #[cfg(windows)]
                faderust_core::apps::capture::clean_exit();
                faderust_core::log::write("Faderust beendet");
                // A stream that never closes must not keep the process, and
                // with it the audio devices, alive after Quit.
                let _ = std::thread::Builder::new()
                    .name("faderust-exit-guard".into())
                    .spawn(|| {
                        std::thread::sleep(Duration::from_secs(3));
                        std::process::exit(0);
                    });
                return iced::exit();
            }
            Message::Open(d) => return self.open(d),
            Message::AddEntry(output) => {
                // The entry is added once the device list is there.
                self.devices_tab = 0;
                let task = self.open(Some(Dialog::Settings));
                self.pending_add = Some(output);
                return task;
            }
            Message::Loaded(l) => self.loaded(l),
            Message::Failed(e) => self.dialog_error = e,
            Message::Edit(e) => self.edit(e),
            Message::Route(i, o) => self.toggle_route(i, o),
            Message::Level(i, db) => self.move_strip(i, db),
            Message::Cell(i, o, pos) => self.set_cell(i, o, scale::clamp(scale::from_pos(pos))),
            Message::ToggleRelease(o) => self.send(Command::ToggleRelease(o)),
            Message::Master(o, db) => {
                if let Some(m) = self.outs.get_mut(o) {
                    m.db = db;
                    m.cache.clear();
                }
                self.send(Command::SetMasterGain(o, db));
            }
            Message::Mute(i) => {
                if let Some(s) = self.strips.get_mut(i) {
                    s.muted = !s.muted;
                    s.cache.clear();
                    let muted = s.muted;
                    self.send(Command::SetInputMuted(i, muted));
                }
            }
            Message::MasterMute(o) => {
                if let Some(m) = self.outs.get_mut(o) {
                    m.muted = !m.muted;
                    m.cache.clear();
                    let muted = m.muted;
                    self.send(Command::SetMasterMuted(o, muted));
                }
            }
            Message::PollAuto => {
                // One look at a time, like the program list.
                if !self.auto_polling {
                    self.auto_polling = true;
                    let (apps, devices) = self.auto_wants;
                    self.jobs.push(blocking(
                        move || faderust_core::auto::present(apps, devices),
                        Message::AutoSeen,
                    ));
                }
            }
            Message::AutoSeen(now) => {
                self.auto_polling = false;
                if let Some(now) = now {
                    self.auto_load(now);
                }
            }
            Message::PollApps => {
                // One lookup at a time: a stuck audio service must not pile
                // up blocked threads every 3 s.
                if !self.polling_apps {
                    self.polling_apps = true;
                    self.jobs.push(self.load_apps());
                }
            }
            Message::Frame(now) => {
                self.check_recording();
                // The Stream Deck asked to start or stop recording.
                if record::take_toggle() {
                    let e = if self.recording.is_some() {
                        Edit::RecordStop
                    } else {
                        Edit::RecordStart
                    };
                    self.edit(e);
                }
                // A sender was paired or removed: keep the list.
                let net = faderust_core::net::pair::version();
                if net != self.net_ver {
                    self.net_ver = net;
                    let list: Vec<[String; 3]> = faderust_core::net::pair::export()
                        .into_iter()
                        .map(|(t, n, k)| [t, n, k])
                        .collect();
                    let mut prefs = self.prefs.clone();
                    prefs.net_paired = list;
                    if prefs != self.prefs {
                        shell::save_prefs(&self.dir, &prefs);
                        self.prefs = prefs;
                    }
                }
                #[cfg_attr(not(windows), allow(unused_mut))]
                let mut show = INSTANCE
                    .lock()
                    .ok()
                    .and_then(|g| g.as_ref().map(|rx| rx.try_iter().count() > 0))
                    .unwrap_or(false);
                #[cfg(windows)]
                if let Some(tray) = &mut self.tray {
                    let actions = tray.poll();
                    let config = self.core.config.lock().unwrap_or_else(|e| e.into_inner());
                    let entries = shell::tray::Entries {
                        inputs: config
                            .inputs
                            .iter()
                            .map(|i| (i.label.clone(), i.muted))
                            .collect(),
                        presets: config.presets.iter().map(|p| p.name.clone()).collect(),
                    };
                    // Not while the lock is held: building a menu takes a moment.
                    drop(config);
                    tray.sync(entries);
                    for a in actions {
                        match a {
                            shell::tray::Action::Show => show = true,
                            shell::tray::Action::Click => {
                                if self.prefs.tray_popup {
                                    let t = self.toggle_popup();
                                    self.jobs.push(t);
                                } else {
                                    show = true;
                                }
                            }
                            shell::tray::Action::Mute(i) => {
                                let muted = self.config().inputs.get(i).map(|x| x.muted);
                                if let Some(muted) = muted {
                                    if let Some(s) = self.strips.get_mut(i) {
                                        s.muted = !muted;
                                        s.cache.clear();
                                    }
                                    self.send(Command::SetInputMuted(i, !muted));
                                }
                            }
                            shell::tray::Action::Preset(name) => {
                                if let Err(e) = faderust_core::load_preset(name, &self.core) {
                                    self.say("error", e);
                                }
                            }
                            shell::tray::Action::Quit => return self.handle(Message::Quit),
                        }
                    }
                }
                // With test versions on, test builds are looked for (and
                // downloaded) in the background too, more often.
                let test = self.prefs.test_channel;
                let every = Duration::from_secs(if test { 1800 } else { 6 * 3600 });
                let due = match self.last_check {
                    None => now.duration_since(self.started) > Duration::from_secs(3),
                    Some(t) => t.elapsed() > every,
                };
                if due && !self.checking && self.shot.is_none() {
                    let t = self.check_update(false);
                    self.jobs.push(t);
                }
                if show {
                    let t = self.show();
                    self.jobs.push(t);
                }
                let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
                self.last = now;
                let snap = self
                    .core
                    .last_state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                if let Some(snap) = snap {
                    self.apply(&snap, dt);
                    self.ready = true;
                }
                if self.prefs.strip_history && self.hist_at.elapsed() >= Duration::from_millis(500)
                {
                    self.hist_at = Instant::now();
                    for s in &mut self.strips {
                        s.hist.push(((s.shown + 60.0) / 60.0).clamp(0.0, 1.0));
                        if s.hist.len() > HIST_LEN {
                            s.hist.remove(0);
                        }
                    }
                }
                // Putting the saved rect back: Windows resizes a window that
                // lands on a monitor with other scaling, so set it again.
                if let Some((began, rect, step)) = self.restore {
                    let ms = began.elapsed().as_millis();
                    if ms > 1500 {
                        self.restore = None;
                        self.win_dirty = None;
                        self.rescaled_at = None;
                        self.burst_from = None;
                        if let Some(now) = win_rect(self.hwnd) {
                            faderust_core::log::write(&format!(
                                "Fenster steht jetzt: {},{} {}x{}",
                                now[0], now[1], now[2], now[3]
                            ));
                        }
                    } else if (step == 0 && ms > 250) || (step == 1 && ms > 800) {
                        set_win_rect(self.hwnd, rect);
                        self.restore = Some((began, rect, step + 1));
                    }
                }
                // Where the window is gets written once it has been still for a
                // moment, so it survives any way the program ends (an update's
                // setup stops it hard).
                if self
                    .win_dirty
                    .is_some_and(|t| t.elapsed() > Duration::from_millis(800))
                {
                    self.win_dirty = None;
                    self.remember_window();
                }
                // The window settled on a monitor with another scaling: give it
                // back the size it had, down to the pixel.
                if self
                    .rescaled_at
                    .is_some_and(|t| t.elapsed() > Duration::from_millis(700))
                {
                    self.rescaled_at = None;
                    // The size from before the move began; a size reported just
                    // ahead of the first scaling change may already be Windows'.
                    let before = self.burst_from.take().and_then(|from| {
                        self.size_log
                            .iter()
                            .rev()
                            .find(|(t, _)| *t + Duration::from_millis(150) < from)
                            .map(|(_, s)| *s)
                    });
                    let want = before.or(self.size_keep);
                    if let (Some(id), Some(want), false) = (self.win_id, want, self.mini) {
                        self.jobs.push(window::is_maximized(id).then(move |max| {
                            if max {
                                Task::none()
                            } else {
                                window::size(id).then(move |now| {
                                    if (now.width - want.width).abs() > 0.5
                                        || (now.height - want.height).abs() > 0.5
                                    {
                                        faderust_core::log::write(&format!(
                                            "Fenster nach Monitorwechsel {}x{} statt {}x{}, zurückgesetzt",
                                            now.width, now.height, want.width, want.height
                                        ));
                                        window::resize(id, want)
                                    } else {
                                        Task::none()
                                    }
                                })
                            }
                        }));
                    }
                }
                // A program came or went: the compact window follows, keeping its height.
                if self.mini && self.mini_count != self.shown_count() {
                    self.mini_count = self.shown_count();
                    if let Some(id) = self.win_id {
                        let width = Self::mini_width(self.shown_count());
                        self.jobs.push(
                            window::size(id)
                                .then(move |s| window::resize(id, Size::new(width, s.height))),
                        );
                    }
                }
                let notices: Vec<Notice> =
                    std::mem::take(&mut *self.notices.lock().unwrap_or_else(|e| e.into_inner()));
                if let Some(n) = notices.into_iter().last() {
                    self.say(n.level, n.text);
                }
                self.notice.retain(|t| t.at.elapsed() < t.life());
                if self
                    .edit_at
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(800))
                {
                    self.flush_draft();
                }
                if self.dialog == Some(Dialog::Settings)
                    && !self.usb_busy
                    && self.last_usb.elapsed() >= Duration::from_secs(2)
                {
                    self.last_usb = Instant::now();
                    let t = Task::batch([self.load_usb(), self.load_deck()]);
                    self.jobs.push(t);
                }
                let t = now.duration_since(self.started).as_secs_f32();
                if self.shot.is_some() && t > 2.5 && self.ready {
                    return window::latest().map(Message::Id);
                }
            }
            Message::Id(Some(id)) => return window::screenshot(id).map(Message::Shot),
            Message::Id(None) => {}
            Message::Shot(shot) => {
                if let Some(path) = self.shot.take() {
                    save_png(&path, &shot);
                }
                return iced::exit();
            }
        }
        Task::none()
    }

    pub(crate) fn set_fx(&mut self, i: usize, f: impl FnOnce(&mut Fx)) {
        if let Some(fx) = self.fx.get_mut(i) {
            f(fx);
            let core: CoreFx = (&*fx).into();
            self.send(Command::SetFx(i, core));
        }
    }

    pub(crate) fn set_duck(&mut self, i: usize, f: impl FnOnce(&mut Duck)) {
        if let Some(duck) = self.duck.get_mut(i) {
            f(duck);
            let duck = *duck;
            self.send(Command::SetDuck(i, duck));
        }
    }
}
