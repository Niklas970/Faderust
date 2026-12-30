//! Changes the user makes, `Edit` by `Edit`.

use super::*;

impl App {
    pub(crate) fn edit(&mut self, e: Edit) {
        match e {
            Edit::DuckTrigger(i, t) => self.set_duck(i, |d| d.trigger = t),
            Edit::DuckThreshold(i, v) => self.set_duck(i, |d| d.threshold_db = v),
            Edit::DuckAmount(i, v) => self.set_duck(i, |d| d.amount_db = v),
            Edit::DuckAttack(i, v) => self.set_duck(i, |d| d.attack_ms = v),
            Edit::DuckRelease(i, v) => self.set_duck(i, |d| d.release_ms = v),
            Edit::Denoise(i, on) => self.set_fx(i, |f| f.denoise = on),
            Edit::DenoiseAmount(i, a) => self.set_fx(i, |f| f.denoise_amount = a),
            Edit::LowCut(i, hz) => self.set_fx(i, |f| f.low_cut = hz),
            Edit::Eq(i, b, v) => self.set_fx(i, |f| f.eq[b] = v),
            Edit::Gate(i, on) => self.set_fx(i, |f| f.gate = on),
            Edit::GateDb(i, v) => self.set_fx(i, |f| f.gate_db = v),
            Edit::Echo(i, on) => self.set_fx(i, |f| f.echo = on),
            Edit::EchoMs(i, v) => self.set_fx(i, |f| f.echo_ms = v),
            Edit::EchoStyle(i, ms, fb, mix) => self.set_fx(i, |f| {
                f.echo = true;
                f.echo_ms = ms;
                f.echo_feedback = fb;
                f.echo_mix = mix;
            }),
            Edit::EqStyle(i, gains) => self.set_fx(i, |f| f.eq = gains),
            Edit::EchoFeedback(i, v) => self.set_fx(i, |f| f.echo_feedback = v),
            Edit::EchoMix(i, v) => self.set_fx(i, |f| f.echo_mix = v),
            Edit::MicTest(i) => faderust_core::state::mic_test(i, &self.core),
            Edit::ResetFx(i) => {
                self.set_fx(i, |f| *f = CoreFx::default().into());
                self.set_duck(i, |d| *d = Duck::default());
            }
            Edit::Refresh => {
                let t = self.refresh_dialog();
                self.jobs.push(t);
            }
            Edit::ProgramOn(device, label, pids, cable) => {
                // Park it on the quiet cable first, so it is not heard twice.
                match cable {
                    Some(cable) if !pids.is_empty() => {
                        self.jobs
                            .push(Task::done(Message::Edit(Edit::AppInputParked(
                                device, label, pids, cable,
                            ))));
                    }
                    _ => self
                        .jobs
                        .push(Task::done(Message::Edit(Edit::AppInput(device, label)))),
                }
            }
            Edit::ProgramOff(device, pids) => {
                self.remove_program(&device);
                if !pids.is_empty() {
                    // Back to the Windows default.
                    self.jobs.push(blocking(
                        move || faderust_core::set_app_output(pids, None),
                        |r| Message::Loaded(Loaded::Done(Then::Apps, r)),
                    ));
                } else {
                    self.jobs.push(self.load_apps());
                }
            }
            Edit::AppInputParked(device, label, pids, cable) => {
                self.jobs.push(blocking(
                    move || {
                        faderust_core::set_app_output(pids, Some(cable))?;
                        // Recording it mid-move can leave it without sound.
                        std::thread::sleep(Duration::from_millis(800));
                        Ok(())
                    },
                    move |r: Result<(), String>| match r {
                        Ok(()) => Message::Edit(Edit::AppInput(device.clone(), label.clone())),
                        Err(e) => Message::Failed(e),
                    },
                ));
            }
            Edit::AppInput(device, label) => {
                let r = self.add_input(device, label);
                if let Err(e) = r {
                    self.dialog_error = e;
                }
                self.jobs.push(self.load_apps());
            }
            Edit::WinDefault(id, comm) => {
                self.jobs.push(blocking(
                    move || faderust_core::set_default_device(id, comm),
                    |r| Message::Loaded(Loaded::Done(Then::Windows, r)),
                ));
            }
            Edit::WinVolume(id, v) => {
                let vol = (v / 100.0).clamp(0.0, 1.0);
                if let Some(e) = self.endpoint_mut(&id) {
                    e.volume = vol;
                }
                self.jobs.push(blocking(
                    move || faderust_core::set_device_volume(id, Some(vol), None),
                    |r| Message::Loaded(Loaded::Done(Then::Nothing, r)),
                ));
            }
            Edit::WinMute(id, muted) => {
                if let Some(e) = self.endpoint_mut(&id) {
                    e.muted = muted;
                }
                self.jobs.push(blocking(
                    move || faderust_core::set_device_volume(id, None, Some(muted)),
                    |r| Message::Loaded(Loaded::Done(Then::Nothing, r)),
                ));
            }
            Edit::InLabel(i, t) => self.draft_edit(|c| {
                if let Some(x) = c.inputs.get_mut(i) {
                    x.label = t;
                }
            }),
            Edit::InDevice(i, d) => self.draft_edit(|c| {
                if let Some(x) = c.inputs.get_mut(i) {
                    x.device = d;
                }
            }),
            Edit::InAdd => {
                let device = self.devs.inputs.first().map(|d| d.name.clone());
                if let Some(device) = device {
                    self.reshaped = true;
                    self.draft_edit(|c| {
                        c.inputs.push(InputEntry {
                            label: format!("Eingang {}", c.inputs.len() + 1),
                            device,
                            fx: Default::default(),
                            duck: Default::default(),
                            muted: false,
                        });
                        c.gains
                            .push(c.outputs.iter().map(|_| Gain::default()).collect());
                        for p in &mut c.presets {
                            p.gains
                                .push(c.outputs.iter().map(|_| Gain::default()).collect());
                        }
                    });
                }
            }
            Edit::InRemove(i) => {
                self.reshaped = true;
                self.draft_edit(|c| {
                    if i < c.inputs.len() {
                        c.inputs.remove(i);
                        c.duck_after_remove(i);
                        if i < c.gains.len() {
                            c.gains.remove(i);
                        }
                        for p in &mut c.presets {
                            if i < p.gains.len() {
                                p.gains.remove(i);
                            }
                        }
                    }
                });
            }
            Edit::InMove(i, by) => {
                self.reshaped = true;
                self.draft_edit(|c| {
                    let j = i as isize + by;
                    if j >= 0 && (j as usize) < c.inputs.len() {
                        let j = j as usize;
                        c.inputs.swap(i, j);
                        c.duck_after_swap(i, j);
                        if i < c.gains.len() && j < c.gains.len() {
                            c.gains.swap(i, j);
                        }
                        for p in &mut c.presets {
                            if i < p.gains.len() && j < p.gains.len() {
                                p.gains.swap(i, j);
                            }
                        }
                    }
                });
            }
            Edit::OutLabel(o, t) => self.draft_edit(|c| {
                if let Some(x) = c.outputs.get_mut(o) {
                    x.label = t;
                }
            }),
            Edit::OutDevice(o, d) => self.draft_edit(|c| {
                if let Some(x) = c.outputs.get_mut(o) {
                    x.device = d;
                }
            }),
            Edit::OutBuffer(o, t) => {
                if t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()) {
                    self.draft_edit(|c| {
                        if let Some(x) = c.outputs.get_mut(o) {
                            x.buffer_ms = t.parse().unwrap_or(0);
                        }
                    });
                }
            }
            Edit::OutRelease(o, secs) => self.draft_edit(|c| {
                if let Some(x) = c.outputs.get_mut(o) {
                    x.release_secs = secs;
                }
            }),
            Edit::OutAdd => {
                let device = self.devs.outputs.first().map(|d| d.name.clone());
                if let Some(device) = device {
                    self.reshaped = true;
                    self.draft_edit(|c| {
                        c.outputs.push(faderust_core::config::OutputEntry {
                            label: format!("Ausgang {}", c.outputs.len() + 1),
                            device,
                            buffer_ms: 60,
                            master: Default::default(),
                            release_secs: 30,
                        });
                        for row in c
                            .gains
                            .iter_mut()
                            .chain(c.presets.iter_mut().flat_map(|p| p.gains.iter_mut()))
                        {
                            row.push(Gain::default());
                        }
                    });
                }
            }
            Edit::MicDefault(on) => self.mic_default = on,
            Edit::MicAdd => {
                if let Some(cable) = self.mic_cable() {
                    self.reshaped = true;
                    let recordings: Vec<String> =
                        self.devs.inputs.iter().map(|d| d.name.clone()).collect();
                    let counterpart = faderust_core::names::cable_counterpart(&cable, &recordings);
                    self.draft_edit(|c| {
                        c.outputs.push(faderust_core::config::OutputEntry {
                            label: i18n::tr("Programm-Mikro"),
                            device: cable,
                            buffer_ms: 30,
                            master: Default::default(),
                            release_secs: 30,
                        });
                        // The first input (usually the microphone) at 0 dB, the rest muted.
                        for row in c
                            .gains
                            .iter_mut()
                            .chain(c.presets.iter_mut().flat_map(|p| p.gains.iter_mut()))
                        {
                            row.push(Gain::default());
                        }
                        for (i, row) in c.gains.iter_mut().enumerate() {
                            if let Some(g) = row.last_mut() {
                                g.muted = i != 0;
                            }
                        }
                    });
                    if self.mic_default {
                        let name = counterpart.clone();
                        self.jobs.push(blocking(
                            move || {
                                let w = faderust_core::get_windows_audio()?;
                                match w.recording.iter().find(|d| d.name == name) {
                                    Some(d) => {
                                        faderust_core::set_default_device(d.id.clone(), true)
                                    }
                                    None => Ok(()),
                                }
                            },
                            |r| Message::Loaded(Loaded::Done(Then::Nothing, r)),
                        ));
                    }
                    self.mic_device = Some(counterpart);
                }
            }
            Edit::OutRemove(o) => {
                self.reshaped = true;
                self.draft_edit(|c| {
                    if o < c.outputs.len() {
                        c.outputs.remove(o);
                        for row in c
                            .gains
                            .iter_mut()
                            .chain(c.presets.iter_mut().flat_map(|p| p.gains.iter_mut()))
                        {
                            if o < row.len() {
                                row.remove(o);
                            }
                        }
                    }
                });
            }
            Edit::OutMove(o, by) => {
                self.reshaped = true;
                self.draft_edit(|c| {
                    let j = o as isize + by;
                    if j >= 0 && (j as usize) < c.outputs.len() {
                        let j = j as usize;
                        c.outputs.swap(o, j);
                        for row in c
                            .gains
                            .iter_mut()
                            .chain(c.presets.iter_mut().flat_map(|p| p.gains.iter_mut()))
                        {
                            if o < row.len() && j < row.len() {
                                row.swap(o, j);
                            }
                        }
                    }
                });
            }
            Edit::UsbSetup => {
                self.usb_busy = true;
                self.dialog_error.clear();
                let core = Arc::clone(&self.core);
                self.jobs.push(blocking(
                    move || {
                        faderust_core::setup_usb_cable()?;
                        faderust_core::set_usb_cable(true, &core)?;
                        faderust_core::usb_cable_ready(&core);
                        Ok(())
                    },
                    |r| Message::Loaded(Loaded::Done(Then::Usb, r)),
                ));
            }
            Edit::UsbEnable(on) => {
                let core = Arc::clone(&self.core);
                self.jobs.push(blocking(
                    move || faderust_core::set_usb_cable(on, &core),
                    |r| Message::Loaded(Loaded::Done(Then::Usb, r)),
                ));
            }
            Edit::UsbCount(n) => {
                let core = Arc::clone(&self.core);
                self.jobs.push(blocking(
                    move || faderust_core::set_usb_cable_count(n, &core),
                    |r| Message::Loaded(Loaded::Done(Then::Usb, r)),
                ));
            }
            Edit::NetPair => {
                self.net_error.clear();
                if let Err(e) = faderust_core::net::pair::start_pairing() {
                    self.net_error = format!("{} {e}", i18n::tr("Koppeln nicht möglich:"));
                }
            }
            Edit::NetPairStop => faderust_core::net::pair::stop_pairing(),
            Edit::NetUnpair(token) => faderust_core::net::pair::unpair(&token),
            Edit::NetMedia(token) => {
                self.net_error.clear();
                if let Err(e) = faderust_core::net::pair::send_media(
                    &token,
                    faderust_core::net::media::Cmd::Toggle,
                ) {
                    self.net_error = e;
                }
            }
            Edit::UsbRepair => {
                self.usb_busy = true;
                self.dialog_error.clear();
                let core = Arc::clone(&self.core);
                self.jobs.push(blocking(
                    move || faderust_core::repair_usb_cable(&core),
                    |r| Message::Loaded(Loaded::Done(Then::Usb, r)),
                ));
            }
            Edit::UsbRemove => {
                self.usb_busy = true;
                let core = Arc::clone(&self.core);
                self.jobs.push(blocking(
                    move || faderust_core::remove_usb_cable(&core),
                    |r| Message::Loaded(Loaded::Done(Then::Usb, r)),
                ));
            }
            Edit::OpenLogFolder => {
                if let Err(e) = faderust_core::open_log_folder() {
                    self.say("info", e);
                }
            }
            Edit::CopyLog => {
                if self.log_text.is_some() {
                    self.jobs.push(iced::clipboard::write(self.shown_log()));
                    self.say("info", "Protokoll kopiert".into());
                }
            }
            Edit::CopyLogAll => {
                self.jobs.push(blocking(
                    || faderust_core::log::tail(usize::MAX),
                    |t| Message::Loaded(Loaded::LogAll(t)),
                ));
            }
            Edit::RecordOutput(o) => self.record_output = o,
            Edit::RecordStart => {
                let config = self.config();
                let o = self
                    .record_output
                    .min(config.outputs.len().saturating_sub(1));
                let Some(out) = config.outputs.get(o) else {
                    return;
                };
                let path = recording_path(&out.label);
                match record::Recorder::start(o, &path) {
                    Ok(r) => self.recording = Some((r, out.label.clone())),
                    Err(e) => self.say("error", e),
                }
            }
            Edit::RecordStop => self.stop_recording(),
            Edit::RecordFolder => {
                if let Err(e) = faderust_core::open_recordings_folder(&recordings_dir()) {
                    self.say("info", e);
                }
            }
            Edit::ReportProblem => {
                let core = Arc::clone(&self.core);
                self.jobs.push(blocking(
                    move || {
                        let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
                        faderust_core::problem_report(
                            faderust_core::update::own_version(),
                            faderust_core::run_selftest(&core, bundled_plugin_version()),
                            &faderust_core::log::tail(200),
                            home.ok().as_deref(),
                        )
                    },
                    |t| Message::Loaded(Loaded::Report(t)),
                ));
            }
            Edit::CopyChecks => {
                if let Some(c) = &self.checks {
                    let text = c
                        .iter()
                        .map(|c| format!("[{:?}] {}: {}", c.status, c.title, c.detail))
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.jobs.push(iced::clipboard::write(text));
                    self.say("info", "Bericht kopiert".into());
                }
            }
            Edit::InstallDeck => {
                let r = faderust_core::install_streamdeck(
                    resource(faderust_core::PLUGIN_FILE),
                    &std::env::temp_dir().join("faderust"),
                );
                self.deck_error = r.err().unwrap_or_default();
            }
            Edit::Mode(m) => self.set_look(|p| p.mode = m.into()),
            Edit::MeterSegments(on) => self.set_look(|p| p.meter_segments = on),
            Edit::PeakMark(on) => self.set_look(|p| p.peak_off = !on),
            Edit::MatrixMeters(on) => self.set_look(|p| p.matrix_meters_off = !on),
            Edit::CapShape(n) => self.set_look(|p| {
                p.cap_square = n == 1;
                p.grip_cap = n == 2;
            }),
            Edit::Scale(on) => self.set_look(|p| p.scale_off = !on),
            Edit::Glow(on) => self.set_look(|p| p.glow_off = !on),
            Edit::OneColor(on) => self.set_look(|p| p.one_color = on),
            Edit::CapValue(on) => self.set_look(|p| p.cap_value_off = !on),
            Edit::ThinTrack(on) => self.set_look(|p| p.thin_track = on),
            Edit::MeterLine(on) => self.set_look(|p| p.meter_line = on),
            Edit::StripColors(on) => self.set_look(|p| p.strip_colors = on),
            Edit::StripHead(on) => self.set_look(|p| p.strip_head = on),
            Edit::StripHistory(on) => self.set_look(|p| p.strip_history = on),
            Edit::Knobs(on) => self.set_look(|p| p.knobs = on),
            Edit::DesignGroup(group) => {
                self.design_group = group;
                self.picker = None;
                self.reset_armed = false;
            }
            Edit::PartsOpen(on) => self.parts_open = on,
            Edit::ProfileNaming(on) => {
                self.profile_naming = on;
                self.profile_name.clear();
            }
            Edit::Style(n) => {
                self.part_input = None;
                self.picker = None;
                self.set_look(|p| p.apply_style(n));
            }
            Edit::ResetAsk(on) => self.reset_armed = on,
            Edit::ResetDesign => {
                self.reset_armed = false;
                self.accent_input = None;
                self.signal_input = None;
                self.lcd_input = None;
                self.part_input = None;
                self.picker = None;
                self.set_look(shell::Prefs::reset_design);
            }
            Edit::DevicesTab(t) => {
                self.devices_tab = t;
                self.profile_naming = false;
                self.reset_armed = false;
            }
            Edit::AllDesigns(on) => self.all_designs = on,
            Edit::MeterForm(v) => self.set_look(|p| {
                p.meter_segments = v == 1;
                p.meter_look = match v {
                    2 => 1,
                    3 => 2,
                    _ => 0,
                };
                p.meter_line = v == 4;
            }),
            Edit::Density(v) => self.set_look(|p| p.density = Some(v)),
            Edit::ProfileName(t) => self.profile_name = t,
            Edit::ProfileSave => {
                let name = self.profile_name.trim().to_string();
                if !name.is_empty() {
                    self.set_look(|p| {
                        let json = p.design_json();
                        p.profiles.insert(name, json);
                    });
                    self.profile_name.clear();
                    self.profile_naming = false;
                }
            }
            Edit::ProfileLoad(name) => {
                if let Some(json) = self.prefs.profiles.get(&name).cloned() {
                    self.accent_input = None;
                    self.signal_input = None;
                    self.lcd_input = None;
                    self.part_input = None;
                    self.picker = None;
                    self.set_look(|p| {
                        p.set_design(&json);
                    });
                }
            }
            Edit::ProfileDelete(name) => self.set_look(|p| {
                p.profiles.remove(&name);
            }),
            Edit::Readout(v) => self.set_look(|p| {
                p.hide_readout = v == 0;
                p.readout_display = v == 2;
            }),
            Edit::Edge(on) => self.set_look(|p| {
                p.output_edge_off = !on;
                p.device_edge_off = !on;
                p.program_edge_off = !on;
            }),
            Edit::Corners(v) => self.set_look(|p| p.corners = v),
            Edit::UiScale(v) => self.set_look(|p| p.ui_scale = v),
            Edit::HideChips(on) => self.set_look(|p| p.hide_chips = on),
            Edit::HideName(on) => self.set_look(|p| p.hide_name = on),
            Edit::HideMute(on) => self.set_look(|p| p.hide_mute = on),
            Edit::HideFx(on) => self.set_look(|p| p.hide_fx = on),
            Edit::StripColor(id, c) => self.set_mark(id, |m| m.color = c),
            Edit::StripSymbol(id, v) => self.set_mark(id, |m| m.symbol = v),
            Edit::ButtonLook(l) => self.set_look(|p| p.button_look = l.into()),
            Edit::EchoButton(on) => self.set_look(|p| p.echo_button = on),
            Edit::ButtonRow(on) => self.set_look(|p| p.button_row = on),
            Edit::SlimStrips(on) => self.set_look(|p| p.slim_strips = on),
            Edit::Relief(on) => self.set_look(|p| p.relief = on),
            Edit::Osd(on) => self.set_look(|p| p.osd_off = !on),
            Edit::TestChannel(on) => {
                self.set_look(|p| p.test_channel = on);
                if on {
                    // Look for a test build right away.
                    self.last_check = None;
                }
            }
            Edit::Debug(on) => self.set_look(|p| p.debug = on),
            Edit::TrayPopup(on) => self.set_look(|p| p.tray_popup = on),
            Edit::Picker(t) => {
                self.picker = if self.picker.is_some_and(|(x, _)| x == t) {
                    None
                } else {
                    let hex = match t {
                        Target::Accent => self.accent(),
                        Target::Signal => self.signal(),
                        Target::Lcd => self.lcd_hex(),
                        Target::Part(x) => self
                            .prefs
                            .part_colors
                            .get(x.key())
                            .cloned()
                            .unwrap_or_else(|| self.part_default(x)),
                    };
                    Some((t, style::rgb_to_hsv(style::hex(&hex))))
                };
            }
            Edit::Hsv(t, h, s, v) => {
                self.picker = Some((t, (h, s, v)));
                let hex = style::to_hex(style::hsv_to_rgb(h, s, v));
                let mut p = self.prefs.clone();
                match t {
                    Target::Accent => {
                        self.accent_input = Some(hex.clone());
                        p.accent = hex;
                    }
                    Target::Signal => {
                        self.signal_input = Some(hex.clone());
                        p.signal = hex;
                    }
                    Target::Lcd => {
                        self.lcd_input = Some(hex.clone());
                        p.lcd_color = hex;
                    }
                    Target::Part(x) => {
                        self.part_input = Some((x, hex.clone()));
                        p.part_colors.insert(x.key().into(), hex);
                    }
                }
                // Live, without writing the file on every move.
                apply_look(&p);
                self.prefs = p;
                self.clear_caches();
            }
            Edit::HsvDone => shell::save_prefs(&self.dir, &self.prefs),
            Edit::AccentHex(t) => {
                let hex = style::parse_hex_input(&t);
                self.accent_input = Some(t);
                if let Some(c) = hex {
                    self.set_look(|p| p.accent = c);
                }
            }
            Edit::SignalHex(t) => {
                let hex = style::parse_hex_input(&t);
                self.signal_input = Some(t);
                if let Some(c) = hex {
                    self.set_look(|p| p.signal = c);
                }
            }
            Edit::Accent(c) => {
                self.accent_input = None;
                self.set_look(|p| p.accent = c);
            }
            Edit::Signal(c) => {
                self.signal_input = None;
                self.set_look(|p| p.signal = c);
            }
            Edit::LcdHex(t) => {
                let hex = style::parse_hex_input(&t);
                self.lcd_input = Some(t);
                if let Some(c) = hex {
                    self.set_look(|p| p.lcd_color = c);
                }
            }
            Edit::PartHex(x, t) => {
                let hex = style::parse_hex_input(&t);
                self.part_input = Some((x, t.clone()));
                if t.trim().is_empty() {
                    self.part_input = None;
                    self.set_look(|p| {
                        p.part_colors.remove(x.key());
                    });
                } else if let Some(c) = hex {
                    self.set_look(|p| {
                        p.part_colors.insert(x.key().into(), c);
                    });
                }
            }
            Edit::Lcd(c) => {
                self.lcd_input = None;
                self.set_look(|p| p.lcd_color = c);
            }
            Edit::Lang(l) => self.set_look(|p| p.lang = l.into()),
            Edit::Autostart(on) => match shell::set_autostart(on) {
                Ok(()) => self.autostart = on,
                Err(e) => self.dialog_error = e,
            },
            Edit::HideAfter(h) => {
                self.hide_after = h;
                self.save_prefs();
                if hide_closed(h) {
                    self.jobs.push(self.load_apps());
                }
            }
            Edit::NewPreset(t) => self.new_preset = t,
            Edit::AppsFilter(t) => self.apps_filter = t,
            Edit::AppsOnlyOn(v) => self.apps_only_on = v,
            Edit::SavePreset => {
                let name = std::mem::take(&mut self.new_preset);
                match faderust_core::save_preset(name, &self.core) {
                    Ok(()) => self.refresh_presets(),
                    Err(e) => self.say("error", e),
                }
            }
            Edit::ExportPreset(name) => {
                let core = self.core.clone();
                self.jobs.push(blocking(
                    move || -> Result<(), String> {
                        let text = faderust_core::export_preset(&name, &core)?;
                        let Some(path) = files::save_path(&name)? else {
                            return Ok(());
                        };
                        std::fs::write(&path, text).map_err(|e| e.to_string())
                    },
                    |r| Message::Loaded(Loaded::Done(Then::Nothing, r)),
                ));
            }
            Edit::ImportPreset => {
                let core = self.core.clone();
                self.jobs.push(blocking(
                    move || -> Result<(), String> {
                        let Some(path) = files::open_path()? else {
                            return Ok(());
                        };
                        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
                        faderust_core::import_preset(&text, &core).map(drop)
                    },
                    |r| Message::Loaded(Loaded::Done(Then::Presets, r)),
                ));
            }
            Edit::LoadPreset(name) => {
                if let Err(e) = faderust_core::load_preset(name, &self.core) {
                    self.say("error", e);
                }
                self.dialog = None;
            }
            Edit::PresetTrigger(name, when) => {
                let when = Some(when).filter(|w| !w.is_empty());
                if let Err(e) = faderust_core::state::set_preset_trigger(&name, when, &self.core) {
                    self.say("error", e);
                }
                self.refresh_presets();
            }
            Edit::DeletePreset(name) => {
                if let Err(e) = faderust_core::delete_preset(name, &self.core) {
                    self.say("error", e);
                }
                self.refresh_presets();
            }
            Edit::Soundboard(on) => self.set_soundboard(on),
            Edit::SoundPlay(i) => {
                if let Some(sound) = self.sounds.get(i) {
                    let path = sound.path.clone();
                    if let Some(sample) = self.sound_cache.get(&path) {
                        faderust_core::soundboard::play(Arc::clone(sample), 1.0);
                    } else {
                        self.jobs.push(blocking(
                            move || {
                                let r =
                                    faderust_core::soundboard::load(std::path::Path::new(&path))
                                        .map(Arc::new);
                                (path, r)
                            },
                            |(p, r)| Message::Loaded(Loaded::Sound(p, r)),
                        ));
                    }
                }
            }
            Edit::SoundStop => faderust_core::soundboard::stop_all(),
            Edit::SoundAdd => {
                let core = self.core.clone();
                self.jobs.push(blocking(
                    move || -> Result<(), String> {
                        let paths = files::sound_paths()?;
                        faderust_core::edit_presets(&core, |c| {
                            for p in &paths {
                                let name = p
                                    .file_stem()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                                c.sounds.push(faderust_core::config::Sound {
                                    name,
                                    path: p.to_string_lossy().into_owned(),
                                });
                            }
                            !paths.is_empty()
                        })
                        .map(drop)
                    },
                    |r| Message::Loaded(Loaded::Done(Then::Sounds, r)),
                ));
            }
            Edit::SoundRemove(i) => {
                let r = faderust_core::edit_presets(&self.core, |c| {
                    if i < c.sounds.len() {
                        c.sounds.remove(i);
                    }
                    true
                });
                if let Err(e) = r {
                    self.say("error", e);
                }
                self.refresh_sounds();
            }
            Edit::HideOut(o, h) => {
                if let Some(m) = self.outs.get_mut(o) {
                    m.hidden = h;
                }
                if !h {
                    // "N ausgeblendet" brings them all back.
                    for o in &mut self.outs {
                        o.hidden = false;
                    }
                }
                self.save_prefs();
            }
            Edit::ShowSilent => self.strips.iter_mut().filter(|s| s.hidden).for_each(|s| {
                s.revealed = true;
                s.dismissed = false;
            }),
            Edit::Dismiss(i) => {
                // The close button of a program switches it off: no input,
                // no recording, back on the Windows default.
                let device = self.strips.get(i).map(|s| s.device.clone());
                if let Some(device) = device.filter(|d| d.starts_with("app:")) {
                    let exe = device.strip_prefix("app:").unwrap_or_default();
                    let pids = self
                        .apps_data
                        .as_ref()
                        .and_then(|d| d.apps.iter().find(|a| a.exe.eq_ignore_ascii_case(exe)))
                        .map(|a| a.pids.clone())
                        .unwrap_or_default();
                    return self.edit(Edit::ProgramOff(device, pids));
                }
                if let Some(s) = self.strips.get_mut(i) {
                    s.dismissed = true;
                    s.revealed = false;
                    s.hidden = true;
                }
                self.save_prefs();
            }
            Edit::ShowOne(i) => {
                if let Some(s) = self.strips.get_mut(i) {
                    s.revealed = true;
                    s.dismissed = false;
                    s.hidden = false;
                }
            }
        }
    }

    // --- title bar -------------------------------------------------------
}
