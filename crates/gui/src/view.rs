//! The windows as a whole, toasts and subscriptions.

use super::*;
use iced::widget::column;

impl App {
    /// The chosen size for the main and the settings window. The popup and
    /// the volume note are placed in screen pixels and stay as they are.
    pub(crate) fn scale_of(&self, id: window::Id) -> f32 {
        if Some(id) != self.win_id && Some(id) != self.dialog_win {
            return 1.0;
        }
        match self.prefs.ui_scale {
            0 => 1.0,
            percent => f32::from(percent.clamp(80, 150)) / 100.0,
        }
    }

    pub(crate) fn view_of(&self, id: window::Id) -> Element<'_, Message> {
        if self.popup_id == Some(id) {
            self.popup_view()
        } else if self.dialog_win == Some(id) {
            match self.dialog {
                Some(d) => {
                    dialogs::set_standalone(true);
                    let v = dialogs::view(self, d);
                    dialogs::set_standalone(false);
                    let page = container(column![
                        self.titlebar(true),
                        container(v)
                            .padding(10)
                            .width(Length::Fill)
                            .height(Length::Fill),
                    ])
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_| container::Style {
                        background: Some(Background::Color(bg())),
                        ..container::Style::default()
                    });
                    let framed = container(page)
                        .padding(1)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(|_| container::Style {
                            background: Some(Background::Color(frame_color())),
                            ..container::Style::default()
                        });
                    stack![framed, Self::grips(Message::DialogResize)].into()
                }
                None => space().into(),
            }
        } else {
            self.view()
        }
    }

    /// The tray popup: slim bar and the narrow desk, nothing of the main window.
    pub(crate) fn popup_view(&self) -> Element<'_, Message> {
        self.popup_draw.set(true);
        let body = self.desk();
        self.popup_draw.set(false);
        let slim = container(
            row![
                image(self.logo.clone())
                    .width(16)
                    .height(16)
                    .border_radius(2),
                space().width(Length::Fill),
                button(
                    Canvas::new(icons::Icon {
                        glyph: icons::Glyph::WinClose,
                        color: text_color(),
                        on: false,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
                )
                .width(34)
                .height(Length::Fill)
                .padding(0)
                .on_press(Message::ClosePopup)
                .style(|_, status| button::Style {
                    background: matches!(status, button::Status::Hovered)
                        .then(|| Background::Color(rgb(196, 43, 28))),
                    text_color: text_color(),
                    border: Border::default(),
                    ..button::Style::default()
                }),
            ]
            .align_y(Vertical::Center),
        )
        .padding(iced::Padding::default().left(6))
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
        let page = container(column![
            slim,
            container(body)
                .padding(10)
                .width(Length::Fill)
                .height(Length::Fill),
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(bg())),
            ..container::Style::default()
        });
        container(page)
            .padding(1)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(frame_color())),
                ..container::Style::default()
            })
            .into()
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        let body = match self.view {
            View::Desk => self.desk(),
            View::Matrix => self.matrix(),
        };
        let toast = self.toasts();
        let page = column![
            self.titlebar(false),
            container(body)
                .padding(10)
                .width(Length::Fill)
                .height(Length::Fill),
        ];
        let page = container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(bg())),
                ..container::Style::default()
            });
        let content: Element<'_, Message> = stack![page, toast].into();
        // A visible edge around the borderless window, with grips to resize it.
        let framed = container(content)
            .padding(1)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(frame_color())),
                ..container::Style::default()
            });
        stack![framed, Self::grips(Message::Resize)].into()
    }

    /// The messages: cards in the top right corner under the title bar, each
    /// with a stripe in the colour of its kind, a title, the text and a thin
    /// line that runs down with the time left.
    pub(crate) fn toasts(&self) -> Element<'_, Message> {
        if self.notice.is_empty() {
            return space().height(0).into();
        }
        let mut col = column![].spacing(10).width(Length::Shrink);
        // Newest on top.
        for t in self.notice.iter().rev() {
            let (tone, glyph, title) = match t.level {
                "error" => (danger(), "!", "Fehler"),
                "warn" => (amber(), "!", "Achtung"),
                _ => (accent(), "i", "Hinweis"),
            };
            let badge = container(text(glyph).size(13).font(BOLD).color(Color::WHITE).center())
                .width(24)
                .height(24)
                .center_x(24)
                .center_y(24)
                .style(move |_| container::Style {
                    background: Some(Background::Color(tone)),
                    border: Border {
                        radius: 12.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                });
            let close = button(text("×").size(16).color(muted_color()).center())
                .width(24)
                .height(24)
                .padding(0)
                .on_press(Message::DismissNotice(t.id))
                .style(|_, status| button::Style {
                    background: matches!(status, button::Status::Hovered)
                        .then(|| Background::Color(panel_2())),
                    text_color: muted_color(),
                    border: Border {
                        radius: 12.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                });
            let body = column![
                row![
                    text(i18n::tr(title)).size(13).font(BOLD).color(tone),
                    space().width(Length::Fill),
                    close
                ]
                .align_y(Vertical::Center),
                text(t.text.clone()).size(13).color(text_color()),
            ]
            .spacing(2)
            .width(Length::Fill);
            let line = iced::widget::progress_bar(0.0..=1.0, t.left())
                .girth(3)
                .style(move |_| iced::widget::progress_bar::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    bar: Background::Color(Color { a: 0.7, ..tone }),
                    border: Border::default(),
                });
            col = col.push(
                container(
                    column![
                        container(row![badge, body].spacing(12).align_y(Vertical::Top)).padding(
                            iced::Padding {
                                top: 12.0,
                                right: 10.0,
                                bottom: 10.0,
                                left: 14.0,
                            }
                        ),
                        line,
                    ]
                    .width(Length::Fill),
                )
                .width(380)
                .clip(true)
                .style(move |_| container::Style {
                    background: Some(Background::Color(panel())),
                    border: Border {
                        color: mix(border(), tone, 0.5),
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    shadow: Shadow {
                        color: Color {
                            a: 0.5,
                            ..Color::BLACK
                        },
                        offset: iced::Vector::new(0.0, 6.0),
                        blur_radius: 18.0,
                    },
                    ..container::Style::default()
                }),
            );
        }
        container(col)
            .padding(iced::Padding {
                top: 58.0,
                right: 16.0,
                bottom: 16.0,
                left: 16.0,
            })
            .align_right(Length::Fill)
            .align_top(Length::Fill)
            .into()
    }

    /// Invisible strips along the edges and corners that start a resize.
    pub(crate) fn grips(resize: fn(window::Direction) -> Message) -> Element<'static, Message> {
        use iced::window::Direction as D;
        let grip = |w: Length,
                    h: Length,
                    d: D,
                    cursor: iced::mouse::Interaction|
         -> Element<'static, Message> {
            iced::widget::mouse_area(space().width(w).height(h))
                .on_press(resize(d))
                .interaction(cursor)
                .into()
        };
        let (edge, corner) = (5.0, 12.0);
        let fill = Length::Fill;
        let top = container(grip(
            fill,
            edge.into(),
            D::North,
            iced::mouse::Interaction::ResizingVertically,
        ))
        .align_top(fill);
        let bottom = container(grip(
            fill,
            edge.into(),
            D::South,
            iced::mouse::Interaction::ResizingVertically,
        ))
        .align_bottom(fill);
        let left = container(grip(
            edge.into(),
            fill,
            D::West,
            iced::mouse::Interaction::ResizingHorizontally,
        ))
        .align_left(fill);
        let right = container(grip(
            edge.into(),
            fill,
            D::East,
            iced::mouse::Interaction::ResizingHorizontally,
        ))
        .align_right(fill);
        let corner_grip = |d: D, cursor| grip(corner.into(), corner.into(), d, cursor);
        let diag_down = iced::mouse::Interaction::ResizingDiagonallyDown;
        let diag_up = iced::mouse::Interaction::ResizingDiagonallyUp;
        stack![
            top,
            bottom,
            left,
            right,
            container(corner_grip(D::NorthWest, diag_down))
                .align_top(fill)
                .align_left(fill),
            container(corner_grip(D::NorthEast, diag_up))
                .align_top(fill)
                .align_right(fill),
            container(corner_grip(D::SouthWest, diag_up))
                .align_bottom(fill)
                .align_left(fill),
            container(corner_grip(D::SouthEast, diag_down))
                .align_bottom(fill)
                .align_right(fill),
        ]
        .into()
    }

    /// Whether every meter has fallen to the floor and nothing is eased.
    pub(crate) fn quiet(&self) -> bool {
        const FLOOR: f32 = -100.0;
        self.strips
            .iter()
            .all(|s| s.shown <= FLOOR && s.peak <= FLOOR && s.target <= FLOOR)
            && self
                .outs
                .iter()
                .all(|m| m.shown <= FLOOR && m.peak <= FLOOR && m.target <= FLOOR)
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        let moving = self.strips.iter().any(|s| gliding(s.pos, s.db))
            || self.outs.iter().any(|m| gliding(m.pos, m.db));
        let every = if shell::is_visible(&self.visible) || self.popup_id.is_some() {
            // Faster while a fader glides, so the movement is fluid.
            if moving {
                11
            } else if self.quiet() {
                // Nothing plays and nothing moves: redraw less often.
                66
            } else {
                33
            }
        } else {
            250
        };
        let poll = if hide_closed(self.hide_after) {
            iced::time::every(Duration::from_secs(3)).map(|_| Message::PollApps)
        } else {
            Subscription::none()
        };
        let auto = if self.auto_wants != (false, false) {
            iced::time::every(Duration::from_secs(3)).map(|_| Message::PollAuto)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            iced::time::every(Duration::from_millis(every)).map(Message::Frame),
            poll,
            auto,
            window::close_requests().map(Message::WindowClose),
            iced::event::listen_with(|event, _, id| match event {
                iced::Event::Window(window::Event::Resized(size)) => {
                    Some(Message::Resized(id, size))
                }
                iced::Event::Window(window::Event::Moved(p)) => Some(Message::Moved(id, p)),
                iced::Event::Window(window::Event::Rescaled(_)) => Some(Message::Rescaled(id)),
                iced::Event::Window(window::Event::Unfocused) => Some(Message::Unfocused(id)),
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                ))
                | iced::Event::Mouse(iced::mouse::Event::CursorLeft) => Some(Message::DragEnd),
                _ => None,
            }),
        ])
    }
}
