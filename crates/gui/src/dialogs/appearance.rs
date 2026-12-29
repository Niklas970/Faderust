//! The appearance page and its design tiles.

use super::*;
use iced::widget::column;

/// The appearance page: a few clear choices, everything else under
/// "Anpassen".
pub(super) fn appearance(app: &App) -> Element<'_, Message> {
    let swatch = |hex: &'static str, on: bool, msg: Message| {
        let c = hex_color(hex);
        button(space())
            .width(28)
            .height(28)
            .style(move |_, _| button::Style {
                background: Some(Background::Color(c)),
                border: Border {
                    color: if on { text_color() } else { border() },
                    width: if on { 3.0 } else { 1.0 },
                    radius: 14.0.into(),
                },
                ..button::Style::default()
            })
            .on_press(msg)
    };
    let accent_now = app.accent();
    let signal_now = app.signal();
    let mode_now = app.mode();
    let accents = ACCENTS.iter().fold(row![].spacing(8), |r, (_, _, hex)| {
        r.push(swatch(
            hex,
            accent_now.eq_ignore_ascii_case(hex),
            edit(Edit::Accent((*hex).into())),
        ))
    });
    let signals = SIGNALS.iter().fold(row![].spacing(8), |r, (_, _, hex)| {
        r.push(swatch(
            hex,
            signal_now.eq_ignore_ascii_case(hex),
            edit(Edit::Signal((*hex).into())),
        ))
    });
    let lang_now = app.lang();
    let accent_card = card(
        "Akzentfarbe",
        column![
            accents,
            custom_color(
                app.accent_input
                    .clone()
                    .unwrap_or_else(|| accent_now.clone()),
                Target::Accent,
                app.picker,
                |t| edit(Edit::AccentHex(t)),
            ),
        ]
        .spacing(10),
    );
    let signal_card = card(
        "Signalfarbe",
        column![
            signals,
            custom_color(
                app.signal_input
                    .clone()
                    .unwrap_or_else(|| signal_now.clone()),
                Target::Signal,
                app.picker,
                |t| edit(Edit::SignalHex(t)),
            ),
        ]
        .spacing(10),
    );
    let lcd_now = app.lcd_hex();
    let lcd_custom = !app.prefs.lcd_color.is_empty();
    let lcd_swatches = LCD_COLORS.iter().fold(row![].spacing(8), |r, (_, _, hex)| {
        r.push(swatch(
            hex,
            lcd_custom && lcd_now.eq_ignore_ascii_case(hex),
            edit(Edit::Lcd((*hex).into())),
        ))
    });
    let lcd_card = card(
        "Display-Farbe",
        column![
            lcd_swatches,
            custom_color(
                app.lcd_input.clone().unwrap_or_else(|| lcd_now.clone()),
                Target::Lcd,
                app.picker,
                |t| edit(Edit::LcdHex(t)),
            ),
        ]
        .spacing(10),
    );
    let looks = [
        ("", "Standard"),
        ("flat", "Flach"),
        ("neon", "Neon"),
        ("hardware", "Hardware"),
    ];
    let button_card = card(
        "Knopf-Look",
        segmented(
            looks
                .iter()
                .map(|(k, n)| {
                    (
                        (*n).into(),
                        app.prefs.button_look == *k,
                        edit(Edit::ButtonLook(k)),
                    )
                })
                .collect(),
        ),
    );
    let corner_btn = |n: u8, label: &str| {
        (
            label.to_string(),
            app.prefs.corners == n,
            edit(Edit::Corners(n)),
        )
    };
    let corner_card = card(
        "Ecken",
        segmented(vec![
            corner_btn(1, "Eckig"),
            corner_btn(0, "Normal"),
            corner_btn(2, "Rund"),
        ]),
    );
    let visible_card = card(
        "Teile im Pult",
        opts(vec![
            opt(
                "Name",
                "Der Name oben am Streifen.",
                !app.prefs.hide_name,
                |v| edit(Edit::HideName(!v)),
            ),
            opt(
                "A-Tasten",
                "Die Ausgänge, auf die ein Streifen spielt.",
                !app.prefs.hide_chips,
                |v| edit(Edit::HideChips(!v)),
            ),
            opt(
                "MUTE",
                "Die Stumm-Taste unter dem Fader.",
                !app.prefs.hide_mute,
                |v| edit(Edit::HideMute(!v)),
            ),
            opt(
                "Effekte",
                "Die Taste; ein Rechtsklick auf den Namen öffnet die Effekte auch.",
                !app.prefs.hide_fx,
                |v| edit(Edit::HideFx(!v)),
            ),
        ]),
    );
    let parts_card = card(
        "Farben einzeln",
        crate::style::Part::ALL
            .iter()
            .fold(column![].spacing(12), |col, &x| {
                let set = app.prefs.part_colors.get(x.key()).cloned();
                let shown = match &app.part_input {
                    Some((p, t)) if *p == x => t.clone(),
                    _ => set.clone().unwrap_or_default(),
                };
                let custom = set.is_some();
                col.push(
                    column![
                        row![
                            text(tr(x.label())).size(13).font(BOLD),
                            space().width(Length::Fill),
                            if custom {
                                btn(tr("Standard"), edit(Edit::PartHex(x, String::new())), false)
                            } else {
                                text(tr("Standard")).size(12).color(muted_color()).into()
                            },
                        ]
                        .align_y(Vertical::Center),
                        custom_color(
                            if shown.is_empty() {
                                app.part_default(x)
                            } else {
                                shown
                            },
                            Target::Part(x),
                            app.picker,
                            move |t| edit(Edit::PartHex(x, t)),
                        ),
                    ]
                    .spacing(6),
                )
            }),
    );
    let edge_card = card(
        "Rand bei Signal",
        opts(vec![opt(
            "Grüner Rand",
            "Ein Streifen leuchtet grün, solange Ton durchläuft.",
            !app.prefs.output_edge_off,
            |v| edit(Edit::Edge(v)),
        )]),
    );
    let readout = if app.prefs.hide_readout {
        0
    } else if app.prefs.readout_display {
        2
    } else {
        1
    };
    let readout_btn =
        |n: u8, label: &str| (label.to_string(), readout == n, edit(Edit::Readout(n)));
    let readout_row = column![
        hint("Wert unter dem Fader"),
        segmented(vec![
            readout_btn(0, "Aus"),
            readout_btn(1, "Zahl"),
            readout_btn(2, "Display"),
        ]),
    ]
    .spacing(6);
    let cap = if app.prefs.grip_cap {
        2
    } else {
        u8::from(app.prefs.cap_square)
    };
    let cap_btn = |n: u8, label: &str| (label.to_string(), cap == n, edit(Edit::CapShape(n)));
    let cap_row = column![
        hint("Form der Fader-Kappe"),
        segmented(vec![
            cap_btn(0, "Rund"),
            cap_btn(1, "Eckig"),
            cap_btn(2, "Griff"),
        ]),
    ]
    .spacing(6);
    let fader_card = card(
        "Fader",
        opts(vec![
            cap_row.into(),
            readout_row.into(),
            opt(
                "Skala am Fader",
                "Zahlen in dB neben der Bahn.",
                !app.prefs.scale_off,
                |v| edit(Edit::Scale(v)),
            ),
            opt(
                "Wert in der Kappe",
                "Die aktuelle dB-Zahl steht auf der Fader-Kappe.",
                !app.prefs.cap_value_off,
                |v| edit(Edit::CapValue(v)),
            ),
            opt(
                "Leuchten am Fader",
                "Die Bahn leuchtet bis zur Kappe.",
                !app.prefs.glow_off,
                |v| edit(Edit::Glow(v)),
            ),
            opt(
                "Schmale Bahn",
                "Dünnere Führungsschiene.",
                app.prefs.thin_track,
                |v| edit(Edit::ThinTrack(v)),
            ),
        ]),
    );
    let form = if app.prefs.meter_line {
        4
    } else if app.prefs.meter_look == 1 {
        2
    } else if app.prefs.meter_segments || app.prefs.meter_look == 2 {
        1
    } else {
        0
    };
    let form_btn = |n: u8, label: &str| (label.to_string(), form == n, edit(Edit::MeterForm(n)));
    let meter_card = card(
        "Pegel",
        column![
            hint("Form der Pegelanzeige am Fader"),
            segmented(vec![
                form_btn(0, "Balken"),
                form_btn(1, "Segmente"),
                form_btn(2, "Punkte"),
                form_btn(4, "Linie"),
            ]),
        ]
        .spacing(10),
    );
    let both_card = card(
        "Pegel in Pult und Matrix",
        opts(vec![
            opt(
                "Pegel einfarbig",
                "Ohne Farbverlauf von Grün nach Rot.",
                app.prefs.one_color,
                |v| edit(Edit::OneColor(v)),
            ),
            opt(
                "Spitzenwert-Marke",
                "Eine Marke hält kurz den höchsten Pegel.",
                !app.prefs.peak_off,
                |v| edit(Edit::PeakMark(v)),
            ),
        ]),
    );
    let matrix_card = card(
        "Matrix",
        opts(vec![opt(
            "Pegelbalken in der Matrix",
            "Ein dünner Pegelbalken unter jeder Zeile.",
            !app.prefs.matrix_meters_off,
            |v| edit(Edit::MatrixMeters(v)),
        )]),
    );
    let matrix_fx_card = card(
        "Effekte",
        opts(vec![opt(
            "Drehregler mit LED-Kranz",
            "Die Regler der Effekte sind Drehknöpfe statt Schieber.",
            app.prefs.knobs,
            |v| edit(Edit::Knobs(v)),
        )]),
    );
    let head_card = card(
        "Streifenkopf und Aufbau",
        opts(vec![
            opt(
                "Streifenkopf mit Symbol",
                "Symbol und Farbe des Programms oben am Streifen.",
                app.prefs.strip_head,
                |v| edit(Edit::StripHead(v)),
            ),
            opt(
                "Pegelverlauf im Kopf (30 s)",
                "Eine kleine Kurve zeigt die letzten 30 Sekunden.",
                app.prefs.strip_history,
                |v| edit(Edit::StripHistory(v)),
            ),
            opt(
                "Eigene Farbe pro Streifen",
                "Jeder Streifen bekommt seinen eigenen Farbton.",
                app.prefs.strip_colors,
                |v| edit(Edit::StripColors(v)),
            ),
            opt(
                "Streifen als erhabene Platten",
                "Die Streifen wirken wie Platten mit Schatten.",
                app.prefs.relief,
                |v| edit(Edit::Relief(v)),
            ),
            opt(
                "Schmale Ausgänge und Geräte",
                "So schmal wie die Programme: mehr Programme auf einmal sichtbar.",
                app.prefs.slim_strips,
                |v| edit(Edit::SlimStrips(v)),
            ),
        ]),
    );
    let keys_card = card(
        "Tasten",
        opts(vec![
            opt(
                "Mute, Effekte und Echo in einer Reihe",
                "Drei kleine Tasten nebeneinander statt untereinander.",
                app.prefs.button_row,
                |v| edit(Edit::ButtonRow(v)),
            ),
            opt(
                "Echo-Taste auf jedem Streifen",
                "Schaltet den Echo-Effekt direkt am Streifen.",
                app.prefs.echo_button,
                |v| edit(Edit::EchoButton(v)),
            ),
        ]),
    );
    let designs = [
        ("dark", "Dunkel"),
        ("light", "Hell"),
        ("system", "Wie Windows"),
        ("carbon", "Carbon"),
        ("github", "GitHub-Dunkel"),
        ("midnight", "Mitternacht"),
        ("sunset", "Sonnenuntergang"),
        ("terminal", "Terminal-Grün"),
        ("neon", "Neon-Pult"),
        ("paper", "Papier"),
    ];
    // The basic three, unless all are asked for or another one is in use.
    let basic = designs[..3].iter().any(|(k, _)| *k == mode_now);
    let all = app.all_designs || !basic;
    let shown = if all { &designs[..] } else { &designs[..3] };
    let tiles = shown.chunks(4).fold(column![].spacing(10), |col, four| {
        let mut line = row![].spacing(10);
        for &(key, name) in four {
            line = line.push(design_tile(
                key,
                name,
                mode_now == key,
                &accent_now,
                &signal_now,
            ));
        }
        for _ in four.len()..4 {
            line = line.push(space().width(Length::Fixed(TILE_W)));
        }
        col.push(line)
    });
    let density = app.prefs.density.unwrap_or(1);
    let space_card = card(
        "Dichte",
        column![
            hint("Abstand der Streifen"),
            segmented(vec![
                ("Kompakt".into(), density == 0, edit(Edit::Density(0))),
                ("Normal".into(), density == 1, edit(Edit::Density(1))),
                ("Luftig".into(), density == 2, edit(Edit::Density(2))),
            ]),
        ]
        .spacing(8),
    );
    let styles = ["Schlicht", "Studio", "Kompakt"]
        .iter()
        .zip(0u8..)
        .map(|(name, n)| {
            let mut with = app.prefs.clone();
            with.apply_style(n);
            let on = with.design_json() == app.prefs.design_json();
            style_tile(n, name, on)
        });
    // Own looks stand next to the built-in ones.
    let now = app.prefs.design_json();
    let own = app
        .prefs
        .profiles
        .iter()
        .map(|(name, json)| own_tile(name, *json == now));
    let add = tile(
        container(text("+").size(24).color(muted_color()))
            .center_x(Length::Fill)
            .center_y(38)
            .into(),
        "Look speichern",
        app.profile_naming,
        edit(Edit::ProfileNaming(!app.profile_naming)),
    );
    let mut looks: Vec<Element<'_, Message>> = styles.chain(own).collect();
    looks.push(add);
    let mut look_rows = column![].spacing(10);
    while !looks.is_empty() {
        let rest = looks.split_off(looks.len().min(7));
        look_rows = look_rows.push(row(looks).spacing(10));
        looks = rest;
    }
    if app.profile_naming {
        let mut save = text_input("Name", &app.profile_name)
            .on_input(|t| edit(Edit::ProfileName(t)))
            .width(Length::Fixed(260.0));
        let ready = !app.profile_name.trim().is_empty();
        if ready {
            save = save.on_submit(edit(Edit::ProfileSave));
        }
        look_rows = look_rows.push(
            row![
                save,
                if ready {
                    btn(tr("Speichern"), edit(Edit::ProfileSave), true)
                } else {
                    Element::from(text(tr("Speichern")).size(13).color(muted_color()))
                },
                btn("Abbrechen", edit(Edit::ProfileNaming(false)), false),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        );
    }
    let more: Element<'_, Message> = if basic {
        link(
            if all { "Weniger" } else { "Weitere ›" },
            edit(Edit::AllDesigns(!all)),
        )
    } else {
        space().height(0).into()
    };
    let design_card = card("Design", column![tiles, more].spacing(10));
    let parts: Element<'_, Message> = if app.parts_open {
        column![
            link("Farben einzeln ‹", edit(Edit::PartsOpen(false))),
            parts_card
        ]
        .spacing(8)
        .into()
    } else {
        link("Farben einzeln ›", edit(Edit::PartsOpen(true)))
    };
    use crate::DesignGroup as G;
    let groups = column![
        design_group(
            app,
            G::Colors,
            "Design und Farben",
            vec![design_card, accent_card, signal_card, lcd_card, parts]
        ),
        design_group(
            app,
            G::Strips,
            "Streifen",
            vec![head_card, visible_card, edge_card, space_card]
        ),
        design_group(app, G::Fader, "Fader", vec![fader_card]),
        design_group(
            app,
            G::Meter,
            "Pegel",
            vec![meter_card, both_card, matrix_card]
        ),
        design_group(
            app,
            G::Buttons,
            "Knöpfe und Regler",
            vec![button_card, corner_card, keys_card, matrix_fx_card]
        ),
    ]
    .spacing(8);
    let preview_card = card(
        "Vorschau",
        column![
            container(app.preview()).center_x(Length::Fill),
            hint("Klick in die Vorschau, um die passenden Einstellungen zu öffnen."),
        ]
        .spacing(8),
    );
    let reset: Element<'_, Message> = if app.reset_armed {
        row![
            btn("Wirklich zurücksetzen", edit(Edit::ResetDesign), true),
            btn("Abbrechen", edit(Edit::ResetAsk(false)), false),
        ]
        .spacing(8)
        .into()
    } else {
        btn(
            "Standard-Design wiederherstellen",
            edit(Edit::ResetAsk(true)),
            false,
        )
    };
    column![
        section_title("Looks"),
        look_rows,
        row![
            container(preview_card).width(Length::Fixed(490.0)),
            groups.width(Length::Fill),
        ]
        .spacing(12)
        .align_y(Vertical::Top),
        line(),
        setting_row(
            "Ansicht",
            segmented(vec![
                (
                    "Pult".into(),
                    matches!(app.view, crate::View::Desk),
                    Message::SetView(crate::View::Desk),
                ),
                (
                    "Matrix".into(),
                    matches!(app.view, crate::View::Matrix),
                    Message::SetView(crate::View::Matrix),
                ),
            ]),
        ),
        line(),
        setting_row(
            "Größe",
            segmented(
                [80u16, 90, 100, 115, 130, 150]
                    .iter()
                    .map(|&n| {
                        let now = match app.prefs.ui_scale {
                            0 => 100,
                            v => v,
                        };
                        (format!("{n} %"), now == n, edit(Edit::UiScale(n)))
                    })
                    .collect(),
            ),
        ),
        line(),
        setting_row(
            "Sprache",
            segmented(vec![
                ("Deutsch".into(), lang_now == "de", edit(Edit::Lang("de"))),
                ("English".into(), lang_now == "en", edit(Edit::Lang("en"))),
            ]),
        ),
        line(),
        reset,
    ]
    .spacing(10)
    .into()
}

/// One foldable group of the appearance page.
fn design_group<'a>(
    app: &App,
    g: crate::DesignGroup,
    name: &str,
    body: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let open = app.design_group == Some(g);
    let head = button(
        row![
            text(tr(name)).size(14).font(BOLD).color(text_color()),
            space().width(Length::Fill),
            text(if open { "▾" } else { "▸" })
                .size(14)
                .color(muted_color()),
        ]
        .align_y(Vertical::Center),
    )
    .width(Length::Fill)
    .padding([10, 14])
    .on_press(edit(Edit::DesignGroup((!open).then_some(g))))
    .style(flat(Look::Secondary));
    let mut col = column![head].spacing(8);
    if open {
        for item in body {
            col = col.push(item);
        }
    }
    col.into()
}

/// A saved look with a small button to delete it.
fn own_tile(name: &str, on: bool) -> Element<'static, Message> {
    let picture = container(text("★").size(20).color(accent_light()))
        .center_x(Length::Fill)
        .center_y(38);
    let delete = button(text("✕").size(11).color(muted_color()))
        .padding([2, 6])
        .on_press(edit(Edit::ProfileDelete(name.to_string())))
        .style(|_, _| button::Style::default());
    iced::widget::stack![
        tile(
            picture.into(),
            name.to_string(),
            on,
            edit(Edit::ProfileLoad(name.to_string()))
        ),
        container(delete)
            .width(Length::Fixed(TILE_W))
            .align_x(Horizontal::Right),
    ]
    .into()
}

/// Width of a design or style picture.
pub(super) const TILE_W: f32 = 116.0;

pub(super) fn section_title(label: &str) -> Element<'static, Message> {
    text(label.to_string())
        .size(14)
        .font(BOLD)
        .color(text_color())
        .into()
}

/// A thin rule between two settings.
pub(super) fn line() -> Element<'static, Message> {
    container(space().height(1))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(mix(border(), panel(), 0.5))),
            ..container::Style::default()
        })
        .into()
}

pub(super) fn setting_row<'a>(label: &str, control: Element<'a, Message>) -> Element<'a, Message> {
    row![
        text(label.to_string()).size(14).color(text_color()),
        space().width(Length::Fill),
        control,
    ]
    .align_y(Vertical::Center)
    .into()
}

/// A quiet text button.
pub(super) fn link(label: &str, msg: Message) -> Element<'static, Message> {
    button(text(label.to_string()).size(13).color(accent_light()))
        .padding([4, 0])
        .on_press(msg)
        .style(|_, _| button::Style::default())
        .into()
}

/// One style as a small sketch of its strips, with its name.
pub(super) fn style_tile(n: u8, name: &'static str, on: bool) -> Element<'static, Message> {
    let (width, gap) = match n {
        0 => (3.0, 14.0),
        1 => (12.0, 6.0),
        _ => (7.0, 3.0),
    };
    let strips = (0..4).fold(row![].spacing(gap), |r, _| {
        r.push(
            container(space().width(width).height(30.0)).style(|_| container::Style {
                background: Some(Background::Color(muted_color())),
                border: Border {
                    radius: 2.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }),
        )
    });
    tile(
        container(strips).center_x(Length::Fill).center_y(38).into(),
        name,
        on,
        edit(Edit::Style(n)),
    )
}

/// The frame the design and style pictures share.
pub(super) fn tile(
    picture: Element<'static, Message>,
    name: impl Into<String>,
    on: bool,
    msg: Message,
) -> Element<'static, Message> {
    button(
        column![
            picture,
            text(name)
                .size(11)
                .color(text_color())
                .center()
                .width(Length::Fill),
        ]
        .spacing(4),
    )
    .width(Length::Fixed(TILE_W))
    .padding(4)
    .on_press(msg)
    .style(move |_, status| button::Style {
        background: Some(Background::Color(panel_2())),
        text_color: text_color(),
        border: Border {
            color: if on {
                crate::style::accent()
            } else if matches!(status, button::Status::Hovered) {
                accent_light()
            } else {
                border()
            },
            width: if on { 2.0 } else { 1.0 },
            radius: 6.0.into(),
        },
        ..button::Style::default()
    })
    .into()
}

pub fn tip<'a>(
    content: impl Into<Element<'a, Message>>,
    tip: impl Into<String>,
) -> Element<'a, Message> {
    iced::widget::tooltip(
        content,
        container(text(tip.into()).size(12).color(text_color()))
            .padding(6)
            .style(|_| container::Style {
                background: Some(Background::Color(panel_2())),
                border: Border {
                    color: border(),
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..container::Style::default()
            }),
        iced::widget::tooltip::Position::Bottom,
    )
    .into()
}

/// One design as a small picture of its own colours, with its name.
pub(super) fn design_tile(
    mode: &'static str,
    name: &'static str,
    on: bool,
    accent: &str,
    signal: &str,
) -> Element<'static, Message> {
    let block = |w: f32, h: f32, c: Color| {
        container(space().width(w).height(h)).style(move |_| container::Style {
            background: Some(Background::Color(c)),
            border: Border {
                radius: 2.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
    };
    // "Like Windows" shows both sides it can take.
    let sides: &[&str] = if mode == "system" {
        &["dark", "light"]
    } else {
        std::slice::from_ref(&mode)
    };
    let picture = sides.iter().fold(row![], |r, side| {
        let c = crate::style::design_colors(side, accent, signal);
        let fader = |h: f32| {
            column![block(12.0, 4.0, c.text), block(4.0, h, c.accent)]
                .spacing(1)
                .align_x(Horizontal::Center)
        };
        let faders = row![
            fader(14.0),
            fader(22.0),
            fader(9.0),
            block(5.0, 24.0, c.signal)
        ]
        .spacing(6)
        .align_y(Vertical::Bottom);
        r.push(
            container(faders)
                .center_x(Length::Fill)
                .height(38)
                .align_y(Vertical::Bottom)
                .padding(iced::Padding::ZERO.bottom(5))
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.bg)),
                    ..container::Style::default()
                }),
        )
    });
    tile(row![picture].into(), name, on, edit(Edit::Mode(mode)))
}

/// Any colour: a picker (opened by the swatch) and a field for #rrggbb.
pub(super) fn custom_color(
    value: String,
    target: Target,
    picker: Option<(Target, (f32, f32, f32))>,
    on_input: impl Fn(String) -> Message + 'static,
) -> Element<'static, Message> {
    let valid = crate::style::parse_hex_input(&value);
    let preview = valid.as_deref().map(crate::style::hex);
    let open = picker.filter(|(t, _)| *t == target);
    let swatch = button(space())
        .width(34)
        .height(28)
        .padding(0)
        .on_press(edit(Edit::Picker(target)))
        .style(move |_, status| button::Style {
            background: Some(Background::Color(preview.unwrap_or(Color::TRANSPARENT))),
            border: Border {
                color: if open.is_some() || matches!(status, button::Status::Hovered) {
                    accent_light()
                } else if preview.is_some() {
                    border()
                } else {
                    danger()
                },
                width: 2.0,
                radius: 6.0.into(),
            },
            ..button::Style::default()
        });
    let head = row![
        text("Eigene Farbe").size(13).color(muted_color()),
        swatch,
        text_input("#rrggbb", &value).on_input(on_input).width(84),
        btn(
            if open.is_some() {
                "Schließen"
            } else {
                "Wähler"
            },
            edit(Edit::Picker(target)),
            false
        ),
    ]
    .spacing(8)
    .align_y(Vertical::Center);
    match open {
        Some((_, hsv)) => column![
            head,
            iced::widget::canvas(crate::picker::Picker { hsv, target })
                .width(crate::picker::W)
                .height(crate::picker::H),
        ]
        .spacing(10)
        .into(),
        None => head.into(),
    }
}

pub(super) fn hex_color(h: &str) -> Color {
    crate::style::hex(h)
}
