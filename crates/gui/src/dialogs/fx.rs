//! The effects and ducking dialogs.

use super::*;
use iced::widget::column;

pub(super) fn fx(app: &App, i: usize) -> Element<'_, Message> {
    // The strip can be gone (removed in the devices dialog) while this is open.
    let (Some(f), Some(strip)) = (app.fx.get(i), app.strips.get(i)) else {
        return frame("Effekte".into(), 1040.0, false, hint("Lade …"), no_footer());
    };
    let lit = (strip.shown + 90.0).clamp(1.0, 89.0) as u16;
    // One band of the equaliser: value on top, the fader, frequency below.
    let band = |b: usize, name: &'static str, hz: &'static str| {
        column![
            text(format!("{:+.1}", f.eq[b]))
                .font(MONO)
                .size(13)
                .color(text_color()),
            vertical_slider(-12.0..=12.0, f.eq[b], move |v| edit(Edit::Eq(i, b, v)))
                .step(0.5_f32)
                .height(EQ_H),
            text(tr(name)).size(13).color(text_color()),
            text(hz).font(MONO).size(11).color(muted_color()),
        ]
        .spacing(6)
        .align_x(iced::alignment::Horizontal::Center)
        .width(Length::FillPortion(1))
    };
    // Scale on the left, like a hardware equaliser.
    let eq_scale = column![
        space().height(24),
        column(["+12", "+6", "0", "-6", "-12"].into_iter().map(|t| {
            text(t)
                .font(MONO)
                .size(11)
                .color(if t == "0" {
                    text_color()
                } else {
                    muted_color()
                })
                .into()
        }))
        .height(EQ_H)
        .width(30)
        .align_x(iced::alignment::Horizontal::Right)
        .spacing((EQ_H - 5.0 * 14.0) / 4.0),
    ];
    let echo_row = |name: &'static str, value: String, bar: Element<'static, Message>| {
        row![
            container(text(name).size(13).color(text_color())).width(150),
            bar,
            container(text(value).font(MONO).size(13).color(text_color()))
                .width(70)
                .align_right(Length::Fill),
        ]
        .spacing(10)
        .align_y(Vertical::Center)
    };
    // Words instead of percentages: each choice sets one value, the one
    // nearest to the current value is shown as on.
    let nearest = |value: f32, options: &[f32]| -> usize {
        options
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (**a - value).abs().total_cmp(&(**b - value).abs()))
            .map_or(0, |(k, _)| k)
    };
    const FEEDBACK: [(&str, f32); 4] = [
        ("Keine", 0.0),
        ("Wenige", 0.2),
        ("Mittel", 0.45),
        ("Viele", 0.7),
    ];
    const MIX: [(&str, f32); 3] = [("Dezent", 0.15), ("Mittel", 0.3), ("Deutlich", 0.5)];
    const ECHO_STYLES: [(&str, f32, f32, f32); 4] = [
        ("Slapback", 120.0, 0.15, 0.3),
        ("Raum", 250.0, 0.3, 0.25),
        ("Hall", 500.0, 0.5, 0.3),
        ("Weit", 800.0, 0.6, 0.35),
    ];
    const EQ_STYLES: [(&str, [f32; 3]); 4] = [
        ("Flach", [0.0, 0.0, 0.0]),
        ("Stimme klar", [-2.0, 3.0, 1.5]),
        ("Warm", [3.0, -1.0, -3.0]),
        ("Hell", [-3.0, 2.0, 4.0]),
    ];
    let fb_now = nearest(
        f.echo_feedback,
        &FEEDBACK.iter().map(|(_, v)| *v).collect::<Vec<_>>(),
    );
    let mix_now = nearest(f.echo_mix, &MIX.iter().map(|(_, v)| *v).collect::<Vec<_>>());
    let style_now = ECHO_STYLES.iter().position(|(_, ms, fb, mix)| {
        (f.echo_ms - ms).abs() < 5.0
            && (f.echo_feedback - fb).abs() < 0.03
            && (f.echo_mix - mix).abs() < 0.03
    });
    let eq_now = EQ_STYLES
        .iter()
        .position(|(_, g)| (0..3).all(|b| (f.eq[b] - g[b]).abs() < 0.3));
    let echo_style = segmented(
        ECHO_STYLES
            .iter()
            .enumerate()
            .map(|(k, (name, ms, fb, mix))| {
                (
                    tr(name),
                    style_now == Some(k),
                    edit(Edit::EchoStyle(i, *ms, *fb, *mix)),
                )
            })
            .collect(),
    );
    let echo_feedback = segmented(
        FEEDBACK
            .iter()
            .enumerate()
            .map(|(k, (name, v))| (tr(name), fb_now == k, edit(Edit::EchoFeedback(i, *v))))
            .collect(),
    );
    let echo_mix = segmented(
        MIX.iter()
            .enumerate()
            .map(|(k, (name, v))| (tr(name), mix_now == k, edit(Edit::EchoMix(i, *v))))
            .collect(),
    );
    let eq_style = segmented(
        EQ_STYLES
            .iter()
            .enumerate()
            .map(|(k, (name, g))| (tr(name), eq_now == Some(k), edit(Edit::EqStyle(i, *g))))
            .collect(),
    );
    let gate_bar = row![
        space().width(160),
        container(row![
            container(space())
                .width(Length::FillPortion(lit))
                .height(8)
                .style(|_| container::Style {
                    background: Some(Background::Color(signal())),
                    ..container::Style::default()
                }),
            space().width(Length::FillPortion(90 - lit)),
        ])
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(panel_2())),
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }),
    ];
    let denoise_card = card(
        "Rauschfilter",
        column![
            check(f.denoise)
                .label(tr("Hintergrundgeräusche entfernen"))
                .on_toggle(move |v| edit(Edit::Denoise(i, v))),
            hint("Filtert Tastatur, Lüfter und Rauschen aus der Stimme."),
            row![
                container(text("Stärke").size(13).color(text_color())).width(150),
                segmented(
                    [("Leicht", 0.4_f32), ("Mittel", 0.7), ("Stark", 1.0)]
                        .into_iter()
                        .map(|(name, amount)| (
                            tr(name),
                            (f.denoise_amount - amount).abs() < 0.05,
                            edit(Edit::DenoiseAmount(i, amount))
                        ))
                        .collect()
                ),
            ]
            .align_y(Vertical::Center),
        ]
        .spacing(8),
    );
    let low_cut_card = card(
        "Low-Cut",
        column![
            segmented(
                [0u16, 80, 120, 160]
                    .into_iter()
                    .map(|hz| (
                        if hz == 0 {
                            "Aus".into()
                        } else {
                            format!("{hz} Hz")
                        },
                        f.low_cut == hz,
                        edit(Edit::LowCut(i, hz))
                    ))
                    .collect()
            ),
            hint("Schneidet Brummen und Trittschall unten ab."),
        ]
        .spacing(8),
    );
    let eq_card = card(
        "EQ",
        column![
            eq_style,
            row![
                eq_scale,
                band(0, "Bass", "120 Hz"),
                band(1, "Präsenz", "3 kHz"),
                band(2, "Höhen", "8 kHz"),
            ]
            .spacing(8),
            hint("Regler ziehen: ±12 dB in Schritten von 0,5."),
        ]
        .spacing(10),
    );
    let gate_card = card(
        "Gate",
        column![
            check(f.gate)
                .label(tr("Stumm unter der Schwelle"))
                .on_toggle(move |v| edit(Edit::Gate(i, v))),
            row![
                container(text("Schwelle").size(13).color(text_color())).width(150),
                ctl(app, -90.0..=-10.0, f.gate_db, 1.0, move |v| edit(
                    Edit::GateDb(i, v.round())
                )),
                container(
                    text(format!("{} dB", f.gate_db))
                        .font(MONO)
                        .size(13)
                        .color(text_color())
                )
                .width(70)
                .align_right(Length::Fill),
            ]
            .spacing(10)
            .align_y(Vertical::Center),
            gate_bar,
            hint("Der Balken zeigt den Pegel, der Strich die Schwelle."),
        ]
        .spacing(8),
    );
    let echo_card = card(
        "Echo",
        column![
            check(f.echo)
                .label(tr("Echo-Effekt"))
                .on_toggle(move |v| edit(Edit::Echo(i, v))),
            echo_row("Stil", String::new(), echo_style),
            echo_row(
                "Abstand",
                format!("{} ms", f.echo_ms.round()),
                ctl(app, 50.0..=1000.0, f.echo_ms, 10.0, move |v| edit(
                    Edit::EchoMs(i, (v / 10.0).round() * 10.0)
                ))
            ),
            echo_row("Nachhall", String::new(), echo_feedback),
            echo_row("Lautstärke", String::new(), echo_mix),
            hint("Stil stellt alles auf einmal ein. Darunter kannst du Abstand, Nachhall und Lautstärke des Echos einzeln ändern."),
        ]
        .spacing(8),
    );
    let body = row![
        cards(1, vec![denoise_card, low_cut_card, eq_card]),
        cards(1, vec![gate_card, echo_card, card("Ducking", duck(app, i))]),
    ]
    .spacing(12)
    .align_y(Vertical::Top);
    let body = column![mark_card(app, i), body].spacing(12);
    frame(
        format!("{}: {}", tr("Effekte"), strip.label),
        1040.0,
        false,
        body.into(),
        row![
            btn("Zurücksetzen", edit(Edit::ResetFx(i)), false),
            btn("Mikro-Test", edit(Edit::MicTest(i)), false),
            hint(mic_test_text()),
        ]
        .spacing(8)
        .align_y(Vertical::Center)
        .into(),
    )
}

fn mic_test_text() -> &'static str {
    use faderust_core::mictest::Phase;
    match faderust_core::mictest::phase() {
        Phase::Idle => "Nimmt 5 Sekunden auf und spielt sie mit den Effekten ab.",
        Phase::Recording => "Sprich jetzt …",
        Phase::Playing => "Wiedergabe …",
        Phase::Failed => "Kein Ton aufgenommen oder Wiedergabe nicht möglich.",
    }
}

/// Own colour and symbol of this strip on the desk.
fn mark_card(app: &App, i: usize) -> Element<'static, Message> {
    let Some(id) = app.strips.get(i).map(|s| s.device.clone()) else {
        return space().height(0).into();
    };
    let mark = app.mark(&id).cloned().unwrap_or_default();
    let colors = ACCENTS.iter().fold(
        row![btn(
            "Auto",
            edit(Edit::StripColor(id.clone(), String::new())),
            mark.color.is_empty()
        )]
        .spacing(8)
        .align_y(Vertical::Center),
        |r, (_, _, hex)| {
            let on = mark.color == *hex;
            let c = hex_color(hex);
            r.push(
                button(space())
                    .width(24)
                    .height(24)
                    .on_press(edit(Edit::StripColor(id.clone(), (*hex).into())))
                    .style(move |_, _| button::Style {
                        background: Some(Background::Color(c)),
                        border: Border {
                            color: if on { text_color() } else { border() },
                            width: if on { 3.0 } else { 1.0 },
                            radius: 12.0.into(),
                        },
                        ..button::Style::default()
                    }),
            )
        },
    );
    let mut symbols = vec![(
        tr("Auto"),
        mark.symbol.is_empty(),
        edit(Edit::StripSymbol(id.clone(), String::new())),
    )];
    symbols.extend(crate::icons::SYMBOLS.iter().map(|(key, name, _)| {
        (
            tr(name),
            mark.symbol == *key,
            edit(Edit::StripSymbol(id.clone(), (*key).into())),
        )
    }));
    card(
        "Farbe und Symbol",
        column![colors, segmented(symbols)].spacing(10),
    )
}

/// Ducking: this input gets quieter while another one is loud.
pub(super) fn duck(app: &App, i: usize) -> Element<'static, Message> {
    let d = app.duck.get(i).copied().unwrap_or_default();
    let off = Choice {
        id: String::new(),
        label: tr("Aus").to_string(),
    };
    let mut choices = vec![off.clone()];
    for (j, s) in app.strips.iter().enumerate().filter(|(j, _)| *j != i) {
        choices.push(Choice {
            id: j.to_string(),
            label: s.label.clone(),
        });
    }
    let current = d
        .trigger
        .and_then(|t| choices.iter().find(|c| c.id == t.to_string()).cloned())
        .unwrap_or(off);
    let line = |name: &'static str,
                range: std::ops::RangeInclusive<f32>,
                value: f32,
                unit: &'static str,
                step: f32,
                make: fn(usize, f32) -> Edit| {
        row![
            container(text(name).size(13).color(text_color())).width(150),
            ctl(app, range, value, step, move |v| edit(make(i, v))),
            container(
                text(format!("{value:.0} {unit}"))
                    .font(MONO)
                    .size(13)
                    .color(text_color())
            )
            .width(70)
            .align_right(Length::Fill),
        ]
        .spacing(10)
        .align_y(Vertical::Center)
    };
    let mut body = column![
        row![
            container(text("Auslöser").size(13).color(text_color())).width(150),
            pick_list(choices, Some(current), move |c| edit(Edit::DuckTrigger(
                i,
                c.id.parse().ok()
            )))
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Vertical::Center),
        hint("Wird leiser, sobald der gewählte Eingang spricht, z. B. Musik unter dem Mikrofon."),
    ]
    .spacing(8);
    if d.trigger.is_some() {
        body = body
            .push(line(
                "Schwelle",
                -80.0..=-10.0,
                d.threshold_db,
                "dB",
                1.0,
                Edit::DuckThreshold,
            ))
            .push(line(
                "Absenkung",
                0.0..=40.0,
                d.amount_db,
                "dB",
                1.0,
                Edit::DuckAmount,
            ))
            .push(line(
                "Einsatz",
                1.0..=500.0,
                d.attack_ms,
                "ms",
                1.0,
                Edit::DuckAttack,
            ))
            .push(line(
                "Rückkehr",
                20.0..=3000.0,
                d.release_ms,
                "ms",
                10.0,
                Edit::DuckRelease,
            ));
    }
    body.into()
}
