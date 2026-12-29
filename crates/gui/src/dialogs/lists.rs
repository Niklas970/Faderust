//! Presets, soundboard, help and the Windows sound dialog.

use super::*;
use iced::widget::column;

fn trigger_label(when: &str) -> String {
    match when.split_once(':') {
        Some(("app", exe)) => format!("{} {exe}", tr("Wenn Programm startet:")),
        Some(("device", name)) => format!("{} {name}", tr("Wenn verbunden:")),
        _ => tr("Nie"),
    }
}

/// Never, the programs playing now and the playback devices.
fn preset_triggers(app: &App) -> Vec<Choice> {
    let apps = app.apps_data.iter().flat_map(|a| &a.apps);
    let keys = std::iter::once(String::new())
        .chain(apps.map(|a| faderust_core::auto::app_key(&a.exe)))
        .chain(
            app.devs
                .outputs
                .iter()
                .map(|d| faderust_core::auto::device_key(&d.name)),
        );
    keys.map(|id| Choice {
        label: trigger_label(&id),
        id,
    })
    .collect()
}

pub(super) fn presets(app: &App) -> Element<'_, Message> {
    let triggers = preset_triggers(app);
    let mut list = column![].spacing(12);
    for p in &app.presets {
        let when = app.config_preset_trigger(p).unwrap_or_default();
        let mut choices = triggers.clone();
        // The chosen one stays listed while it is away.
        if !choices.iter().any(|c| c.id == when) {
            choices.push(Choice {
                label: trigger_label(&when),
                id: when.clone(),
            });
        }
        let current = choices.iter().find(|c| c.id == when).cloned();
        let name = p.clone();
        let auto = row![
            text(tr("Automatisch laden")).size(13).color(muted_color()),
            pick_list(choices, current, move |c| edit(Edit::PresetTrigger(
                name.clone(),
                c.id
            )))
            .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Vertical::Center);
        list = list.push(
            column![
                row![
                    container(text(p.clone()).size(14).color(text_color())).width(Length::Fill),
                    btn("Laden", edit(Edit::LoadPreset(p.clone())), true),
                    btn("Export", edit(Edit::ExportPreset(p.clone())), false),
                    btn("Löschen", edit(Edit::DeletePreset(p.clone())), false),
                ]
                .spacing(8)
                .align_y(Vertical::Center),
                auto,
            ]
            .spacing(6),
        );
    }
    let body = column![
        error_line(app),
        h3("Gespeicherte Presets"),
        list,
        btn("Preset importieren …", edit(Edit::ImportPreset), false),
        h3("Aktuelle Einstellung speichern"),
        row![
            text_input("Name", &app.new_preset)
                .on_input(|t| edit(Edit::NewPreset(t)))
                .on_submit(edit(Edit::SavePreset)),
            btn("Speichern", edit(Edit::SavePreset), true),
        ]
        .spacing(8),
        hint("Ein Preset merkt sich Fader, Stumm und Effekte aller Eingänge."),
    ]
    .spacing(10);
    frame("Presets".into(), 520.0, false, body.into(), no_footer())
}

pub(super) fn soundboard(app: &App) -> Element<'_, Message> {
    let mut list = column![].spacing(8);
    for (i, s) in app.sounds.iter().enumerate() {
        list = list.push(
            row![
                button(
                    text(s.name.clone())
                        .size(14)
                        .color(look_text(Look::Primary))
                )
                .width(Length::Fill)
                .padding([8, 14])
                .on_press(edit(Edit::SoundPlay(i)))
                .style(flat(Look::Primary)),
                btn("Entfernen", edit(Edit::SoundRemove(i)), false),
            ]
            .spacing(8)
            .align_y(Vertical::Center),
        );
    }
    let body = column![
        error_line(app),
        row![
            btn("Sounds hinzufügen …", edit(Edit::SoundAdd), false),
            btn("Alle stoppen", edit(Edit::SoundStop), false),
        ]
        .spacing(8),
        if app.sounds.is_empty() {
            hint("Noch keine Sounds. Füge WAV- oder MP3-Dateien hinzu.")
        } else {
            list.into()
        },
        hint(
            "Ein Klick spielt den Sound auf dem Streifen „Soundboard“. Dort stellst du Lautstärke und Ausgänge ein."
        ),
    ]
    .spacing(10);
    frame("Soundboard".into(), 520.0, false, body.into(), no_footer())
}

/// The first steps: what a new user does to hear something.
pub(super) fn help() -> Element<'static, Message> {
    let step = |n: u8, title: &'static str, body: &'static str| -> Element<'static, Message> {
        row![
            text(format!("{n}")).size(22).color(signal()).width(28),
            column![
                text(title).size(15).font(BOLD).color(text_color()),
                hint(body),
            ]
            .spacing(3)
            .width(Length::Fill),
        ]
        .spacing(10)
        .into()
    };
    let body = column![
        hint("Faderust mischt den Ton von Geräten und Programmen auf deine Ausgänge. So kommst du in einer Minute zum ersten Ton."),
        card(
            "Erste Schritte",
            column![
                step(1, "Ausgang wählen", "Unter Einstellungen → Audio mit „+ Ausgang“ deine Kopfhörer oder Lautsprecher aussuchen."),
                step(2, "Eingang hinzufügen", "Ebenfalls unter Einstellungen → Audio: „+ Eingang“ nimmt ein Mikrofon oder ein anderes Gerät auf den Streifen."),
                step(3, "Programme einschalten", "„+ Programm“ öffnet die Liste. Der Schalter „Über Faderust“ leitet den Ton eines Programms über Faderust. Dafür braucht es das Faderust Kabel (Einstellungen → Verbindungen)."),
                step(4, "Mischen", "Fader ziehen oder das Mausrad benutzen. MUTE schaltet stumm, A1 bis A3 wählen den Ausgang. Streifen lassen sich am Kopf verschieben."),
                step(5, "Merken", "Presets speichern deine Einstellung. Farben und Aussehen änderst du unter Einstellungen → Aussehen."),
            ]
            .spacing(14),
        ),
        card(
            "Wenn etwas nicht klappt",
            column![
                hint("Kein Ton von einem Programm: Schalter „Über Faderust“ prüfen und das Programm einmal neu abspielen."),
                hint("Bluetooth-Kopfhörer: im Freisprechmodus belegt Windows das Gerät. Dann Ausgang freigeben oder Anrufe auf ein anderes Gerät legen."),
                hint("Probleme melden: Einstellungen → System → Debug-Modus einschalten, dann liegt ein Protokoll und ein Selbsttest bereit, den du in ein Issue auf GitHub kopierst."),
            ]
            .spacing(8),
        ),
    ]
    .spacing(12);
    frame(
        "Erste Schritte".into(),
        640.0,
        false,
        body.into(),
        row![
            space().width(Length::Fill),
            btn("Los geht’s", close(), true)
        ]
        .into(),
    )
}

pub(super) fn windows(app: &App) -> Element<'_, Message> {
    let mut body = column![error_line(app)].spacing(10);
    match &app.win {
        None => body = body.push(hint("Lade …")),
        Some(w) if !w.supported => {
            body = body.push(hint(
                "Die Windows-Soundeinstellungen gibt es nur unter Windows.",
            ))
        }
        Some(w) => {
            for (title, list) in [("Wiedergabe", &w.playback), ("Aufnahme", &w.recording)] {
                body = body.push(h3(title));
                let choices: Vec<Choice> = list
                    .iter()
                    .map(|e| Choice {
                        id: e.id.clone(),
                        label: device_label(&e.name),
                    })
                    .collect();
                let pick = |label: &'static str, comm: bool| {
                    let current = list
                        .iter()
                        .find(|e| {
                            if comm {
                                e.is_default_communications
                            } else {
                                e.is_default
                            }
                        })
                        .and_then(|e| choices.iter().find(|c| c.id == e.id).cloned());
                    row![
                        container(text(label).size(13).color(text_color())).width(130),
                        pick_list(choices.clone(), current, move |c| edit(Edit::WinDefault(
                            c.id, comm
                        )))
                        .width(Length::Fill),
                    ]
                    .spacing(10)
                    .align_y(Vertical::Center)
                };
                body = body
                    .push(pick("Standardgerät", false))
                    .push(pick("Für Anrufe", true));
                for e in list {
                    let id = e.id.clone();
                    let badge = if e.is_default {
                        "  Standard"
                    } else if e.is_default_communications {
                        "  Anrufe"
                    } else {
                        ""
                    };
                    let mute_id = id.clone();
                    let muted = e.muted;
                    body = body.push(
                        row![
                            container(
                                text(format!("{}{badge}", device_label(&e.name)))
                                    .size(13)
                                    .color(text_color())
                            )
                            .width(230),
                            slider(0.0..=100.0, e.volume * 100.0, move |v| edit(
                                Edit::WinVolume(id.clone(), v)
                            )),
                            container(
                                text(format!("{} %", (e.volume * 100.0).round()))
                                    .font(MONO)
                                    .size(13)
                                    .color(text_color())
                            )
                            .width(54)
                            .align_right(Length::Fill),
                            button(text(if muted { "Stumm" } else { "Laut" }).size(12).color(
                                look_text(if muted { Look::Danger } else { Look::Secondary })
                            ))
                            .padding([4, 8])
                            .width(64)
                            .on_press(edit(Edit::WinMute(mute_id, !muted)))
                            .style(flat(if muted {
                                Look::Danger
                            } else {
                                Look::Secondary
                            })),
                        ]
                        .spacing(10)
                        .align_y(Vertical::Center),
                    );
                }
            }
            body = body.push(hint(
                "Faderust nimmt Geräte direkt ab. Der Windows-Standard bestimmt nur, wohin Programme ohne eigene Zuordnung spielen und welches Mikrofon sie nutzen.",
            ));
        }
    }
    frame(
        "Windows-Sound".into(),
        700.0,
        false,
        body.into(),
        row![btn("Aktualisieren", edit(Edit::Refresh), false),]
            .spacing(8)
            .into(),
    )
}
