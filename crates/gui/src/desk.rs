//! The desk and the matrix.

use super::*;
use iced::widget::column;

impl App {
    pub(crate) fn desk(&self) -> Element<'_, Message> {
        let link = |label: String, msg: Message| -> Element<'static, Message> {
            button(text(label).size(12).color(accent_light()))
                .padding([2, 8])
                .on_press(msg)
                .style(|_, status| button::Style {
                    background: None,
                    text_color: accent_light(),
                    border: Border {
                        color: if matches!(status, button::Status::Hovered) {
                            accent()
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
        let plus = |label: &'static str, msg: Message| -> Element<'static, Message> {
            button(text(label).size(11).font(BOLD).color(accent_light()))
                .padding([1, 10])
                .on_press(msg)
                .style(key(Look::Secondary))
                .into()
        };
        let hidden_outs = self.outs.iter().filter(|o| o.hidden).count();
        let back = (hidden_outs > 0).then(|| {
            link(
                format!("{hidden_outs} {}", i18n::tr("ausgeblendet")),
                Message::Edit(Edit::HideOut(0, false)),
            )
        });
        let out_extra: Option<Element<'static, Message>> = if self.tight() {
            back
        } else {
            let add = plus("+ Ausgang", Message::AddEntry(true));
            Some(match back {
                Some(back) => row![back, add].spacing(6).align_y(Vertical::Center).into(),
                None => add,
            })
        };
        let outputs = Self::section(
            Self::heading("AUSGÄNGE", out_extra, self.tight()),
            (0..self.outs.len())
                .filter(|&o| !self.outs[o].hidden)
                .map(|o| self.master(o))
                .collect(),
            false,
            self.prefs.gap(),
        );
        let devices = Self::section(
            Self::heading(
                "GERÄTE",
                (!self.tight()).then(|| plus("+ Eingang", Message::AddEntry(false))),
                self.tight(),
            ),
            self.ordered(false)
                .into_iter()
                .map(|i| self.strip(i))
                .collect(),
            false,
            self.prefs.gap(),
        );
        let silent = self.strips.iter().filter(|s| s.program && s.hidden).count();
        // "+ Programm" opens the programs window; silent programs that left
        // the desk come back with their own small button.
        let add = plus("+ Programm", Message::Open(Some(Dialog::Apps)));
        let extra: Element<'_, Message> = if silent > 0 {
            row![
                button(
                    text(format!("{silent} {}", i18n::tr("still")))
                        .size(11)
                        .color(muted_color())
                )
                .padding([1, 8])
                .on_press(Message::Edit(Edit::ShowSilent))
                .style(key(Look::Secondary)),
                add,
            ]
            .spacing(6)
            .align_y(Vertical::Center)
            .into()
        } else {
            add
        };
        let mut shown: Vec<Element<'_, Message>> = self
            .ordered(true)
            .into_iter()
            .map(|i| self.strip(i))
            .collect();
        if shown.is_empty() && silent == 0 && !self.tight() {
            shown.push(
                container(
                    text("Noch keine Programme. Mit „+ Programm“ bekommt der Ton eines Programms einen eigenen Streifen. Dafür braucht es das Faderust Kabel (Einstellungen → Verbindungen).")
                        .size(13)
                        .color(muted_color()),
                )
                .width(330)
                .padding([12, 4])
                .into(),
            );
        }
        let programs = Self::section(
            Self::heading("PROGRAMME", Some(extra), self.tight()),
            shown,
            true,
            self.prefs.gap(),
        );
        row![outputs, Self::divider(), devices, Self::divider(), programs]
            .spacing(2)
            .height(Length::Fill)
            .into()
    }

    /// Puts strip `from` where strip `to` is (both in the same group); the
    /// order is saved when the drag ends.
    pub(crate) fn move_strip_to(&mut self, from: usize, to: usize) {
        let (Some(a), Some(b)) = (self.strips.get(from), self.strips.get(to)) else {
            return;
        };
        if from == to || a.program != b.program {
            return;
        }
        let mut group = self.ordered(a.program);
        let (Some(at), Some(target)) = (
            group.iter().position(|&x| x == from),
            group.iter().position(|&x| x == to),
        ) else {
            return;
        };
        let moved = group.remove(at);
        group.insert(target, moved);
        let mut order: Vec<String> = group
            .iter()
            .map(|&k| self.strips[k].device.clone())
            .collect();
        for d in &self.prefs.strip_order {
            if !order.contains(d) {
                order.push(d.clone());
            }
        }
        self.prefs.strip_order = order;
    }

    /// The strips of a group on the desk (devices or shown programs) in the
    /// order the user chose; new ones go to the end.
    pub(crate) fn ordered(&self, programs: bool) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.strips.len())
            .filter(|&i| self.strips[i].program == programs && !(programs && self.strips[i].hidden))
            .collect();
        let pos = |i: usize| {
            self.prefs
                .strip_order
                .iter()
                .position(|d| *d == self.strips[i].device)
                .unwrap_or(usize::MAX)
        };
        v.sort_by_key(|&i| pos(i));
        v
    }

    /// Thin level bar of the matrix, or nothing when the block is switched off.
    pub(crate) fn level_bar(
        &self,
        frac: f32,
        peak: f32,
        offset: f32,
        muted: bool,
    ) -> Element<'static, Message> {
        if self.prefs.matrix_meters_off {
            return space().height(0).into();
        }
        let peak =
            (!self.prefs.peak_off && peak > -60.0).then(|| fader::HMeter::frac_of(peak, offset));
        Canvas::new(fader::HMeter {
            frac,
            peak,
            muted,
            segments: self.prefs.meter_segments,
            one_color: self.prefs.one_color,
        })
        .width(Length::Fill)
        .height(6)
        .into()
    }

    /// Rail and handle of the horizontal faders in the matrix.
    pub(crate) fn h_slider(
        dim: bool,
    ) -> impl Fn(&Theme, iced::widget::slider::Status) -> iced::widget::slider::Style {
        move |_, status| {
            let hot = matches!(
                status,
                iced::widget::slider::Status::Hovered | iced::widget::slider::Status::Dragged
            );
            let tone = if dim { muted_color() } else { accent() };
            iced::widget::slider::Style {
                rail: iced::widget::slider::Rail {
                    backgrounds: (Background::Color(tone), Background::Color(well())),
                    width: 6.0,
                    border: Border {
                        color: border(),
                        width: 1.0,
                        radius: corner(3.0).into(),
                    },
                },
                handle: iced::widget::slider::Handle {
                    shape: iced::widget::slider::HandleShape::Rectangle {
                        width: 12,
                        border_radius: corner(3.0).into(),
                    },
                    background: Background::Color(if hot {
                        accent_light()
                    } else {
                        mix(panel_2(), text_color(), 0.55)
                    }),
                    border_width: 1.0,
                    border_color: border(),
                },
            }
        }
    }

    /// Small M key of the matrix; red while muted.
    pub(crate) fn m_key(on: bool, msg: Message) -> Element<'static, Message> {
        let look = if on { Look::Danger } else { Look::Secondary };
        dialogs::tip(
            button(Self::key_icon(icons::Glyph::Mute, look))
                .width(26)
                .height(24)
                .padding(0)
                .on_press(msg)
                .style(key(look)),
            "Stumm",
        )
    }

    /// Card of the matrix: rounded panel, optional signal edge.
    pub(crate) fn matrix_card<'a>(
        content: impl Into<Element<'a, Message>>,
        width: Length,
        edge: bool,
        height: Option<f32>,
    ) -> Element<'a, Message> {
        container(content)
            .width(width)
            .height(height.map_or(Length::Shrink, Length::Fixed))
            .align_y(Vertical::Center)
            .padding([8, 12])
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(panel())),
                border: Border {
                    color: if edge {
                        mix(hairline(), signal(), 0.55)
                    } else {
                        hairline()
                    },
                    width: 1.0,
                    radius: corner(10.0).into(),
                },
                ..container::Style::default()
            })
            .into()
    }

    /// Matrix: a column per output (its master as a card), a row per input, a fader in each cell.
    pub(crate) fn matrix(&self) -> Element<'_, Message> {
        const CELL: f32 = 270.0;
        const LABEL: f32 = 170.0;
        let add = button(text("+ Programm").size(12).font(BOLD).color(accent_light()))
            .padding([4, 12])
            .on_press(Message::Open(Some(Dialog::Apps)))
            .style(key(Look::Secondary));
        let add_cell = container(add).width(LABEL);
        let head = row![add_cell]
            .extend(self.outs.iter().enumerate().map(|(o, m)| {
                let chip = container(
                    text(format!("A{}", if o == SAMPLE { 1 } else { o + 1 }))
                        .size(11)
                        .font(BOLD)
                        .color(on_accent())
                        .center(),
                )
                .width(30)
                .height(20)
                .center_x(30)
                .center_y(20)
                .style(|_| container::Style {
                    background: Some(Background::Color(accent())),
                    border: Border {
                        radius: corner(3.0).into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                });
                let titles = column![
                    text(m.label.to_uppercase())
                        .size(12)
                        .font(BOLD)
                        .color(text_color()),
                    iced::widget::mouse_area(
                        text(m.note.clone())
                            .size(11)
                            .wrapping(iced::widget::text::Wrapping::None)
                            .color(if m.note_on {
                                signal()
                            } else {
                                Self::note_color()
                            }),
                    )
                    .on_press(Message::ToggleRelease(o))
                    .interaction(iced::mouse::Interaction::Pointer),
                ]
                .spacing(1);
                let master = iced::widget::slider(0.0..=1.0, scale::to_pos(m.db), move |p| {
                    Message::Master(o, scale::from_pos(p))
                })
                .step(0.002_f32)
                .width(Length::Fill)
                .style(Self::h_slider(m.muted));
                let card = column![
                    row![chip, titles].spacing(8).align_y(Vertical::Center),
                    self.level_bar(fader::HMeter::frac_of(m.shown, 0.0), m.peak, 0.0, m.muted),
                    master,
                    row![
                        text("MASTER").size(10).font(BOLD).color(muted_color()),
                        space().width(Length::Fill),
                        text(scale::format(m.db))
                            .font(MONO)
                            .size(13)
                            .color(if m.muted { muted_color() } else { text_color() }),
                        Self::m_key(m.muted, Message::MasterMute(o)),
                    ]
                    .spacing(8)
                    .align_y(Vertical::Center),
                ]
                .spacing(6);
                Self::matrix_card(
                    card,
                    Length::Fixed(CELL),
                    !self.prefs.output_edge_off && !m.muted && m.shown > -60.0,
                    None,
                )
            }))
            .spacing(12)
            .align_y(Vertical::Bottom);
        let mut rows = column![head].spacing(10);
        // Label and cells of a row are equally high; the level bar needs a little more.
        let row_h = if self.prefs.matrix_meters_off {
            52.0
        } else {
            64.0
        };
        for (i, s) in self.strips.iter().enumerate() {
            let name = button(
                column![
                    text(s.label.to_uppercase())
                        .size(12)
                        .font(BOLD)
                        .color(text_color()),
                    text(i18n::tr(if s.program { "Programm" } else { "Gerät" }))
                        .size(11)
                        .color(muted_color()),
                ]
                .spacing(1),
            )
            .width(Length::Fill)
            .padding(0)
            .on_press(Message::Open(Some(Dialog::Fx(i))))
            .style(|_, status| button::Style {
                background: None,
                text_color: if matches!(status, button::Status::Hovered) {
                    accent_light()
                } else {
                    text_color()
                },
                ..button::Style::default()
            });
            let edge_off = if s.program {
                self.prefs.program_edge_off
            } else {
                self.prefs.device_edge_off
            };
            let label = Self::matrix_card(
                column![
                    row![name, Self::m_key(s.muted, Message::Mute(i))]
                        .spacing(6)
                        .align_y(Vertical::Center),
                    self.level_bar(
                        fader::HMeter::frac_of(s.shown, s.db.max(scale::OFF)),
                        s.peak,
                        s.db.max(scale::OFF),
                        s.muted
                    ),
                ]
                .spacing(6),
                Length::Fixed(LABEL),
                !edge_off && !s.muted && s.shown > -60.0,
                Some(row_h),
            );
            let cells = (0..s.row.len()).map(|o| {
                let g = s.row[o];
                let dim = g.muted;
                let slider = iced::widget::slider(0.0..=1.0, scale::to_pos(g.db), move |p| {
                    Message::Cell(i, o, p)
                })
                .step(0.002_f32)
                .width(Length::Fill)
                .style(Self::h_slider(dim));
                Self::matrix_card(
                    row![
                        slider,
                        container(text(scale::format(g.db)).font(MONO).size(13).color(if dim {
                            muted_color()
                        } else {
                            text_color()
                        }))
                        .width(46)
                        .align_x(Horizontal::Right),
                        Self::m_key(dim, Message::Route(i, o)),
                    ]
                    .spacing(8)
                    .align_y(Vertical::Center),
                    Length::Fixed(CELL),
                    false,
                    Some(row_h),
                )
            });
            rows = rows.push(
                row![label]
                    .extend(cells)
                    .spacing(12)
                    .align_y(Vertical::Center),
            );
        }
        container(
            iced::widget::scrollable(container(rows).padding(4))
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(mix(bg(), panel(), 0.45))),
            border: Border {
                color: border(),
                width: 1.0,
                radius: corner(8.0).into(),
            },
            ..container::Style::default()
        })
        .into()
    }
}
