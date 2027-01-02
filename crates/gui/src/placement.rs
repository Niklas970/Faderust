//! Settings on disk, window positions, the tray popup and the dialog window.

use super::*;

impl App {
    pub(crate) fn save_prefs(&mut self) {
        let prefs = shell::Prefs {
            view: if self.view == View::Matrix {
                "matrix"
            } else {
                "desk"
            }
            .into(),
            pinned: self.pinned,
            hide_after: Some(if hide_closed(self.hide_after) {
                CLOSED_ONLY
            } else {
                hide_secs(self.hide_after)
            }),
            hidden_outputs: self
                .outs
                .iter()
                .filter(|o| o.hidden)
                .map(|o| o.label.clone())
                .collect(),
            ..self.prefs.clone()
        };
        if prefs != self.prefs {
            shell::save_prefs(&self.dir, &prefs);
            self.prefs = prefs;
        }
    }

    /// Strips on the desk (inputs and outputs that are not hidden).
    pub(crate) fn shown_count(&self) -> usize {
        self.strips.iter().filter(|s| !s.hidden).count()
            + self.outs.iter().filter(|o| !o.hidden).count()
    }

    /// Window width for `count` narrow strips.
    pub(crate) fn mini_width(count: usize) -> f32 {
        (count as f32 * 134.0 + 36.0).clamp(220.0, 1600.0)
    }

    /// How much room the desk has: 0 packs the strips tightly, 1 is airy.
    fn air(&self) -> f32 {
        if self.is_mini() {
            return 0.0;
        }
        let width = self.size_keep.map_or(1400.0, |s| s.width);
        let narrow = self.slim();
        let outs = self.outs.iter().filter(|o| !o.hidden).count();
        let devices = self.strips.iter().filter(|s| !s.program && !s.hidden);
        let programs = self.strips.iter().filter(|s| s.program && !s.hidden);
        let (devices, programs) = (devices.count(), programs.count());
        let big = if narrow { 126.0 } else { 156.0 };
        // Strips, plus the frames and dividers of the three groups.
        let needed = (outs + devices) as f32 * big + programs as f32 * 126.0 + 80.0;
        let gaps = (outs + devices + programs).max(1) as f32;
        ((width - needed) / gaps / 14.0 - 4.0 / 14.0).clamp(0.0, 1.0)
    }

    /// Space between the strips.
    pub(crate) fn gap(&self) -> f32 {
        4.0 + (14.0 * self.air()).floor()
    }

    /// Padding inside a strip card.
    pub(crate) fn card_pad(&self) -> [u16; 2] {
        let air = self.air();
        // Narrow strips need their whole width for the names.
        let side = if self.slim() { 0.0 } else { 7.0 * air };
        [6 + (8.0 * air) as u16, 3 + side as u16]
    }

    /// Narrow strips: compact mode.
    pub(crate) fn tight(&self) -> bool {
        self.is_mini()
    }

    /// Narrow strips for outputs and devices: compact mode or the chosen block.
    pub(crate) fn slim(&self) -> bool {
        self.is_mini() || self.prefs.slim_strips
    }

    /// The narrow layout: compact mode, or the tray popup being drawn.
    pub(crate) fn is_mini(&self) -> bool {
        self.mini || self.popup_draw.get()
    }

    /// Writes where the main window is, so the next start (also after an
    /// update) opens it in the same place and size.
    pub(crate) fn remember_window(&mut self) {
        // Not while the window still waits to be maximised: it would be
        // remembered as not maximised.
        if self.mini || self.pending_max {
            return;
        }
        let old = self.prefs.win;
        let (Some(size), Some(pos)) = (
            self.size_keep,
            self.pos_keep.or(old.map(|w| Point::new(w[0], w[1]))),
        ) else {
            return;
        };
        let maximized = win_maximized(self.hwnd);
        if maximized != self.prefs.win_max {
            faderust_core::log::write(if maximized {
                "Fenster gemerkt: maximiert"
            } else {
                "Fenster gemerkt: nicht maximiert"
            });
            let mut prefs = self.prefs.clone();
            prefs.win_max = maximized;
            shell::save_prefs(&self.dir, &prefs);
            self.prefs = prefs;
        }
        // A maximised window has the screen's size, not the one to go back to;
        // only the screen it is on is remembered.
        if maximized {
            if let Some(screen) = win_screen(self.hwnd) {
                if Some(screen) != self.prefs.win_max_px {
                    faderust_core::log::write(&format!(
                        "Fenster gemerkt: maximiert auf Bildschirm {},{} {}x{}",
                        screen[0], screen[1], screen[2], screen[3]
                    ));
                    let mut prefs = self.prefs.clone();
                    prefs.win_max_px = Some(screen);
                    shell::save_prefs(&self.dir, &prefs);
                    self.prefs = prefs;
                }
            }
            return;
        }
        let win = Some([pos.x, pos.y, size.width, size.height]);
        if self.restore.is_none() {
            if let Some(px) = win_rect(self.hwnd) {
                if Some(px) != self.prefs.win_px {
                    faderust_core::log::write(&format!(
                        "Fenster gemerkt (Pixel): {},{} {}x{}",
                        px[0], px[1], px[2], px[3]
                    ));
                    let mut prefs = self.prefs.clone();
                    prefs.win_px = Some(px);
                    shell::save_prefs(&self.dir, &prefs);
                    self.prefs = prefs;
                }
            }
        }
        if win != old {
            faderust_core::log::write(&format!(
                "Fenster gemerkt: {:.0},{:.0} {:.0}x{:.0}",
                pos.x, pos.y, size.width, size.height
            ));
            let mut prefs = self.prefs.clone();
            prefs.win = win;
            shell::save_prefs(&self.dir, &prefs);
            self.prefs = prefs;
        }
    }

    /// Closing the window keeps the mixer running in the tray.
    pub(crate) fn hide(&mut self) -> Task<Message> {
        self.remember_window();
        self.visible.store(false, Ordering::Relaxed);
        match self.win_id {
            Some(id) => window::set_mode(id, window::Mode::Hidden),
            None => Task::none(),
        }
    }

    /// Opens the compact mixer next to the tray icon in a window of its
    /// own, or closes it again. The main window stays as it is.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn toggle_popup(&mut self) -> Task<Message> {
        if self.popup_id.is_some() {
            return self.close_popup();
        }
        self.popup_at = Some(Instant::now());
        match self.win_id {
            Some(id) => window::monitor_size(id).map(Message::PopupAt),
            None => Task::done(Message::PopupAt(None)),
        }
    }

    pub(crate) fn open_popup(&mut self, screen: Option<Size>) -> Task<Message> {
        if self.popup_id.is_some() {
            return Task::none();
        }
        // Bottom right, above the taskbar.
        let screen = screen.unwrap_or(Size::new(1920.0, 1080.0));
        let size = Size::new(Self::mini_width(self.shown_count()), 360.0);
        let position = Point::new(
            (screen.width - size.width - 12.0).max(0.0),
            (screen.height - size.height - 56.0).max(0.0),
        );
        #[allow(unused_mut)]
        let mut settings = window::Settings {
            size,
            position: window::Position::Specific(position),
            resizable: false,
            decorations: false,
            level: window::Level::AlwaysOnTop,
            exit_on_close_request: false,
            icon: window::icon::from_file_data(LOGO, None).ok(),
            ..window::Settings::default()
        };
        // No taskbar button for the popup.
        #[cfg(windows)]
        {
            settings.platform_specific.skip_taskbar = true;
        }
        let (id, open) = window::open(settings);
        self.popup_id = Some(id);
        self.popup_at = Some(Instant::now());
        // The engine only sends levels while a window is shown.
        self.popup_hid_main = !self.visible.swap(true, Ordering::Relaxed);
        self.clear_caches();
        open.map(Message::PopupOpened)
    }

    pub(crate) fn close_popup(&mut self) -> Task<Message> {
        let Some(id) = self.popup_id.take() else {
            return Task::none();
        };
        if self.popup_hid_main {
            self.visible.store(false, Ordering::Relaxed);
        }
        self.popup_hid_main = false;
        self.clear_caches();
        window::close(id)
    }

    /// Keeps the settings window in step with the open dialog: opens it,
    /// closes it, or retitles it when another dialog takes its place.
    pub(crate) fn sync_dialog_window(&mut self) -> Task<Message> {
        match (self.dialog, self.dialog_win) {
            (Some(d), None) => {
                let size = match d {
                    Dialog::Fx(_) => Size::new(1120.0, 820.0),
                    Dialog::Settings => Size::new(1200.0, 820.0),
                    Dialog::Log | Dialog::Selftest => Size::new(900.0, 700.0),
                    _ => Size::new(820.0, 720.0),
                };
                // Centred over the main window, above it, like the main window
                // without system decorations.
                let position = match (self.pos_keep, self.size_keep) {
                    (Some(p), Some(m)) => window::Position::Specific(Point::new(
                        (p.x + (m.width - size.width) / 2.0).max(0.0),
                        (p.y + (m.height - size.height) / 2.0).max(0.0),
                    )),
                    _ => window::Position::Centered,
                };
                let settings = window::Settings {
                    size,
                    position,
                    decorations: false,
                    level: window::Level::AlwaysOnTop,
                    min_size: Some(Size::new(520.0, 420.0)),
                    exit_on_close_request: false,
                    icon: window::icon::from_file_data(LOGO, None).ok(),
                    ..window::Settings::default()
                };
                let (id, open) = window::open(settings);
                self.dialog_win = Some(id);
                self.dialog_w = size.width;
                // Centre it over the main window in real pixels: the logical
                // position above is wrong on a second monitor or another scale.
                open.then(move |_| window::raw_id::<Message>(id))
                    .map(Message::DialogHwnd)
            }
            (None, Some(id)) => {
                self.dialog_win = None;
                window::close(id)
            }
            _ => Task::none(),
        }
    }

    /// Window title of a dialog.
    pub(crate) fn window_title(&self, id: window::Id) -> String {
        match (self.dialog_win == Some(id), self.dialog) {
            (true, Some(d)) => format!("Faderust: {}", i18n::tr(Self::dialog_title(d))),
            _ => "Faderust".to_string(),
        }
    }

    pub(crate) fn dialog_title(d: Dialog) -> &'static str {
        match d {
            Dialog::Presets => "Presets",
            Dialog::Windows => "Windows",
            Dialog::Settings => "Einstellungen",
            Dialog::Apps => "Programme",
            Dialog::Log => "Protokoll",
            Dialog::Selftest => "Selbsttest",
            Dialog::Soundboard => "Soundboard",
            Dialog::Help => "Erste Schritte",
            Dialog::Fx(_) => "Effekte",
        }
    }

    pub(crate) fn show(&mut self) -> Task<Message> {
        self.visible.store(true, Ordering::Relaxed);
        self.popup_hid_main = false;
        let maximize = std::mem::take(&mut self.pending_max);
        match self.win_id {
            Some(id) => {
                let mut tasks = vec![
                    window::set_mode(id, window::Mode::Windowed),
                    window::minimize(id, false),
                ];
                if maximize {
                    tasks.push(window::maximize(id, true));
                }
                tasks.push(window::gain_focus(id));
                Task::batch(tasks)
            }
            None => Task::none(),
        }
    }

    pub(crate) fn load_windows(&self) -> Task<Message> {
        blocking(faderust_core::get_windows_audio, |r| {
            Message::Loaded(Loaded::Windows(r))
        })
    }
}
