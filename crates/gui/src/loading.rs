//! Reading devices, programs and logs, and applying what was read.

use super::*;

impl App {
    pub(crate) fn load_apps(&self) -> Task<Message> {
        blocking(faderust_core::get_apps, |r| {
            Message::Loaded(Loaded::Apps(r))
        })
    }

    pub(crate) fn load_devices(&self) -> Task<Message> {
        blocking(faderust_core::get_devices, |r| {
            Message::Loaded(Loaded::Devices(r))
        })
    }

    pub(crate) fn load_usb(&self) -> Task<Message> {
        let core = Arc::clone(&self.core);
        blocking(
            move || faderust_core::get_usb_cable(&core),
            |s| Message::Loaded(Loaded::Usb(s)),
        )
    }

    /// Finishes the file and says where it is.
    pub(crate) fn stop_recording(&mut self) {
        if let Some((recorder, _)) = self.recording.take() {
            let path = recorder.path().display().to_string();
            drop(recorder);
            self.say(
                "info",
                format!("{} {path}", i18n::tr("Aufnahme gespeichert:")),
            );
        }
    }

    /// Ends a recording whose output is gone or whose file cannot grow.
    pub(crate) fn check_recording(&mut self) {
        let Some((recorder, label)) = &self.recording else {
            return;
        };
        let same = self
            .config()
            .outputs
            .iter()
            .enumerate()
            .any(|(o, out)| record::records(o) && &out.label == label);
        if !recorder.running() || !same {
            self.stop_recording();
        }
    }

    /// Fills the log page with the lines that pass filter and search.
    pub(crate) fn show_log(&mut self) {
        let shown = self.shown_log();
        self.log_view = iced::widget::text_editor::Content::with_text(&shown);
    }

    pub(crate) fn shown_log(&self) -> String {
        let log = self.log_text.as_deref().unwrap_or_default();
        logview::lines(log, self.log_filter, &self.log_search)
    }

    pub(crate) fn load_log(&self) -> Task<Message> {
        blocking(
            || faderust_core::log::tail(usize::MAX),
            |t| Message::Loaded(Loaded::Log(t)),
        )
    }

    pub(crate) fn load_selftest(&self) -> Task<Message> {
        let core = Arc::clone(&self.core);
        blocking(
            move || faderust_core::run_selftest(&core, bundled_plugin_version()),
            |r| Message::Loaded(Loaded::Selftest(r)),
        )
    }

    pub(crate) fn load_deck(&self) -> Task<Message> {
        let core = Arc::clone(&self.core);
        blocking(
            move || {
                faderust_core::streamdeck_status(
                    &core,
                    resource(faderust_core::PLUGIN_VERSION_FILE),
                )
            },
            |s| Message::Loaded(Loaded::Deck(s)),
        )
    }

    pub(crate) fn refresh_dialog(&mut self) -> Task<Message> {
        self.dialog_error.clear();
        match self.dialog {
            Some(Dialog::Windows) => self.load_windows(),
            // The choices for what loads a preset.
            Some(Dialog::Presets) => Task::batch([self.load_apps(), self.load_devices()]),
            Some(Dialog::Apps) => {
                self.input_devices = self.config().inputs.into_iter().map(|i| i.device).collect();
                Task::batch([self.load_apps(), self.load_windows(), self.load_devices()])
            }
            Some(Dialog::Settings) => {
                Task::batch([self.load_devices(), self.load_usb(), self.load_deck()])
            }
            Some(Dialog::Log) => self.load_log(),
            Some(Dialog::Selftest) => {
                self.checks = None;
                self.load_selftest()
            }
            _ => Task::none(),
        }
    }

    pub(crate) fn config(&self) -> CoreConfig {
        self.core
            .config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(crate) fn endpoint_mut(&mut self, id: &str) -> Option<&mut faderust_core::Endpoint> {
        let w = self.win.as_mut()?;
        w.playback
            .iter_mut()
            .chain(w.recording.iter_mut())
            .find(|e| e.id == id)
    }

    /// A virtual cable's capture side or a program as a new input, at 0 dB
    /// on every output.
    pub(crate) fn add_input(&mut self, device: String, label: String) -> Result<(), String> {
        let mut next = self.config();
        // A program is one input, however often it is asked for.
        if device.starts_with("app:")
            && next
                .inputs
                .iter()
                .any(|i| i.device.eq_ignore_ascii_case(&device))
        {
            self.input_devices = next.inputs.into_iter().map(|i| i.device).collect();
            return Ok(());
        }
        next.inputs.push(InputEntry {
            label,
            device,
            fx: Default::default(),
            duck: Default::default(),
            muted: false,
        });
        next.gains
            .push(next.outputs.iter().map(|_| Gain::default()).collect());
        faderust_core::save_config(next, &self.core)?;
        self.input_devices = self.config().inputs.into_iter().map(|i| i.device).collect();
        Ok(())
    }

    /// Edits the copy of the configuration the devices dialog works on; it
    /// is saved a moment after the last change.
    pub(crate) fn draft_edit(&mut self, f: impl FnOnce(&mut CoreConfig)) {
        if let Some(d) = &mut self.draft {
            f(d);
            self.edit_at = Some(Instant::now());
        }
    }

    /// Saves the draft. Unless the lists were reshaped, the faders and
    /// presets of the running configuration are newer than the copy.
    pub(crate) fn flush_draft(&mut self) {
        let Some(mut next) = self.draft.clone() else {
            return;
        };
        self.edit_at = None;
        if !self.reshaped {
            let fresh = self.config();
            if fresh.inputs.len() == next.inputs.len() && fresh.outputs.len() == next.outputs.len()
            {
                next.gains = fresh.gains;
                next.presets = fresh.presets;
            }
        }
        match faderust_core::save_config(next, &self.core) {
            Ok(()) => self.reshaped = false,
            Err(e) => self.dialog_error = e,
        }
    }

    pub(crate) fn open(&mut self, d: Option<Dialog>) -> Task<Message> {
        if self.dialog == Some(Dialog::Settings) && d != Some(Dialog::Settings) {
            self.flush_draft();
            self.draft = None;
        }
        self.dialog = d;
        self.pending_add = None;
        self.dialog_error.clear();
        if d == Some(Dialog::Settings) {
            self.draft = Some(self.config());
            self.reshaped = false;
        }
        self.refresh_dialog()
    }

    /// Removes the input of a program, with its faders in every preset.
    pub(crate) fn remove_program(&mut self, device: &str) {
        if self.draft.is_some() {
            return;
        }
        let mut next = self.config();
        let Some(i) = next
            .inputs
            .iter()
            .position(|i| i.device.eq_ignore_ascii_case(device))
        else {
            return;
        };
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
        match faderust_core::save_config(next, &self.core) {
            Ok(()) => {
                self.input_devices = self.config().inputs.into_iter().map(|i| i.device).collect();
            }
            Err(e) => self.dialog_error = e,
        }
    }

    /// Earlier versions could record a program twice. The first input keeps
    /// its settings; later ones for the same program are removed.
    pub(crate) fn drop_duplicate_programs(&mut self) {
        if self.draft.is_some() {
            return;
        }
        let mut next = self.config();
        let mut seen: Vec<String> = Vec::new();
        let mut extra: Vec<usize> = Vec::new();
        for (i, input) in next.inputs.iter().enumerate() {
            let device = input.device.to_lowercase();
            if !device.starts_with("app:") {
                continue;
            }
            if seen.contains(&device) {
                extra.push(i);
            } else {
                seen.push(device);
            }
        }
        if extra.is_empty() {
            return;
        }
        for &i in extra.iter().rev() {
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
        match faderust_core::save_config(next, &self.core) {
            Ok(()) => {
                self.input_devices = self.config().inputs.into_iter().map(|i| i.device).collect();
                self.say("info", "Doppelte Programme entfernt".into());
            }
            Err(e) => self.dialog_error = e,
        }
    }

    pub(crate) fn loaded(&mut self, l: Loaded) {
        match l {
            Loaded::Windows(Ok(w)) => self.win = Some(w),
            Loaded::Apps(Ok(a)) => {
                self.polling_apps = false;
                self.apps_data = Some(a);
                self.drop_duplicate_programs();
            }
            Loaded::Devices(Ok(d)) => {
                self.devs = d;
                match self.pending_add.take() {
                    Some(true) => self.edit(Edit::OutAdd),
                    Some(false) => self.edit(Edit::InAdd),
                    None => {}
                }
            }
            Loaded::Windows(Err(e)) | Loaded::Apps(Err(e)) | Loaded::Devices(Err(e)) => {
                self.polling_apps = false;
                self.dialog_error = e
            }
            Loaded::Usb(s) => self.usb = Some(s),
            Loaded::Log(t) => {
                self.log_text = Some(t);
                self.show_log();
            }
            Loaded::LogAll(t) => {
                self.jobs.push(iced::clipboard::write(t));
                self.say("info", "Ganzes Protokoll kopiert".into());
            }
            Loaded::Report(t) => {
                self.jobs.push(iced::clipboard::write(t));
                let opened = faderust_core::open_issue_page();
                self.say(
                    "info",
                    match opened {
                        Ok(()) => "Bericht kopiert. Auf der Seite mit Strg+V einfügen.".into(),
                        Err(url) => format!("{} {url}", i18n::tr("Bericht kopiert. Seite:")),
                    },
                );
            }
            Loaded::Selftest(Ok(c)) => self.checks = Some(c),
            Loaded::Selftest(Err(e)) => self.dialog_error = e,
            Loaded::Deck(d) => self.deck = Some(d),
            Loaded::Sound(path, Ok(sample)) => {
                faderust_core::soundboard::play(Arc::clone(&sample), 1.0);
                self.sound_cache.insert(path, sample);
            }
            Loaded::Sound(path, Err(e)) => {
                self.dialog_error = format!("{path}: {e}");
            }
            Loaded::Done(then, r) => {
                self.usb_busy = false;
                match r {
                    Ok(()) => self.dialog_error.clear(),
                    Err(e) => self.dialog_error = e,
                }
                let t = match then {
                    Then::Nothing => Task::none(),
                    Then::Windows => self.load_windows(),
                    Then::Apps => self.load_apps(),
                    Then::Usb => self.load_usb(),
                    Then::Presets => {
                        self.refresh_presets();
                        Task::none()
                    }
                    Then::Sounds => {
                        self.refresh_sounds();
                        Task::none()
                    }
                };
                self.jobs.push(t);
            }
        }
    }
}
