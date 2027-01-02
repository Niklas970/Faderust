//! The dialogs, laid out like the web UI's: panel, 18 px title, small
//! uppercase section headings, grey hints, buttons in the footer.

use crate::i18n::{text, tr};
use crate::style::{check, input as text_input, look_text, pick as pick_list, scroll, Look};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    button, column, container, mouse_area, opaque, row, slider, space, vertical_slider,
};
use iced::{Background, Border, Color, Element, Length};

use crate::style::*;
use faderust_core::names::device_label;

use crate::{App, Dialog, Edit, Message, Target, HIDE_AFTER, RELEASE};

/// Height of the equaliser faders in px.
const EQ_H: f32 = 150.0;

fn edit(e: Edit) -> Message {
    Message::Edit(e)
}

/// An effect setting: a slider, or a rotary knob when the design asks for it.
fn ctl<'a>(
    app: &App,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    if app.prefs.knobs {
        iced::widget::Canvas::new(crate::widgets::Knob {
            value,
            min: *range.start(),
            max: *range.end(),
            step,
            on_change: Box::new(on_change),
        })
        .width(64)
        .height(64)
        .into()
    } else {
        slider(range, value, on_change).step(step).into()
    }
}

fn close() -> Message {
    Message::Open(None)
}

fn h3(label: impl Into<String>) -> Element<'static, Message> {
    column![
        space().height(8),
        text(tr(&label.into()).to_uppercase())
            .size(12)
            .font(BOLD)
            .color(muted_color())
    ]
    .into()
}

/// A titled group in a card, so a wide dialog reads as a grid of blocks.
/// The frame of a card without a title line.
fn untitled_card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(14)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(card_bg())),
            border: Border {
                color: border(),
                width: 1.0,
                radius: corner(4.0).into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn card<'a>(
    title: impl Into<String>,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(
        column![
            text(tr(&title.into()).to_uppercase())
                .size(12)
                .font(BOLD)
                .color(muted_color()),
            content.into()
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(card_bg())),
        border: Border {
            color: border(),
            width: 1.0,
            radius: corner(4.0).into(),
        },
        ..container::Style::default()
    })
    .into()
}

/// One column of cards; the portions set how wide it is next to the others.
fn cards<'a>(portion: u16, items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    column(items)
        .spacing(12)
        .width(Length::FillPortion(portion))
        .into()
}

/// A round-cornered on/off switch in the accent colour.
fn switch<'a>(on: bool, msg: impl Fn(bool) -> Message + 'a) -> Element<'a, Message> {
    iced::widget::toggler(on)
        .on_toggle(msg)
        .size(22)
        .style(|_, status| {
            use iced::widget::toggler::Status;
            let (on, hot) = match status {
                Status::Active { is_toggled } => (is_toggled, false),
                Status::Hovered { is_toggled } => (is_toggled, true),
                Status::Disabled { is_toggled } => (is_toggled, false),
            };
            iced::widget::toggler::Style {
                background: Background::Color(if on { accent() } else { well_light() }),
                background_border_width: 1.0,
                background_border_color: if on || hot { accent() } else { border() },
                foreground: Background::Color(if on { on_accent() } else { muted_color() }),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: Some(text_color()),
                border_radius: None,
                padding_ratio: 0.2,
            }
        })
        .into()
}

/// One option as a switch with a title and a short explanation: easier to
/// read than a bare check box.
fn opt<'a>(
    title: &'static str,
    desc: &'static str,
    on: bool,
    msg: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    row![
        column![
            text(title).size(13).font(BOLD).color(text_color()),
            text(desc).size(12).color(muted_color()),
        ]
        .spacing(2)
        .width(Length::Fill),
        switch(on, msg),
    ]
    .spacing(14)
    .align_y(Vertical::Center)
    .into()
}

/// Options of one card, one under the other.
fn opts<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    column(items).spacing(12).into()
}

fn hint(label: impl Into<String>) -> Element<'static, Message> {
    text(label.into()).size(12).color(muted_color()).into()
}

fn btn(label: impl Into<String>, msg: Message, primary: bool) -> Element<'static, Message> {
    let look = if primary {
        Look::Primary
    } else {
        Look::Secondary
    };
    button(text(label.into()).size(13).color(look_text(look)))
        .padding([6, 14])
        .on_press(msg)
        .style(flat(look))
        .into()
}

/// A row of buttons of which one is on, like the web UI's segmented control.
fn segmented(items: Vec<(String, bool, Message)>) -> Element<'static, Message> {
    row(items.into_iter().map(|(label, on, msg)| {
        let look = if on { Look::Primary } else { Look::Secondary };
        button(text(label).size(13).color(look_text(look)))
            .padding([6, 14])
            .on_press(msg)
            .style(flat(look))
            .into()
    }))
    .spacing(1)
    .into()
}

thread_local! {
    /// True while the dialog is drawn in a window of its own.
    static STANDALONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Draws the next dialog for a window of its own instead of an overlay.
pub fn set_standalone(on: bool) {
    STANDALONE.with(|s| s.set(on));
}

fn frame<'a>(
    title: String,
    width: f32,
    tall: bool,
    body: Element<'a, Message>,
    footer: Element<'a, Message>,
) -> Element<'a, Message> {
    // In the settings window the bar above already names the dialog and has
    // the close button; only dialogs without a button there keep a title.
    let standalone = STANDALONE.with(|s| s.get());
    let in_nav = ["Presets", "Windows", "Einstellungen", "Soundboard"].contains(&title.as_str());
    let head: Element<'a, Message> = if standalone {
        if in_nav {
            space().height(0).into()
        } else {
            text(title).size(18).color(text_color()).into()
        }
    } else {
        row![
            text(title).size(18).color(text_color()),
            space().width(Length::Fill),
            button(text("✕").size(12).color(text_color()).center())
                .width(28)
                .height(28)
                .padding(0)
                .on_press(close())
                .style(flat(Look::Secondary)),
        ]
        .align_y(Vertical::Center)
        .into()
    };
    let card = container(
        column![
            head,
            scroll(container(body).padding(iced::Padding::default().right(28))).height(
                if STANDALONE.with(|s| s.get()) {
                    Length::Fill
                } else if tall {
                    Length::Fixed(680.0)
                } else {
                    Length::Shrink
                }
            ),
            container(footer)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .max_width(if STANDALONE.with(|s| s.get()) {
        f32::MAX
    } else {
        width
    })
    .height(if STANDALONE.with(|s| s.get()) {
        Length::Fill
    } else {
        Length::Shrink
    })
    .max_height(if STANDALONE.with(|s| s.get()) {
        f32::MAX
    } else if tall {
        780.0
    } else {
        760.0
    })
    .style(|_| container::Style {
        background: Some(Background::Color(panel())),
        border: Border {
            color: border(),
            width: 1.0,
            radius: corner(4.0).into(),
        },
        ..container::Style::default()
    });
    if STANDALONE.with(|s| s.get()) {
        return container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }
    // The backdrop swallows clicks; a click on it closes the dialog.
    opaque(
        mouse_area(
            container(opaque(card))
                .center(Length::Fill)
                .padding(24)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color {
                        a: 0.5,
                        ..Color::BLACK
                    })),
                    ..container::Style::default()
                }),
        )
        .on_press(close()),
    )
}

fn no_footer() -> Element<'static, Message> {
    space().width(0).height(0).into()
}

pub fn view(app: &App, d: Dialog) -> Element<'_, Message> {
    match d {
        Dialog::Fx(i) => fx(app, i),
        Dialog::Apps => apps(app),
        Dialog::Presets => presets(app),
        Dialog::Windows => windows(app),
        Dialog::Settings => settings(app),
        Dialog::Log => log(app),
        Dialog::Selftest => selftest(app),
        Dialog::Soundboard => soundboard(app),
        Dialog::Help => help(),
    }
}

mod appearance;
mod fx;
mod lists;
mod programs;
mod settings;
mod system;
mod tiles;

pub use appearance::tip;
use appearance::*;
use fx::*;
use lists::*;
pub use programs::Choice;
use programs::*;
use settings::*;
use system::*;
