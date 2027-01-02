//! The title bar and the strips of the desk.

use super::*;
use iced::widget::column;

impl App {
    pub(crate) fn titlebar(&self, dialog: bool) -> Element<'_, Message> {
        let compact = false;
        // Not enough room for the labels: the navigation shows icons only.
        let width = if dialog {
            self.dialog_w
        } else {
            self.size_keep.map_or(1400.0, |s| s.width)
        };
        let narrow = width
            < if self.prefs.soundboard {
                1280.0
            } else {
                1140.0
            };
        let nav = |glyph: icons::Glyph, label: &'static str, d: Dialog| -> Element<'_, Message> {
            let on = self.dialog == Some(d);
            let b = button(
                container(
                    {
                        let color = if on { on_accent() } else { accent_light() };
                        let icon: Element<'_, Message> = Canvas::new(icons::Icon {
                            glyph,
                            color,
                            on: false,
                        })
                        .width(24)
                        .height(24)
                        .into();
                        if compact || narrow {
                            row![icon]
                        } else {
                            row![
                                icon,
                                text(label).size(14).font(BOLD).color(if on {
                                    on_accent()
                                } else {
                                    text_color()
                                })
                            ]
                        }
                    }
                    .spacing(7)
                    .align_y(Vertical::Center),
                )
                .center_y(Length::Fill),
            )
            .height(if compact { 28 } else { 36 })
            .padding([0, if compact || narrow { 12 } else { 22 }])
            .on_press(Message::Open(Some(d)))
            .style(move |t, st| {
                let mut v = key(if on { Look::Primary } else { Look::Secondary })(t, st);
                if !on {
                    v.border.color = mix(border(), accent(), 0.3);
                    let hot = matches!(st, button::Status::Hovered | button::Status::Pressed);
                    // Plain black on dark, plain white on light.
                    let (base, lift) = if text_color().r > 0.5 {
                        (Color::BLACK, Color::WHITE)
                    } else {
                        (Color::WHITE, Color::BLACK)
                    };
                    v.background = Some(Background::Color(if hot {
                        mix(base, lift, 0.12)
                    } else {
                        base
                    }));
                }
                v.border.width = 1.5;
                v.border.radius = 6.0.into();
                v
            });
            if narrow {
                dialogs::tip(b, i18n::tr(label))
            } else {
                b.into()
            }
        };
        let win = |glyph: icons::Glyph, close: bool, msg: Message| {
            button(
                Canvas::new(icons::Icon {
                    glyph,
                    color: text_color(),
                    on: false,
                })
                .width(Length::Fill)
                .height(Length::Fill),
            )
            .width(48)
            .height(Length::Fill)
            .padding(0)
            .on_press(msg)
            .style(move |_, status| {
                let hot = matches!(status, button::Status::Hovered);
                button::Style {
                    background: hot.then(|| {
                        Background::Color(if close {
                            rgb(196, 43, 28)
                        } else {
                            mix(panel(), text_color(), 0.14)
                        })
                    }),
                    text_color: text_color(),
                    border: Border::default(),
                    ..button::Style::default()
                }
            })
        };
        let toggle = |glyph: icons::Glyph, on: bool, tip: &'static str, msg: Message| {
            dialogs::tip(
                button(
                    container(
                        Canvas::new(icons::Icon {
                            glyph,
                            color: if on { accent_light() } else { muted_color() },
                            on,
                        })
                        .width(18)
                        .height(18),
                    )
                    .center(Length::Fill),
                )
                .width(40)
                .height(Length::Fill)
                .padding(0)
                .on_press(msg)
                .style(move |_, status| {
                    let hot = matches!(status, button::Status::Hovered);
                    button::Style {
                        background: (hot || on).then(|| {
                            Background::Color(if hot {
                                panel_2()
                            } else {
                                mix(panel(), accent(), 0.12)
                            })
                        }),
                        text_color: muted_color(),
                        border: Border::default(),
                        ..button::Style::default()
                    }
                }),
                tip,
            )
        };
        let logo = image(self.logo.clone())
            .width(32)
            .height(32)
            .border_radius(5);
        let brand = if compact {
            row![logo]
        } else {
            row![
                logo,
                text("FADERUST").size(13).font(BOLD).color(text_color()),
                {
                    let e: Element<'_, Message> = if let (true, Some(d)) = (dialog, self.dialog) {
                        text(i18n::tr(Self::dialog_title(d)))
                            .size(14)
                            .font(BOLD)
                            .color(accent_light())
                            .into()
                    } else {
                        button(
                            text(format!("v{}", faderust_core::update::own_version()))
                                .size(12)
                                .font(MONO)
                                .color(muted_color()),
                        )
                        .padding([2, 6])
                        .on_press(Message::CheckUpdate)
                        .style(|_, status| button::Style {
                            background: None,
                            text_color: muted_color(),
                            border: Border {
                                color: if matches!(status, button::Status::Hovered) {
                                    border()
                                } else {
                                    Color::TRANSPARENT
                                },
                                width: 1.0,
                                radius: corner(3.0).into(),
                            },
                            ..button::Style::default()
                        })
                        .into()
                    };
                    e
                },
            ]
        }
        .spacing(8)
        .align_y(Vertical::Center);
        let brand: Element<'_, Message> = match &self.update {
            Some(u) => row![
                brand,
                button(
                    text(if self.updating {
                        "Lädt …".to_string()
                    } else {
                        format!("{} {}", i18n::tr("Update auf"), u.label())
                    })
                    .size(12)
                    .font(BOLD)
                    .color(on_accent())
                )
                .padding([4, 12])
                .on_press_maybe((!self.updating).then_some(Message::InstallUpdate))
                .style(key(Look::Primary)),
            ]
            .spacing(10)
            .align_y(Vertical::Center)
            .into(),
            None => brand.into(),
        };
        // A running recording stays in sight; a click ends it.
        let brand: Element<'_, Message> = if let Some((recorder, _)) = &self.recording {
            row![
                brand,
                button(
                    text(format!(
                        "{} {}",
                        i18n::tr("● Aufnahme stoppen"),
                        clock(recorder.elapsed())
                    ))
                    .size(12)
                    .font(BOLD)
                    .color(danger())
                )
                .padding([4, 10])
                .on_press(Message::Edit(Edit::RecordStop))
                .style(key(Look::Secondary)),
            ]
            .spacing(10)
            .align_y(Vertical::Center)
            .into()
        } else {
            brand
        };
        if self.mini && !dialog {
            let slim = container(
                row![
                    image(self.logo.clone())
                        .width(16)
                        .height(16)
                        .border_radius(2),
                    space().width(Length::Fill),
                    toggle(
                        icons::Glyph::Pin,
                        self.pinned,
                        if self.pinned {
                            "Nicht mehr im Vordergrund halten"
                        } else {
                            "Immer im Vordergrund"
                        },
                        Message::TogglePin
                    ),
                    toggle(
                        icons::Glyph::Compact,
                        true,
                        "Kompaktmodus beenden",
                        Message::ToggleMini
                    ),
                    win(icons::Glyph::WinClose, true, Message::CloseRequested),
                ]
                .align_y(Vertical::Center),
            )
            .height(26)
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(panel())),
                border: Border {
                    color: border(),
                    width: 1.0,
                    ..Border::default()
                },
                ..container::Style::default()
            });
            return iced::widget::mouse_area(slim)
                .on_press(Message::Drag)
                .into();
        }
        let bar = container(
            row![
                brand,
                space().width(Length::Fill),
                {
                    let mut navs = row![
                        nav(icons::Glyph::Bookmark, "Presets", Dialog::Presets),
                        nav(icons::Glyph::Speaker, "Windows", Dialog::Windows),
                        nav(icons::Glyph::Sliders, "Einstellungen", Dialog::Settings),
                    ]
                    .spacing(6);
                    if self.prefs.soundboard {
                        navs = navs.push(nav(icons::Glyph::Note, "Soundboard", Dialog::Soundboard));
                    }
                    navs
                },
                space().width(16),
                if dialog {
                    space().width(0).into()
                } else {
                    toggle(
                        icons::Glyph::Mini,
                        false,
                        "Kompaktmodus",
                        Message::ToggleMini,
                    )
                },
                if dialog {
                    space().width(0).into()
                } else {
                    toggle(
                        icons::Glyph::Pin,
                        self.pinned,
                        if self.pinned {
                            "Nicht mehr im Vordergrund halten"
                        } else {
                            "Immer im Vordergrund"
                        },
                        Message::TogglePin,
                    )
                },
                win(
                    icons::Glyph::WinMin,
                    false,
                    if dialog {
                        Message::DialogMin
                    } else {
                        Message::Minimize
                    }
                ),
                win(
                    if (dialog && self.max_dialog) || (!dialog && self.max_main) {
                        icons::Glyph::WinRestore
                    } else {
                        icons::Glyph::WinMax
                    },
                    false,
                    if dialog {
                        Message::DialogMax
                    } else {
                        Message::ToggleMax
                    }
                ),
                win(
                    icons::Glyph::WinClose,
                    true,
                    if dialog {
                        Message::Open(None)
                    } else {
                        Message::CloseRequested
                    }
                ),
            ]
            .spacing(12)
            .align_y(Vertical::Center),
        )
        .padding(iced::Padding::default().left(12))
        .height(if compact { 36 } else { 48 })
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(panel())),
            border: Border {
                color: border(),
                width: 1.0,
                ..Border::default()
            },
            ..container::Style::default()
        });
        iced::widget::mouse_area(bar)
            .on_press(if dialog {
                Message::DialogDrag
            } else {
                Message::Drag
            })
            .on_double_click(if dialog {
                Message::DialogMax
            } else {
                Message::ToggleMax
            })
            .into()
    }

    // --- desk ------------------------------------------------------------

    /// The name of a strip; with the head options on, with its symbol above
    /// and the level of the last seconds below.
    pub(crate) fn strip_name<'a>(&self, s: &'a Strip, i: usize) -> Element<'a, Message> {
        let mut col = column![].spacing(4).width(Length::Fill);
        let full = !self.is_mini();
        let symbol = self.mark(&s.device).and_then(|m| icons::symbol(&m.symbol));
        // An own symbol shows even when the heads have none.
        let with_icon = full && (self.prefs.strip_head || symbol.is_some());
        let cross_up = with_icon && s.program;
        let named = !self.prefs.hide_name;
        if with_icon {
            let color = self.head_tint(&s.device).unwrap_or_else(accent_light);
            let icon = Canvas::new(icons::Icon {
                glyph: symbol.unwrap_or_else(|| icons::glyph_for(&s.label, s.program)),
                color,
                on: false,
            })
            .width(Length::Fill)
            .height(22);
            col = col.push(if cross_up {
                // A program's close button sits in the top right corner,
                // next to the symbol.
                Element::from(iced::widget::stack![
                    icon,
                    container(Self::close_button(i))
                        .width(Length::Fill)
                        .align_x(Horizontal::Right)
                ])
            } else {
                Element::from(icon)
            });
        }
        if s.program && !cross_up {
            // Without the symbol it sits next to the name.
            let name: Element<'_, Message> = if named {
                Self::name_label(&s.label)
            } else {
                space().width(Length::Fill).into()
            };
            col = col.push(
                row![name, Self::close_button(i)]
                    .spacing(4)
                    .align_y(Vertical::Center),
            );
        } else if named {
            col = col.push(Self::name_label(&s.label));
        }
        if self.prefs.strip_history && full {
            col = col.push(
                Canvas::new(widgets::Sparkline {
                    points: s.hist.clone(),
                    color: self.head_tint(&s.device).unwrap_or_else(signal),
                    span: HIST_LEN,
                })
                .width(Length::Fill)
                .height(30),
            );
        }
        if i == SAMPLE || self.is_mini() {
            return col.into();
        }
        // Dragging the head moves the strip.
        iced::widget::mouse_area(col)
            .on_press(Message::DragStart(i))
            .on_right_press(Message::Open(Some(Dialog::Fx(i))))
            .into()
    }

    pub(crate) fn close_button(i: usize) -> Element<'static, Message> {
        dialogs::tip(
            button(Self::close_glyph(2.0))
                .width(22)
                .height(22)
                .padding(0)
                .on_press(Message::Edit(Edit::Dismiss(i)))
                .style(key(Look::Secondary)),
            "Programm entfernen",
        )
    }

    /// The ✕ of a close button, drawn so it is centred in any font; `lift`
    /// moves it up by that many pixels.
    pub(crate) fn close_glyph(lift: f32) -> Element<'static, Message> {
        Canvas::new(widgets::Cross {
            color: text_color(),
            lift,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    pub(crate) fn name_label(text_: &str) -> Element<'static, Message> {
        container(
            text(text_.to_uppercase())
                .size(12)
                .color(text_color())
                .font(BOLD)
                // A long name is cut off, not drawn over the close button.
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .clip(true)
        .width(Length::Fill)
        .padding([3, 4])
        .align_x(Horizontal::Center)
        .style(|_| container::Style {
            background: Some(Background::Color(panel_2())),
            border: Border {
                radius: corner(3.0).into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
    }

    /// The device line under an output's name. A press on it releases the
    /// output for another device, or opens it again.
    /// The device name under an output: close to the normal text, so it
    /// stays readable in every design.
    pub(crate) fn note_color() -> Color {
        mix(muted_color(), text_color(), 0.7)
    }

    pub(crate) fn note(o: usize, text_: &str, on: bool) -> Element<'static, Message> {
        iced::widget::mouse_area(
            container(
                text(text_.to_string())
                    .size(11)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .color(if on { signal() } else { Self::note_color() }),
            )
            .width(Length::Fill)
            .height(14)
            .align_x(Horizontal::Center)
            .clip(true),
        )
        .on_press(Message::ToggleRelease(o))
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
    }

    /// The LCD colour as "#rrggbb"; the signal colour when none is chosen.
    pub(crate) fn lcd_hex(&self) -> String {
        if self.prefs.lcd_color.is_empty() {
            self.signal()
        } else {
            self.prefs.lcd_color.clone()
        }
    }

    /// The level under a fader. The network strip (`remote`) has pause / play
    /// for the sending computer next to it; the line is as high on every
    /// strip, so the faders stay level.
    pub(crate) fn value_line(
        &self,
        db: f32,
        muted: bool,
        remote: bool,
        narrow: bool,
        live: bool,
    ) -> Element<'static, Message> {
        let value = (!self.is_mini() && !self.prefs.hide_readout)
            .then(|| self.readout(db, muted, remote && narrow));
        let play = (remote && !self.is_mini()).then(|| {
            let icon = Canvas::new(icons::Icon {
                glyph: icons::Glyph::PlayPause,
                color: if text_color().r > 0.5 {
                    accent_light()
                } else {
                    accent()
                },
                on: false,
            })
            .width(20)
            .height(20);
            dialogs::tip(
                button(container(icon).center(Length::Fill))
                    .width(38)
                    .height(30)
                    .padding(0)
                    .on_press_maybe(live.then_some(Message::NetPlayPause))
                    .style(key(Look::Secondary)),
                "Pause / Weiter",
            )
        });
        if value.is_none() && play.is_none() {
            return space().height(0).into();
        }
        let line = row![].extend(value).extend(play);
        container(line.spacing(6).align_y(Vertical::Center))
            .height(32)
            .center_x(Length::Fill)
            .align_y(Vertical::Center)
            .into()
    }

    pub(crate) fn readout(&self, db: f32, muted: bool, compact: bool) -> Element<'static, Message> {
        let value = text(if db <= scale::OFF {
            "−∞ dB".to_string()
        } else {
            format!("{} dB", scale::format(db))
        })
        .font(Font {
            weight: iced::font::Weight::Bold,
            ..MONO
        })
        .size(13);
        if !self.prefs.readout_display {
            // On the light design the darker accent reads better.
            let on = if text_color().r > 0.5 {
                accent_light()
            } else {
                accent()
            };
            return value.color(if muted { muted_color() } else { on }).into();
        }
        let width = if compact { 66 } else { 88 };
        match self.prefs.readout_style {
            // A pill in the accent colour.
            1 => {
                let tone = if muted { muted_color() } else { accent_light() };
                return container(value.color(tone).center())
                    .width(width)
                    .padding([4, 0])
                    .center_x(width)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color { a: 0.18, ..tone })),
                        border: Border {
                            radius: corner(11.0).into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    })
                    .into();
            }
            // Large, readable from across the room.
            2 => {
                return value
                    .size(if compact { 16 } else { 22 })
                    .color(if muted { muted_color() } else { text_color() })
                    .into();
            }
            // The number with a bar that shows where the fader stands.
            3 => {
                let share = (scale::to_pos(db).clamp(0.0, 1.0) * 100.0).round() as u16;
                let bar = |part: u16, color: Color| {
                    container(space().height(0))
                        .width(Length::FillPortion(part.max(1)))
                        .height(4)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(color)),
                            ..container::Style::default()
                        })
                };
                let tone = if muted { muted_color() } else { accent() };
                return column![
                    value.color(muted_color()),
                    row![bar(share, tone), bar(100 - share, panel_2())].width(width),
                ]
                .spacing(3)
                .align_x(Horizontal::Center)
                .into();
            }
            _ => {}
        }
        // The value in a small recessed display, like the window on a cap.
        let lcd = (!self.prefs.lcd_color.is_empty()).then(|| style::hex(&self.prefs.lcd_color));
        container(
            value
                .color(if muted {
                    muted_color()
                } else if let Some(c) = lcd {
                    c
                } else {
                    signal()
                })
                .center(),
        )
        .width(width)
        .padding([4, 0])
        .center_x(width)
        .style(move |_| container::Style {
            background: Some(Background::Color(match lcd {
                Some(c) => style::mix(c, Color::BLACK, 0.9),
                None => rgb(11, 12, 14),
            })),
            border: Border {
                color: rgb(44, 47, 51),
                width: 1.0,
                radius: corner(5.0).into(),
            },
            ..container::Style::default()
        })
        .into()
    }

    /// The switchable building blocks of the faders.
    pub(crate) fn parts(&self) -> fader::Parts {
        // Paper is drawn like ink on paper: flat square caps, thin tracks and
        // one meter colour, unless the user has chosen otherwise.
        let ink = self.prefs.mode == "paper";
        fader::Parts {
            segments: self.prefs.meter_segments || self.prefs.meter_look == 2,
            peak: !self.prefs.peak_off,
            square_cap: self.prefs.cap_square || ink,
            scale: !self.prefs.scale_off,
            one_color: ink,
            cap_value: !self.prefs.cap_value_off,
            thin_track: ink,
            grip_cap: self.prefs.grip_cap,
            cap_style: self.prefs.cap_style,
            meter_line: self.prefs.meter_line,
            meter_look: u8::from(self.prefs.meter_look == 1),
        }
    }

    pub(crate) fn mark(&self, id: &str) -> Option<&shell::StripMark> {
        self.prefs.strip_marks.get(id)
    }

    /// Changes the own colour or symbol of a strip; nothing left drops it.
    pub(crate) fn set_mark(&mut self, id: String, change: impl FnOnce(&mut shell::StripMark)) {
        self.set_look(|p| {
            let mark = p.strip_marks.entry(id.clone()).or_default();
            change(mark);
            if *mark == shell::StripMark::default() {
                p.strip_marks.remove(&id);
            }
        });
    }

    fn mark_color(&self, id: &str) -> Option<Color> {
        let c = &self.mark(id)?.color;
        (!c.is_empty()).then(|| style::hex(c))
    }

    /// The colour of a strip when strips are coloured: stable per input.
    pub(crate) fn tint_of(&self, id: &str) -> Option<Color> {
        if let Some(c) = self.mark_color(id) {
            Some(c)
        } else if self.prefs.strip_colors {
            Some(Self::palette_color(id))
        } else {
            style::part(style::Part::Bar)
        }
    }

    /// What an element looks like without an own colour, as "#rrggbb".
    pub(crate) fn part_default(&self, x: style::Part) -> String {
        match x {
            style::Part::Bar | style::Part::Cap | style::Part::Knob => self.accent(),
            style::Part::Meter => self.signal(),
            style::Part::Head => "#4da3ff".into(),
        }
    }

    /// The colour of the band and symbol in a strip head.
    pub(crate) fn head_tint(&self, id: &str) -> Option<Color> {
        if let Some(c) = self.mark_color(id) {
            return Some(c);
        }
        (self.prefs.strip_colors || self.prefs.strip_head)
            .then(|| style::part(style::Part::Head).unwrap_or_else(|| Self::palette_color(id)))
    }

    pub(crate) fn palette_color(id: &str) -> Color {
        const COLORS: [&str; 8] = [
            "#4da3ff", "#ff5a5f", "#b57bff", "#2ec4b6", "#f2c94c", "#ff8fb1", "#7bd88f", "#ff9f43",
        ];
        let h = id
            .bytes()
            .fold(5381_u32, |h, b| h.wrapping_mul(33) ^ u32::from(b));
        hex(COLORS[h as usize % COLORS.len()])
    }

    /// Lit keycap: an LED strip on top glows red when muted.
    /// A symbol in the middle of a small key.
    pub(crate) fn key_icon(glyph: icons::Glyph, look: Look) -> Element<'static, Message> {
        // Plain keys carry their symbol in the accent colour; on a coloured
        // key (muted, echo on) it has that key's text colour.
        let color = match look {
            Look::Secondary if text_color().r > 0.5 => accent_light(),
            Look::Secondary => accent(),
            _ => look_text(look),
        };
        let icon = Canvas::new(icons::Icon {
            glyph,
            color,
            on: false,
        })
        .width(20)
        .height(20);
        container(icon)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    }

    pub(crate) fn mute_button(
        on: bool,
        msg: Message,
        label: &'static str,
    ) -> Element<'static, Message> {
        let key = button(
            text(label)
                .size(12)
                .font(BOLD)
                .color(look_text(if on { Look::Danger } else { Look::Secondary }))
                .center(),
        )
        .width(72)
        .height(32)
        .padding(iced::Padding::default().top(6))
        .on_press(msg)
        .style(mute_style(on));
        let led =
            container(
                container(space())
                    .width(16)
                    .height(3)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if on {
                            rgb(255, 210, 207)
                        } else {
                            rgb(21, 23, 26)
                        })),
                        border: Border {
                            radius: corner(2.0).into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
            )
            .center_x(72)
            .padding([4, 0]);
        stack![key, led].into()
    }

    /// One strip in its card: A1-A3, name, note, fader, readout, mute, effects.
    pub(crate) fn card<'a>(
        &self,
        content: Element<'a, Message>,
        width: f32,
        active: bool,
    ) -> Element<'a, Message> {
        self.card_tint(content, width, active, None)
    }

    /// A strip card; with a tint it gets a band of that colour on top.
    pub(crate) fn card_tint<'a>(
        &self,
        content: Element<'a, Message>,
        width: f32,
        active: bool,
        tint: Option<Color>,
    ) -> Element<'a, Message> {
        let content = match tint {
            Some(t) => column![
                container(space().height(0))
                    .width(Length::Fill)
                    .height(3)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(t)),
                        border: Border {
                            radius: corner(2.0).into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
                container(content).height(Length::Fill),
            ]
            .spacing(7)
            .into(),
            None => content,
        };
        let card = container(content)
            .padding(self.card_pad())
            .width(width)
            .height(Length::Fill)
            .align_x(Horizontal::Center)
            .style(move |_| container::Style {
                // Strips are raised panels: a little lighter, with a shadow.
                background: Some(Background::Color(mix(panel(), Color::WHITE, 0.045))),
                border: Border {
                    // A strip with signal gets a faint signal-coloured edge.
                    color: if active {
                        mix(hairline(), signal(), 0.55)
                    } else {
                        hairline()
                    },
                    width: 1.0,
                    radius: corner(8.0).into(),
                },
                ..container::Style::default()
            });
        // The shadow is a dark plate peeking out below: a real shadow gets
        // painted over the strip by the software renderer.
        container(card)
            .padding(iced::Padding::default().bottom(2))
            .width(width)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color {
                    a: 0.55,
                    ..Color::BLACK
                })),
                border: Border {
                    radius: corner(8.0).into(),
                    ..Border::default()
                },
                ..container::Style::default()
            })
            .into()
    }

    pub(crate) fn chips(
        routes: &[bool],
        names: &[String],
        strip: Option<usize>,
        narrow: bool,
    ) -> Element<'static, Message> {
        let chips = row((0..routes.len()).map(|o| {
            let on = routes[o];
            let b = button(
                text(format!("A{}", if o == SAMPLE { 1 } else { o + 1 }))
                    .size(11)
                    .font(BOLD)
                    .color(if on { on_accent() } else { muted_color() })
                    .center(),
            )
            .width(if narrow { 22.0 } else { 34.0 })
            .height(22)
            .padding(0)
            .style(key(if on { Look::Primary } else { Look::Secondary }));
            match strip {
                Some(i) => dialogs::tip(
                    b.on_press(Message::Route(i, o)),
                    match names.get(o) {
                        Some(name) => format!("{} {name}", i18n::tr("Ausgeben auf")),
                        None => i18n::tr("Ausgeben auf").to_string(),
                    },
                ),
                None => b.into(),
            }
        }))
        .spacing(if narrow { 3 } else { 4 });
        container(chips).center_x(Length::Fill).into()
    }

    pub(crate) fn strip(&self, i: usize) -> Element<'_, Message> {
        self.strip_view(&self.strips[i], i)
    }

    /// A strip; `i` is its index, or [`SAMPLE`] in the design preview.
    pub(crate) fn strip_view<'a>(&'a self, s: &'a Strip, i: usize) -> Element<'a, Message> {
        let narrow = s.program || self.slim();
        let fader = Canvas::new(Fader {
            cache: &s.cache,
            db: s.db,
            pos: s.pos,
            muted: s.muted,
            level: s.shown,
            peak: s.peak,
            kind: Kind::Input(i),
            parts: self.parts(),
            tint: self.tint_of(&s.device),
            post_fader: false,
            narrow,
            labels: !self.is_mini(),
        })
        .width(if self.is_mini() {
            78.0
        } else if narrow {
            104.0
        } else {
            STRIP_W
        })
        .height(Length::Fill);
        let small = |label: &'static str, msg: Message, w: f32| {
            button(text(label).size(12).color(text_color()).center())
                .width(w)
                .height(24)
                .padding(0)
                .on_press(msg)
                .style(key(Look::Secondary))
        };
        let foot: Element<'_, Message> = if self.is_mini() || self.prefs.hide_fx {
            space().height(0).into()
        } else {
            small("Effekte", Message::Open(Some(Dialog::Fx(i))), 72.0).into()
        };
        // An echo switch of its own under the effects button.
        let foot: Element<'_, Message> = if self.prefs.echo_button && !self.is_mini() {
            let on = self.fx.get(i).is_some_and(|f| f.echo);
            let look = if on { Look::Primary } else { Look::Secondary };
            let echo = dialogs::tip(
                button(text("Echo").size(12).color(look_text(look)).center())
                    .width(72)
                    .height(24)
                    .padding(0)
                    .on_press(Message::Edit(Edit::Echo(i, !on)))
                    .style(key(look)),
                if on {
                    "Echo ausschalten"
                } else {
                    "Echo einschalten"
                },
            );
            column![foot, echo]
                .spacing(6)
                .align_x(Horizontal::Center)
                .into()
        } else {
            foot
        };
        // The network input's strip also pauses and resumes the sender.
        // The preview shows the key too, so its look can be judged there.
        let remote = faderust_core::net::is_input(&s.device)
            && (i == SAMPLE || !self.prefs.net_paired.is_empty());
        // Mute, effects and echo in one row when the block is on.
        let bottom: Element<'_, Message> = if self.prefs.button_row && !self.is_mini() {
            let cell = |glyph: icons::Glyph,
                        msg: Message,
                        look: Look,
                        hint: &'static str|
             -> Element<'_, Message> {
                dialogs::tip(
                    button(Self::key_icon(glyph, look))
                        .width(Length::Fill)
                        .height(28)
                        .padding(0)
                        .on_press(msg)
                        .style(key(look)),
                    hint,
                )
            };
            let mute = button(Self::key_icon(
                icons::Glyph::Mute,
                if s.muted {
                    Look::Danger
                } else {
                    Look::Secondary
                },
            ))
            .width(Length::Fill)
            .height(28)
            .padding(0)
            .on_press(Message::Mute(i))
            .style(mute_style(s.muted));
            let mut r = row![].spacing(3).align_y(Vertical::Center);
            if !self.prefs.hide_mute {
                r = r.push(dialogs::tip(mute, "Stumm"));
            }
            if !self.prefs.hide_fx {
                r = r.push(cell(
                    icons::Glyph::Sliders,
                    Message::Open(Some(Dialog::Fx(i))),
                    Look::Secondary,
                    "Effekte",
                ));
            }
            if self.prefs.echo_button {
                let on = self.fx.get(i).is_some_and(|f| f.echo);
                r = r.push(cell(
                    icons::Glyph::Echo,
                    Message::Edit(Edit::Echo(i, !on)),
                    if on { Look::Primary } else { Look::Secondary },
                    if on {
                        "Echo ausschalten"
                    } else {
                        "Echo einschalten"
                    },
                ));
            }
            r.into()
        } else {
            let mute: Element<'_, Message> = if self.prefs.hide_mute {
                space().height(0).into()
            } else {
                Self::mute_button(s.muted, Message::Mute(i), "MUTE")
            };
            column![mute, foot]
                .spacing(8)
                .align_x(Horizontal::Center)
                .into()
        };
        let top: Element<'_, Message> = if self.prefs.hide_chips {
            space().height(0).into()
        } else {
            Self::chips(
                &s.routes,
                &self
                    .outs
                    .iter()
                    .map(|m| m.label.clone())
                    .collect::<Vec<_>>(),
                Some(i),
                narrow,
            )
        };
        let edge_off = if s.program {
            self.prefs.program_edge_off
        } else {
            self.prefs.device_edge_off
        };
        let card = self.card_tint(
            column![
                self.pick(i, DesignGroup::Strips, self.strip_name(s, i)),
                self.pick(i, DesignGroup::Buttons, top),
                self.pick_fader(i, narrow, fader),
                self.pick(
                    i,
                    DesignGroup::Fader,
                    self.value_line(s.db, s.muted, remote, narrow, i != SAMPLE)
                ),
                self.pick(i, DesignGroup::Buttons, bottom),
            ]
            .spacing(8)
            .align_x(Horizontal::Center)
            .into(),
            if self.is_mini() {
                124.0
            } else if narrow {
                126.0
            } else {
                156.0
            },
            !edge_off && !s.muted && s.shown > -60.0,
            self.head_tint(&s.device),
        );
        // While another strip is dragged, entering this one takes its place.
        if i == SAMPLE || self.is_mini() {
            return card;
        }
        iced::widget::mouse_area(card)
            .on_enter(Message::DragOver(i))
            .into()
    }

    /// In the design preview a click on a part opens its options.
    pub(crate) fn pick<'a>(
        &self,
        i: usize,
        group: DesignGroup,
        part: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let part = part.into();
        // A part that is switched off gets no frame: it would stretch over
        // the free room.
        if i != SAMPLE || part.as_widget().size().height == Length::Fixed(0.0) {
            return part;
        }
        iced::widget::stack![part, self.pick_area(group)].into()
    }

    /// The same for the fader canvas, where the meter lies right of the track.
    pub(crate) fn pick_fader<'a>(
        &self,
        i: usize,
        narrow: bool,
        canvas: impl Into<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let canvas = canvas.into();
        if i != SAMPLE {
            return canvas;
        }
        let track = if narrow { 82.0 } else { 107.0 };
        iced::widget::stack![
            canvas,
            row![
                container(self.pick_area(DesignGroup::Fader)).width(track),
                self.pick_area(DesignGroup::Meter),
            ]
            .height(Length::Fill)
        ]
        .into()
    }

    /// An invisible button over a part; framed while its group is open.
    pub(crate) fn pick_area(&self, group: DesignGroup) -> Element<'static, Message> {
        let open = self.design_group == Some(group);
        let frame = container(space().width(Length::Fill).height(Length::Fill)).style(move |_| {
            container::Style {
                border: Border {
                    color: if open { accent() } else { Color::TRANSPARENT },
                    width: 1.5,
                    radius: corner(5.0).into(),
                },
                ..container::Style::default()
            }
        });
        iced::widget::mouse_area(frame)
            .on_press(Message::Edit(Edit::DesignGroup(Some(group))))
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    }

    /// A sample strip with the current look, for
    /// the design dialog: each switch shows its effect right there.
    pub fn preview(&self) -> Element<'_, Message> {
        let (out, dev, prog) = (&self.sample.0, &self.sample.1, &self.sample.2);
        row![
            self.master_view(out, SAMPLE),
            self.strip_view(dev, SAMPLE),
            self.strip_view(prog, SAMPLE),
        ]
        .spacing(10)
        .height(Length::Fixed(540.0))
        .into()
    }

    pub(crate) fn master(&self, o: usize) -> Element<'_, Message> {
        self.master_view(&self.outs[o], o)
    }

    /// An output strip; `o` is its index, or [`SAMPLE`] in the design preview.
    pub(crate) fn master_view<'a>(&'a self, m: &'a Out, o: usize) -> Element<'a, Message> {
        let fader = Canvas::new(Fader {
            cache: &m.cache,
            db: m.db,
            pos: m.pos,
            muted: m.muted,
            level: m.shown,
            peak: m.peak,
            kind: Kind::Master(o),
            parts: self.parts(),
            tint: None,
            post_fader: true,
            narrow: self.slim(),
            labels: !self.is_mini(),
        })
        .width(if self.is_mini() {
            78.0
        } else if self.slim() {
            104.0
        } else {
            STRIP_W
        })
        .height(Length::Fill);
        let chip = container(
            text(format!("A{}", if o == SAMPLE { 1 } else { o + 1 }))
                .size(11)
                .font(BOLD)
                .color(on_accent())
                .center(),
        )
        .width(34)
        .height(22)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .style(|_| container::Style {
            background: Some(Background::Color(accent())),
            border: Border {
                radius: corner(3.0).into(),
                ..Border::default()
            },
            ..container::Style::default()
        });
        let close: Element<'_, Message> = dialogs::tip(
            button(Self::close_glyph(0.0))
                .width(22)
                .height(22)
                .padding(0)
                .on_press(Message::Edit(Edit::HideOut(o, true)))
                .style(key(Look::Secondary)),
            "Ausgang ausblenden",
        );
        // A narrow strip has no room for the close button next to the name:
        // it moves to the right of the A button.
        let (beside_name, beside_chip) = if self.slim() {
            (None, Some(close))
        } else {
            (Some(close), None)
        };
        // The A button stays under the name.
        let chip: Element<'_, Message> = if self.prefs.hide_chips {
            space().height(0).into()
        } else {
            chip.into()
        };
        let mut tag: Element<'_, Message> = container(chip).center_x(Length::Fill).into();
        if let Some(close) = beside_chip {
            tag = iced::widget::stack![
                container(tag)
                    .width(Length::Fill)
                    .height(22)
                    .align_y(Vertical::Center),
                container(close)
                    .width(Length::Fill)
                    .align_x(Horizontal::Right)
            ]
            .into();
        }
        let head = row![if self.prefs.hide_name {
            Element::from(space().width(Length::Fill))
        } else {
            Self::name_label(&m.label)
        }]
        .extend(beside_name)
        .spacing(4)
        .align_y(Vertical::Center)
        .width(Length::Fill);
        self.card(
            column![
                self.pick(o, DesignGroup::Strips, head),
                // Only the mini window has no room for the device name.
                if self.is_mini() {
                    Element::from(space().height(0))
                } else {
                    Self::note(o, &m.note, m.note_on)
                },
                tag,
                self.pick_fader(o, self.slim(), fader),
                self.pick(
                    o,
                    DesignGroup::Fader,
                    self.value_line(m.db, m.muted, false, self.slim(), false)
                ),
                self.pick(
                    o,
                    DesignGroup::Buttons,
                    if self.prefs.hide_mute {
                        Element::from(space().height(0))
                    } else if self.prefs.button_row && !self.is_mini() {
                        // Same height as the one-row keys of the strips.
                        Element::from(
                            button(Self::key_icon(
                                icons::Glyph::Mute,
                                if m.muted {
                                    Look::Danger
                                } else {
                                    Look::Secondary
                                },
                            ))
                            .width(Length::Fill)
                            .height(28)
                            .padding(0)
                            .on_press(Message::MasterMute(o))
                            .style(mute_style(m.muted)),
                        )
                    } else {
                        column![
                            Self::mute_button(m.muted, Message::MasterMute(o), "MUTE"),
                            space().height(if self.is_mini() { 0 } else { 24 }),
                        ]
                        .spacing(8)
                        .align_x(Horizontal::Center)
                        .into()
                    }
                ),
            ]
            .spacing(8)
            .align_x(Horizontal::Center)
            .into(),
            if self.is_mini() {
                124.0
            } else if self.slim() {
                126.0
            } else {
                156.0
            },
            !self.prefs.output_edge_off && !m.muted && m.shown > -60.0,
        )
    }

    pub(crate) fn heading(
        label: &'static str,
        extra: Option<Element<'static, Message>>,
        compact: bool,
    ) -> Element<'static, Message> {
        let slim = compact && extra.is_none();
        let mut r = row![].spacing(12).align_y(Vertical::Center);
        if !compact {
            r = r.push(text(label).size(12).font(BOLD).color(Self::note_color()));
        }
        if let Some(e) = extra {
            r = r.push(e);
        }
        container(r)
            .height(if slim { 4 } else { 18 })
            .align_y(Vertical::Center)
            .into()
    }

    pub(crate) fn section<'a>(
        head: Element<'a, Message>,
        cards: Vec<Element<'a, Message>>,
        fill: bool,
        gap: f32,
    ) -> Element<'a, Message> {
        let pad = 10.0;
        let bar = 8.0;
        let strips = row(cards).spacing(gap).height(Length::Fill);
        let strips: Element<'a, Message> = if fill {
            // The last group takes the rest of the window and scrolls sideways,
            // so its frame always ends at the window edge.
            iced::widget::scrollable(
                container(strips).padding(iced::Padding::default().bottom(pad)),
            )
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::new()
                    .width(bar)
                    .scroller_width(bar)
                    .margin(2),
            ))
            .style(style::scroll_style)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            // Same bottom gap as the scrolling group, so all frames end together.
            container(strips)
                .padding(iced::Padding::default().bottom(pad))
                .height(Length::Fill)
                .into()
        };
        container(column![head, strips].spacing(4).height(Length::Fill))
            .padding(iced::Padding::from([8, 10]).top(3))
            .width(if fill { Length::Fill } else { Length::Shrink })
            .height(Length::Fill)
            .into()
    }

    /// Thin vertical rule between the groups.
    pub(crate) fn divider<'a>() -> Element<'a, Message> {
        container(space())
            .width(2)
            .height(Length::Fill)
            .padding([6, 0])
            .style(|_| container::Style {
                // In the design colour.
                background: Some(Background::Color(mix(panel(), accent(), 0.6))),
                ..container::Style::default()
            })
            .into()
    }
}
