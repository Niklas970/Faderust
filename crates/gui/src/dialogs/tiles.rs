//! Picture tiles for the fader shape and the value below the fader.

use super::*;
use crate::fader;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{self, Fill, Frame, Geometry, Path, Stroke, Text};
use iced::widget::column;
use iced::{mouse, Color, Pixels, Point, Rectangle, Renderer, Size, Theme};

/// What a tile shows.
#[derive(Clone, Copy)]
pub(super) enum Picture {
    /// Fader cap, numbered like `Edit::CapShape`.
    Cap(u8),
    /// Value display, numbered like `Edit::Readout`.
    Readout(u8),
}

impl canvas::Program<Message> for Picture {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let c = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        match *self {
            Picture::Cap(n) => cap(&mut f, c, n),
            Picture::Readout(n) => readout(&mut f, c, n),
        }
        vec![f.into_geometry()]
    }
}

fn block(c: Point, w: f32, h: f32, r: f32) -> Path {
    Path::rounded_rectangle(
        Point::new(c.x - w / 2.0, c.y - h / 2.0),
        Size::new(w, h),
        r.into(),
    )
}

fn bar(f: &mut Frame, c: Point, w: f32, h: f32, color: Color) {
    f.fill(&block(c, w, h, h / 2.0), Fill::from(color));
}

fn ring(f: &mut Frame, path: &Path, color: Color, width: f32) {
    f.stroke(path, Stroke::default().with_color(color).with_width(width));
}

/// A small copy of the cap on a piece of its track.
fn cap(f: &mut Frame, c: Point, n: u8) {
    let acc = accent();
    let body = rgb(68, 72, 80);
    let dark = rgb(12, 13, 15);
    let light = rgb(214, 218, 224);
    // The track, filled below the cap.
    let h = f.height();
    bar(f, c, 5.0, h, rgb(34, 36, 40));
    bar(
        f,
        Point::new(c.x, c.y + h / 4.0),
        5.0,
        h / 2.0,
        Color { a: 0.75, ..acc },
    );
    match n {
        0..=2 => {
            let (w, hh, r) = match n {
                0 => (26.0, 26.0, 13.0),
                1 => (24.0, 30.0, 3.0),
                _ => (38.0, 20.0, 5.0),
            };
            let shape = block(c, w, hh, r);
            f.fill(&shape, Fill::from(body));
            ring(f, &shape, acc, 2.0);
            match n {
                0 => f.fill(&Path::circle(c, 3.0), Fill::from(acc)),
                1 => {
                    for y in [-8.0, -4.0, 4.0, 8.0] {
                        bar(f, Point::new(c.x, c.y + y), 14.0, 1.5, dark);
                    }
                    bar(f, c, 16.0, 2.0, acc);
                }
                _ => {
                    for x in [-8.0, 0.0, 8.0] {
                        bar(f, Point::new(c.x + x, c.y), 2.0, 10.0, light);
                    }
                }
            }
        }
        fader::CAP_STUDIO => {
            let shape = block(c, 28.0, 34.0, 4.0);
            f.fill(&shape, Fill::from(body));
            ring(f, &shape, dark, 1.5);
            for y in [-11.0, -7.0, 7.0, 11.0] {
                bar(f, Point::new(c.x, c.y + y), 20.0, 1.5, dark);
            }
            bar(f, c, 24.0, 3.0, acc);
        }
        fader::CAP_KNOB => {
            f.fill(&Path::circle(c, 16.0), Fill::from(dark));
            ring(f, &Path::circle(c, 16.0), acc, 2.0);
            f.fill(&Path::circle(c, 11.0), Fill::from(body));
            bar(f, Point::new(c.x, c.y - 6.0), 3.0, 9.0, light);
        }
        fader::CAP_LINE => {
            bar(f, c, 44.0, 5.0, light);
            bar(f, Point::new(c.x, c.y - 10.0), 24.0, 10.0, body);
        }
        _ => {
            let shape = block(c, 34.0, 24.0, 7.0);
            ring(f, &block(c, 38.0, 28.0, 9.0), Color { a: 0.3, ..acc }, 4.0);
            f.fill(&shape, Fill::from(dark));
            ring(f, &shape, acc, 2.0);
            bar(f, c, 18.0, 3.0, acc);
        }
    }
}

/// A small copy of the value display.
fn readout(f: &mut Frame, c: Point, n: u8) {
    let acc = accent();
    let digits = |f: &mut Frame, at: Point, size: f32, color: Color| {
        f.fill_text(Text {
            content: "-6.0".into(),
            position: at,
            color,
            size: Pixels(size),
            font: BOLD,
            align_x: Horizontal::Center.into(),
            align_y: Vertical::Center,
            ..Text::default()
        });
    };
    match n {
        0 => bar(f, c, 18.0, 2.0, muted_color()),
        1 => digits(f, c, 13.0, text_color()),
        2 => {
            let shape = block(c, 48.0, 22.0, 3.0);
            f.fill(&shape, Fill::from(rgb(8, 9, 10)));
            ring(f, &shape, acc, 1.0);
            digits(f, c, 12.0, acc);
        }
        3 => {
            f.fill(
                &block(c, 46.0, 20.0, 10.0),
                Fill::from(Color { a: 0.22, ..acc }),
            );
            digits(f, c, 12.0, text_color());
        }
        4 => digits(f, c, 21.0, text_color()),
        _ => {
            digits(f, Point::new(c.x, c.y - 5.0), 12.0, text_color());
            bar(f, Point::new(c.x, c.y + 9.0), 46.0, 4.0, rgb(45, 48, 54));
            bar(f, Point::new(c.x - 7.0, c.y + 9.0), 32.0, 4.0, acc);
        }
    }
}

/// One choice as a picture with its name below; the chosen one has a frame in
/// the accent colour.
fn tile<'a>(picture: Picture, label: &str, on: bool, msg: Message) -> Element<'a, Message> {
    button(
        column![
            iced::widget::canvas(picture)
                .width(Length::Fill)
                .height(40.0),
            text(tr(label))
                .size(12)
                .color(if on { text_color() } else { muted_color() }),
        ]
        .spacing(4)
        .align_x(Horizontal::Center),
    )
    .width(Length::Fill)
    .padding([8, 4])
    .on_press(msg)
    .style(move |_, status| {
        let hover = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if on {
                mix(panel_2(), accent(), 0.14)
            } else if hover {
                mix(panel_2(), Color::WHITE, 0.05)
            } else {
                panel_2()
            })),
            text_color: text_color(),
            border: Border {
                color: if on { accent() } else { border() },
                width: if on { 2.0 } else { 1.0 },
                radius: corner(8.0).into(),
            },
            ..button::Style::default()
        }
    })
    .into()
}

/// Rows of four tiles; short rows are padded so all tiles are equally wide.
pub(super) fn tiles<'a>(items: Vec<(Picture, &str, bool, Message)>) -> Element<'a, Message> {
    let mut rows = column![].spacing(6);
    let mut items = items.into_iter().peekable();
    while items.peek().is_some() {
        let mut line = row![].spacing(6);
        for _ in 0..4 {
            line = match items.next() {
                Some((p, label, on, msg)) => line.push(tile(p, label, on, msg)),
                None => line.push(space().width(Length::Fill)),
            };
        }
        rows = rows.push(line);
    }
    rows.into()
}
