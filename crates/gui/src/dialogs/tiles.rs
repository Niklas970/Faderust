//! Picture tiles for the choices and switches of the appearance page.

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
    /// Meter shape, numbered like `Edit::MeterForm`.
    Meter(u8),
    /// Corner shape, numbered like `Edit::Corners`.
    Corners(u8),
    /// Button look, by its key in `Edit::ButtonLook`.
    Look(&'static str),
    /// A part of the mixer that is switched on or off.
    Part(Detail),
}

/// The parts that a switch tile stands for.
#[derive(Clone, Copy)]
pub(super) enum Detail {
    Name,
    Chips,
    Mute,
    Fx,
    Head,
    History,
    Colors,
    Slim,
    Edge,
    Scale,
    CapValue,
    Peak,
    Matrix,
    Row,
    Echo,
    Knobs,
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
            Picture::Meter(n) => meter(&mut f, c, n),
            Picture::Corners(n) => corners(&mut f, c, n),
            Picture::Look(k) => look(&mut f, c, k),
            Picture::Part(d) => detail(&mut f, c, d),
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

fn word(f: &mut Frame, at: Point, content: &str, size: f32, color: Color) {
    f.fill_text(Text {
        content: content.into(),
        position: at,
        color,
        size: Pixels(size),
        font: BOLD,
        align_x: Horizontal::Center.into(),
        align_y: Vertical::Center,
        ..Text::default()
    });
}

/// A short level meter in one of its shapes.
fn meter(f: &mut Frame, c: Point, n: u8) {
    let on = signal();
    let off = rgb(45, 48, 54);
    let at = |i: u8| Point::new(c.x, c.y + 15.0 - 6.0 * f32::from(i));
    match n {
        0 => {
            bar(f, c, 10.0, 36.0, off);
            bar(f, Point::new(c.x, c.y + 6.0), 10.0, 24.0, on);
        }
        1 => {
            for i in 0..6 {
                let lit = if i < 4 { on } else { off };
                f.fill(&block(at(i), 14.0, 4.0, 1.0), Fill::from(lit));
            }
        }
        2 => {
            for i in 0..6 {
                let lit = if i < 4 { on } else { off };
                f.fill(&Path::circle(at(i), 2.5), Fill::from(lit));
            }
        }
        _ => {
            bar(f, c, 2.0, 36.0, off);
            bar(f, Point::new(c.x, c.y + 6.0), 2.0, 24.0, on);
            bar(f, Point::new(c.x, c.y - 8.0), 12.0, 2.0, on);
        }
    }
}

fn corners(f: &mut Frame, c: Point, n: u8) {
    let r = match n {
        1 => 0.0,
        2 => 13.0,
        _ => 6.0,
    };
    ring(f, &block(c, 40.0, 28.0, r), text_color(), 2.0);
}

/// One button in one of the looks.
fn look(f: &mut Frame, c: Point, key: &str) {
    let acc = accent();
    let body = rgb(68, 72, 80);
    let shape = block(c, 44.0, 22.0, 5.0);
    match key {
        "flat" => f.fill(&shape, Fill::from(body)),
        "neon" => {
            ring(f, &block(c, 48.0, 26.0, 7.0), Color { a: 0.3, ..acc }, 4.0);
            f.fill(&shape, Fill::from(rgb(12, 13, 15)));
            ring(f, &shape, acc, 1.5);
        }
        "hardware" => {
            f.fill(
                &block(Point::new(c.x, c.y + 3.0), 44.0, 22.0, 5.0),
                Fill::from(rgb(8, 9, 10)),
            );
            f.fill(&shape, Fill::from(body));
            bar(f, Point::new(c.x, c.y - 8.0), 14.0, 3.0, acc);
        }
        _ => {
            f.fill(&shape, Fill::from(rgb(40, 43, 48)));
            ring(f, &shape, muted_color(), 1.0);
        }
    }
    word(f, c, "M", 11.0, text_color());
}

/// A small picture of the part a switch shows or hides.
fn detail(f: &mut Frame, c: Point, d: Detail) {
    let acc = accent();
    let body = rgb(68, 72, 80);
    let light = rgb(214, 218, 224);
    let at = |x: f32, y: f32| Point::new(c.x + x, c.y + y);
    let key = |f: &mut Frame, p: Point, w: f32, label: &str, on: bool| {
        f.fill(
            &block(p, w, 16.0, 4.0),
            Fill::from(if on { acc } else { body }),
        );
        word(f, p, label, 9.0, if on { rgb(20, 20, 20) } else { light });
    };
    match d {
        Detail::Name => word(f, c, "NAME", 12.0, light),
        Detail::Chips => {
            key(f, at(-12.0, 0.0), 20.0, "A1", true);
            key(f, at(12.0, 0.0), 20.0, "A2", false);
        }
        Detail::Mute => key(f, c, 40.0, "MUTE", false),
        Detail::Fx => key(f, c, 40.0, "FX", false),
        Detail::Head => {
            f.fill(&Path::circle(at(0.0, -7.0), 8.0), Fill::from(acc));
            bar(f, at(0.0, 10.0), 30.0, 4.0, light);
        }
        Detail::History => {
            let line = Path::new(|p| {
                p.move_to(at(-24.0, 8.0));
                for (x, y) in [(-16.0, -2.0), (-8.0, 4.0), (0.0, -10.0), (8.0, 0.0)] {
                    p.line_to(at(x, y));
                }
                p.line_to(at(24.0, -6.0));
            });
            ring(f, &line, signal(), 2.0);
        }
        Detail::Colors => {
            for (x, color) in [(-16.0, acc), (0.0, signal()), (16.0, amber())] {
                f.fill(&block(at(x, 0.0), 12.0, 32.0, 3.0), Fill::from(color));
            }
        }
        Detail::Slim => {
            for x in [-15.0, -5.0, 5.0, 15.0] {
                f.fill(&block(at(x, 0.0), 7.0, 32.0, 2.0), Fill::from(body));
            }
        }
        Detail::Edge => {
            let strip = block(c, 22.0, 34.0, 4.0);
            f.fill(&strip, Fill::from(rgb(20, 21, 24)));
            ring(f, &strip, signal(), 2.0);
        }
        Detail::Scale => {
            bar(f, at(10.0, 0.0), 4.0, 36.0, body);
            for (y, n) in [(-12.0, "+12"), (0.0, "0"), (12.0, "-12")] {
                word(f, at(-8.0, y), n, 9.0, light);
            }
        }
        Detail::CapValue => {
            let cap = block(c, 40.0, 24.0, 7.0);
            f.fill(&cap, Fill::from(rgb(12, 13, 15)));
            ring(f, &cap, acc, 2.0);
            word(f, c, "-6", 12.0, light);
        }
        Detail::Peak => {
            bar(f, c, 10.0, 36.0, rgb(45, 48, 54));
            bar(f, at(0.0, 9.0), 10.0, 18.0, signal());
            bar(f, at(0.0, -9.0), 14.0, 3.0, light);
        }
        Detail::Matrix => {
            for x in [-12.0, 0.0, 12.0] {
                f.fill(&block(at(x, -5.0), 9.0, 9.0, 2.0), Fill::from(body));
            }
            bar(f, c, 36.0, 3.0, rgb(45, 48, 54));
            bar(f, at(0.0, 8.0), 36.0, 4.0, rgb(45, 48, 54));
            bar(f, at(-6.0, 8.0), 24.0, 4.0, signal());
        }
        Detail::Row => {
            for (x, n) in [(-18.0, "M"), (0.0, "FX"), (18.0, "E")] {
                key(f, at(x, 0.0), 16.0, n, false);
            }
        }
        Detail::Echo => key(f, c, 40.0, "ECHO", true),
        Detail::Knobs => {
            ring(f, &Path::circle(c, 15.0), Color { a: 0.55, ..acc }, 3.0);
            f.fill(&Path::circle(c, 10.0), Fill::from(body));
            bar(f, at(0.0, -5.0), 3.0, 8.0, light);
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
fn grid(items: Vec<Element<'_, Message>>) -> Element<'_, Message> {
    let mut rows = column![].spacing(6);
    let mut items = items.into_iter().peekable();
    while items.peek().is_some() {
        let mut line = row![].spacing(6);
        for _ in 0..4 {
            line = match items.next() {
                Some(t) => line.push(container(t).width(Length::Fill)),
                None => line.push(space().width(Length::Fill)),
            };
        }
        rows = rows.push(line);
    }
    rows.into()
}

/// Tiles of which one is chosen.
pub(super) fn tiles<'a>(items: Vec<(Picture, &str, bool, Message)>) -> Element<'a, Message> {
    grid(
        items
            .into_iter()
            .map(|(p, label, on, msg)| tile(p, label, on, msg))
            .collect(),
    )
}

/// Tiles that switch parts on and off; a framed tile is on. The description
/// shows while the pointer rests on a tile.
pub(super) fn switches<'a>(
    items: Vec<(Detail, &str, &str, bool, Message)>,
) -> Element<'a, Message> {
    let tiles = items.into_iter().map(|(d, label, about, on, msg)| {
        let tip = container(text(tr(about)).size(12).color(text_color()))
            .padding(8)
            .max_width(240)
            .style(|_| container::Style {
                background: Some(Background::Color(card_bg())),
                border: Border {
                    color: border(),
                    width: 1.0,
                    radius: corner(6.0).into(),
                },
                ..container::Style::default()
            });
        iced::widget::tooltip(
            tile(Picture::Part(d), label, on, msg),
            tip,
            iced::widget::tooltip::Position::Top,
        )
        .into()
    });
    grid(tiles.collect())
}
