//! The settings window.

use super::*;
use iced::widget::column;

pub(super) fn settings(app: &App) -> Element<'_, Message> {
    let Some(draft) = &app.draft else {
        return frame(
            "Einstellungen".into(),
            720.0,
            true,
            hint("Lade …"),
            no_footer(),
        );
    };
    let device_choices = |list: &[faderust_core::Device], current: &str| -> (Vec<Choice>, Choice) {
        let mut choices: Vec<Choice> = list
            .iter()
            .map(|d| Choice {
                id: d.name.clone(),
                label: device_label(&d.name),
            })
            .collect();
        let lower = current.to_lowercase();
        let selected = list
            .iter()
            .find(|d| d.id == current)
            .or_else(|| list.iter().find(|d| d.name.to_lowercase().contains(&lower)))
            .map(|d| Choice {
                id: d.name.clone(),
                label: device_label(&d.name),
            })
            .unwrap_or(Choice {
                id: current.to_string(),
                label: device_label(current),
            });
        // A configured device that is unplugged right now stays selectable.
        if !choices.contains(&selected) {
            choices.insert(0, selected.clone());
        }
        (choices, selected)
    };
    let arrow = |label: &'static str, msg: Option<Message>| {
        let b = button(text(label).size(13).color(text_color()))
            .padding([4, 8])
            .style(flat(Look::Secondary));
        match msg {
            Some(m) => b.on_press(m),
            None => b,
        }
    };
    let program = |d: &str| d.starts_with("app:");
    let last_dev = draft.inputs.iter().rposition(|i| !program(&i.device));
    let first_dev = draft.inputs.iter().position(|i| !program(&i.device));
    let mut inputs = column![].spacing(8);
    for (i, input) in draft.inputs.iter().enumerate() {
        if program(&input.device) {
            continue;
        }
        let (choices, current) = device_choices(&app.devs.inputs, &input.device);
        let prev = draft.inputs[..i].iter().rposition(|x| !program(&x.device));
        let next = draft.inputs[i + 1..]
            .iter()
            .position(|x| !program(&x.device))
            .map(|p| p + i + 1);
        inputs = inputs.push(
            row![
                text_input("Name", &input.label)
                    .on_input(move |t| edit(Edit::InLabel(i, t)))
                    .width(140),
                pick_list(choices, Some(current), move |c| edit(Edit::InDevice(
                    i, c.id
                )))
                .width(Length::Fill),
                arrow(
                    "↑",
                    (first_dev != Some(i)).then(|| edit(Edit::InMove(
                        i,
                        prev.map_or(0, |p| p as isize - i as isize)
                    )))
                ),
                arrow(
                    "↓",
                    (last_dev != Some(i)).then(|| edit(Edit::InMove(
                        i,
                        next.map_or(0, |n| n as isize - i as isize)
                    )))
                ),
                btn("✕", edit(Edit::InRemove(i)), false),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        );
    }
    let mut outputs = column![].spacing(8);
    let n_out = draft.outputs.len();
    for (o, output) in draft.outputs.iter().enumerate() {
        let (choices, current) = device_choices(&app.devs.outputs, &output.device);
        let release = RELEASE
            .iter()
            .find(|(s, _)| *s == output.release_secs)
            .copied()
            .unwrap_or((output.release_secs, "Andere"));
        outputs = outputs.push(
            row![
                text_input("Name", &output.label)
                    .on_input(move |t| edit(Edit::OutLabel(o, t)))
                    .width(120),
                pick_list(choices, Some(current), move |c| edit(Edit::OutDevice(
                    o, c.id
                )))
                .width(Length::Fill),
                text_input("ms", &output.buffer_ms.to_string())
                    .on_input(move |t| edit(Edit::OutBuffer(o, t)))
                    .width(54),
                pick_list(
                    RELEASE.iter().map(|(_, n)| *n).collect::<Vec<_>>(),
                    Some(release.1),
                    move |n| edit(Edit::OutRelease(
                        o,
                        RELEASE
                            .iter()
                            .find(|(_, x)| *x == n)
                            .map_or(30, |(s, _)| *s)
                    ))
                ),
                arrow("←", (o > 0).then(|| edit(Edit::OutMove(o, -1)))),
                arrow("→", (o + 1 < n_out).then(|| edit(Edit::OutMove(o, 1)))),
                btn("✕", edit(Edit::OutRemove(o)), false),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        );
    }
    let cable_section: Element<'_, Message> = match &app.usb {
        None => hint("Lade …"),
        Some(u) if !u.supported => hint("Das Faderust Kabel gibt es nur unter Windows."),
        Some(u) => {
            let mut col = column![hint(
                "Virtuelle Kabel für Programm-Mikro und Programme, die du nicht über die Boxen hören willst. Faderust stellt sie selbst als USB-Soundgerät bereit, ohne zusätzliche Treiber-Apps. Einmalige Einrichtung, dafür sind Administratorrechte nötig.",
            )]
            .spacing(10);
            if !u.installed {
                col = col.push(btn(
                    if app.usb_busy {
                        "Richte ein …"
                    } else {
                        "Faderust Kabel einrichten"
                    },
                    edit(Edit::UsbSetup),
                    true,
                ));
            } else {
                let count = u.count.clamp(1, 4) as u8;
                col = col
                    .push(
                        check(u.running)
                            .label(tr("Faderust Kabel verwenden"))
                            .on_toggle(|v| edit(Edit::UsbEnable(v))),
                    )
                    .push(
                        row![
                            text("Anzahl Kabel").size(13).color(text_color()),
                            pick_list([1u8, 2, 3, 4], Some(count), |n| edit(Edit::UsbCount(n))),
                            space().width(Length::Fill),
                            btn(
                                if app.usb_busy {
                                    "Arbeite …"
                                } else {
                                    "Reparieren"
                                },
                                edit(Edit::UsbRepair),
                                false
                            ),
                            btn("Entfernen", edit(Edit::UsbRemove), false),
                        ]
                        .spacing(12)
                        .align_y(Vertical::Center),
                    );
                if u.running {
                    col = col.push(
                        text(
                            u.attached
                                .iter()
                                .enumerate()
                                .map(|(i, on)| {
                                    format!(
                                        "Faderust Kabel{}: {}",
                                        if i == 0 {
                                            String::new()
                                        } else {
                                            format!(" {}", i + 1)
                                        },
                                        if *on {
                                            "verbunden"
                                        } else {
                                            "verbinde mit Windows …"
                                        }
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("\n"),
                        )
                        .size(12)
                        .color(muted_color()),
                    );
                }
            }
            col.into()
        }
    };
    let debug_card = {
        let mut c = column![
            check(app.prefs.debug)
                .label(tr("Messungen, Selbsttest und Protokoll einschalten"))
                .on_toggle(|v| edit(Edit::Debug(v))),
            hint("Aus spart Leistung: dann laufen keine Messungen (CPU je Thread, Kabel, Zeiten) und es werden keine Zeilen dafür geschrieben."),
        ]
        .spacing(8);
        if app.prefs.debug {
            c = c.push(
                row![
                    hint("Prüft Geräte, Puffer, Fernsteuerung und Plugin."),
                    space().width(Length::Fill),
                    btn("Starten", Message::Open(Some(Dialog::Selftest)), false),
                    btn("Protokoll", Message::Open(Some(Dialog::Log)), false),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
            );
        }
        card("Debug-Modus", c)
    };
    let test_card = {
        let build = faderust_core::update::own_build();
        let mine = if build.is_empty() {
            format!(
                "{} {}",
                tr("Dieses Faderust ist ein Release:"),
                env!("CARGO_PKG_VERSION")
            )
        } else {
            let name = faderust_core::update::own_name();
            let label = if name.is_empty() {
                build.to_string()
            } else {
                format!("{name} ({build})")
            };
            format!("{} {}", tr("Dieses Faderust ist ein Test-Build:"), label)
        };
        let mut c = column![
            check(app.prefs.test_channel)
                .label(tr("Testversionen: Updates auch von Test-Builds"))
                .on_toggle(|v| edit(Edit::TestChannel(v))),
            hint("Ein Test-Build ist der Stand von main vor dem Release. Er entsteht nach jedem Merge automatisch in GitHub (Actions, „Test build“). Faderust sucht alle 30 min im Hintergrund und lädt den neuesten schon herunter, mit „Jetzt suchen“ sofort."),
            hint(mine),
        ]
        .spacing(8);
        if app.prefs.test_channel {
            let latest = app.test_builds.iter().find(|b| b.tag == "main");
            c = c.push(match latest {
                Some(b) => hint(format!("{} {}", tr("Neueste Testversion:"), b)),
                None => hint("Noch keine Testversion geladen: „Jetzt suchen“ fragt nach."),
            });
            let found = match &app.update {
                Some(u) => format!("{} {}", tr("Gefunden:"), u.label()),
                None => tr("Kein neueres Build gefunden.").to_string(),
            };
            let mut line = row![hint(found), space().width(Length::Fill)]
                .spacing(8)
                .align_y(Vertical::Center);
            if app.update.is_some() && !app.updating {
                line = line.push(btn("Installieren", Message::InstallUpdate, true));
            }
            c = c.push(line.push(btn("Jetzt suchen", Message::CheckUpdate, false)));
        }
        card("Testversionen", c)
    };
    let start_card = card(
        "Start und Tray",
        opts(vec![
            opt(
                "Einblendung bei Stream Deck",
                "Kurze Anzeige am Bildschirmrand, wenn du am Stream Deck drehst.",
                !app.prefs.osd_off,
                |v| edit(Edit::Osd(v)),
            ),
            opt(
                "Mit Windows starten",
                "Faderust startet beim Anmelden im Tray, ohne Fenster.",
                app.autostart,
                |v| edit(Edit::Autostart(v)),
            ),
            opt(
                "Kleiner Mixer neben der Taskbar",
                "Ein Klick auf das Tray-Symbol öffnet einen kleinen Mixer.",
                app.prefs.tray_popup,
                |v| edit(Edit::TrayPopup(v)),
            ),
            opt(
                "Soundboard",
                "Zeigt das Soundboard oben in der Leiste.",
                app.prefs.soundboard,
                |v| edit(Edit::Soundboard(v)),
            ),
        ]),
    );
    let hide = HIDE_AFTER
        .iter()
        .map(|h| {
            (
                h.to_string(),
                app.hide_after == *h,
                edit(Edit::HideAfter(h)),
            )
        })
        .collect();
    let hide_card = card(
        "Stille Programme ausblenden",
        column![
            segmented(hide),
            hint("„Beendete“ blendet nur Programme aus, die geschlossen sind. Stille, aber geöffnete bleiben sichtbar."),
        ]
        .spacing(8),
    );
    let help_card = card(
        "Hilfe",
        column![
            hint("Die ersten Schritte noch einmal anzeigen."),
            btn("Erste Schritte", Message::Open(Some(Dialog::Help)), false),
            hint("„Fehler melden“ kopiert Version, Selbsttest und das Ende des Protokolls und öffnet GitHub. Vor dem Absenden durchlesen: Gerätenamen stehen darin."),
            btn("Fehler melden", edit(Edit::ReportProblem), false),
        ]
        .spacing(8),
    );
    let out_choices: Vec<Choice> = draft
        .outputs
        .iter()
        .enumerate()
        .map(|(o, m)| Choice {
            id: o.to_string(),
            label: m.label.clone(),
        })
        .collect();
    let chosen = out_choices
        .get(app.record_output)
        .or(out_choices.first())
        .cloned();
    let record_row: Element<'_, Message> = match &app.recording {
        Some((recorder, label)) => row![
            text(format!(
                "{} {label} · {}",
                tr("Aufnahme läuft:"),
                crate::clock(recorder.elapsed())
            ))
            .size(13)
            .color(danger()),
            btn("Aufnahme stoppen", edit(Edit::RecordStop), true),
        ]
        .spacing(12)
        .align_y(Vertical::Center)
        .into(),
        None => row![
            pick_list(out_choices, chosen, |c| edit(Edit::RecordOutput(
                c.id.parse().unwrap_or(0)
            )))
            .width(Length::Fill),
            btn("Aufnahme starten", edit(Edit::RecordStart), false),
        ]
        .spacing(8)
        .align_y(Vertical::Center)
        .into(),
    };
    let record_card = card(
        "Aufnahme",
        column![
            hint("Schreibt alles, was auf einem Ausgang läuft, als WAV in den Ordner Musik → Faderust. Frag alle, bevor du Gespräche mitschneidest."),
            record_row,
            btn("Ordner öffnen", edit(Edit::RecordFolder), false),
        ]
        .spacing(8),
    );
    let lang_now = app.lang();
    let lang_card = card(
        "Sprache",
        segmented(vec![
            ("Deutsch".into(), lang_now == "de", edit(Edit::Lang("de"))),
            ("English".into(), lang_now == "en", edit(Edit::Lang("en"))),
        ]),
    );
    let tab = app.devices_tab;
    let pages = [
        (0u8, "Audio"),
        (3, "Aussehen"),
        (1, "Verbindungen"),
        (2, "System"),
    ];
    let sidebar = pages
        .iter()
        .fold(column![].spacing(4), |c, &(n, name)| {
            let on = tab == n;
            c.push(
                button(
                    text(name)
                        .size(14)
                        .color(if on { text_color() } else { muted_color() }),
                )
                .width(Length::Fill)
                .padding([8, 14])
                .on_press(edit(Edit::DevicesTab(n)))
                .style(move |_, status| button::Style {
                    background: (on || matches!(status, button::Status::Hovered))
                        .then(|| Background::Color(panel_2())),
                    text_color: text_color(),
                    border: Border {
                        radius: 7.0.into(),
                        ..Border::default()
                    },
                    ..button::Style::default()
                }),
            )
        })
        .width(170);
    let content: Element<'_, Message> = match tab {
        1 => row![
            cards(
                1,
                vec![
                    card("Faderust Kabel", cable_section),
                    card("Stream Deck", deck_section(app)),
                ]
            ),
            cards(
                1,
                vec![
                    card("Programm-Mikro", mic_section(app)),
                    card("Ton von anderem Rechner", net_section(app)),
                ]
            ),
        ]
        .spacing(12)
        .align_y(Vertical::Top)
        .into(),
        2 => row![
            cards(1, vec![lang_card, start_card, hide_card, help_card]),
            cards(1, vec![test_card, debug_card]),
        ]
        .spacing(12)
        .align_y(Vertical::Top)
        .into(),
        3 => appearance(app),
        _ => row![cards(
            3,
            vec![
                card(
                    "Eingänge",
                    column![inputs, btn("+ Eingang", edit(Edit::InAdd), false)].spacing(10),
                ),
                card(
                    "Ausgänge",
                    column![outputs, btn("+ Ausgang", edit(Edit::OutAdd), false)].spacing(10),
                ),
                record_card,
            ]
        ),]
        .into(),
    };
    let body = column![
        error_line(app),
        row![sidebar, content].spacing(24).align_y(Vertical::Top),
    ]
    .spacing(12);
    frame(
        "Einstellungen".into(),
        1180.0,
        true,
        body.into(),
        hint("Änderungen werden automatisch gespeichert."),
    )
}

/// "Programm-Mikro": an output on a virtual cable, so Discord, Teams & co.
/// get Faderust's microphone mix by recording the cable's other end.
/// Pairing with senders on other computers (the network input).
pub(super) fn net_section(app: &App) -> Element<'_, Message> {
    use faderust_core::net::pair;
    let mut col = column![hint(
        "Ton von einem anderen Rechner im Heimnetz (Linux, Mac, Windows) als Eingang. Auf dem anderen Rechner läuft faderust-send; es findet diesen PC selbst. Gekoppelt wird einmal mit einem Code, danach nimmt Faderust nur noch Ton von gekoppelten Geräten an. Der Ton wird verschlüsselt, der Code wird per SPAKE2 geprüft.",
    )]
    .spacing(10);
    match pair::pairing() {
        Some((code, left)) => {
            col = col
                .push(
                    text(format!("{} {}", &code[..3], &code[3..]))
                        .size(34)
                        .font(BOLD)
                        .color(signal()),
                )
                .push(hint(format!(
                    "{} {left} s. {}",
                    tr("Gibt diesen Code in faderust-send ein, noch"),
                    tr("Fünf falsche Eingaben beenden das Koppeln.")
                )))
                .push(btn("Koppeln beenden", edit(Edit::NetPairStop), false));
        }
        None => {
            col = col.push(btn("Koppeln starten", edit(Edit::NetPair), true));
        }
    }
    if !app.net_error.is_empty() {
        col = col.push(
            text(app.net_error.clone())
                .size(12)
                .color(Color::from_rgb(1.0, 0.45, 0.35)),
        );
    }
    let paired = pair::paired();
    if paired.is_empty() {
        col = col.push(hint("Noch kein Gerät gekoppelt."));
    } else {
        for (token, name) in paired {
            col = col.push(
                row![
                    text(name).size(13).color(text_color()),
                    space().width(Length::Fill),
                    btn("Pause / Weiter", edit(Edit::NetMedia(token.clone())), false),
                    btn("Entfernen", edit(Edit::NetUnpair(token)), false),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
            );
        }
    }
    col.into()
}

pub(super) fn mic_section(app: &App) -> Element<'_, Message> {
    if let Some(device) = &app.mic_device {
        return column![
            text(tr("Programm-Mikro angelegt."))
                .size(13)
                .font(BOLD)
                .color(signal()),
            hint(format!(
                "{} {}. {}",
                tr("Wähle in Discord, Teams usw. als Mikrofon"),
                device_label(device),
                tr("Die Spalte „Programm-Mikro“ bestimmt, was dort ankommt.")
            )),
            check(app.mic_default)
                .label(tr("Als Windows-Mikrofon für Anrufe setzen"))
                .on_toggle(|v| edit(Edit::MicDefault(v))),
        ]
        .spacing(6)
        .into();
    }
    if app.mic_cable().is_some() {
        return row![
            btn("+ Programm-Mikro", edit(Edit::MicAdd), false),
            hint("Ausgang auf einem virtuellen Kabel, den Programme als Mikrofon nutzen"),
        ]
        .spacing(10)
        .align_y(Vertical::Center)
        .into();
    }
    hint(if app.has_cable() {
        "Für ein Programm-Mikro (Discord, Teams …) braucht es ein freies virtuelles Kabel. Alle Kabel sind schon belegt: erhöhe die Anzahl unter „Faderust Kabel“."
    } else {
        "Für ein Programm-Mikro (Discord, Teams …) braucht es ein virtuelles Kabel."
    })
}
