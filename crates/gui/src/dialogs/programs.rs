//! The programs dialog.

use super::*;
use iced::widget::column;

/// A device for a pick list: shown by its label, identified by `id`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub(super) fn error_line(app: &App) -> Element<'static, Message> {
    if app.dialog_error.is_empty() {
        space().height(0).into()
    } else {
        text(app.dialog_error.clone())
            .size(13)
            .color(danger())
            .into()
    }
}

pub(super) fn apps(app: &App) -> Element<'_, Message> {
    let mut list = column![].spacing(8);
    match &app.apps_data {
        None => list = list.push(hint("Lade …")),
        Some(data) if !data.supported => {
            list = list.push(hint(
                "Ausgabegeräte pro Programm gibt es nur unter Windows.",
            ))
        }
        Some(data) => {
            if !data.devices.iter().any(|d| d.cable) {
                list = list.push(
                    container(
                        text("Noch kein Faderust Kabel. Mit „+ Eingang“ (Einstellungen → Audio) nimmt Faderust ein Programm direkt auf. Damit es dann nicht zusätzlich über die Boxen läuft, braucht es ein Gerät, das du nicht hörst: das Faderust Kabel (Einrichtung unter Einstellungen → Verbindungen).")
                            .size(13)
                            .color(text_color()),
                    )
                    .padding([10, 12])
                    .style(|_| container::Style {
                        border: Border {
                            color: accent(),
                            width: 1.0,
                            radius: 3.0.into(),
                        },
                        ..container::Style::default()
                    }),
                );
            }
            for cable in app.unused_cables() {
                list = list.push(
                    row![
                        text(format!(
                            "{} {}",
                            device_label(&cable),
                            tr("wird von keinem Eingang genutzt.")
                        ))
                        .size(13)
                        .color(text_color()),
                        space().width(Length::Fill),
                        btn(
                            "Als Eingang anlegen",
                            edit(Edit::AppInput(cable.clone(), device_label(&cable))),
                            true
                        ),
                    ]
                    .spacing(8)
                    .align_y(Vertical::Center),
                );
            }
            let quiet = app.quiet_cable();
            let cfg = app.config();
            // Programs playing now, then programs that are inputs but silent.
            let mut rows: Vec<(String, String, Vec<u32>)> = data
                .apps
                .iter()
                .map(|a| {
                    (
                        format!("app:{}", a.exe.to_lowercase()),
                        a.name.clone(),
                        a.pids.clone(),
                    )
                })
                .collect();
            for i in &cfg.inputs {
                let device = i.device.to_lowercase();
                if device.starts_with("app:") && !rows.iter().any(|r| r.0 == device) {
                    rows.push((device, i.label.clone(), vec![]));
                }
            }
            // Switched on first, then by name.
            let on_of = |device: &str| {
                cfg.inputs
                    .iter()
                    .any(|i| i.device.eq_ignore_ascii_case(device))
            };
            rows.sort_by_key(|r| (!on_of(&r.0), r.1.to_lowercase()));
            let total = rows.len();
            let on_count = rows.iter().filter(|r| on_of(&r.0)).count();
            let needle = app.apps_filter.trim().to_lowercase();
            let mut lines: Vec<Element<'_, Message>> = vec![];
            for (device, name, pids) in rows {
                let on = on_of(&device);
                if (app.apps_only_on && !on)
                    || (!needle.is_empty() && !name.to_lowercase().contains(&needle))
                {
                    continue;
                }
                let closed = pids.is_empty();
                let toggle = {
                    let (device, name, pids) = (device.clone(), name.clone(), pids.clone());
                    let cable = quiet.as_ref().map(|q| q.id.clone());
                    switch(on, move |v| {
                        edit(if v {
                            Edit::ProgramOn(
                                device.clone(),
                                name.clone(),
                                pids.clone(),
                                cable.clone(),
                            )
                        } else {
                            Edit::ProgramOff(device.clone(), pids.clone())
                        })
                    })
                };
                let status = if closed {
                    text(tr("beendet")).size(12).color(muted_color())
                } else {
                    text(tr("läuft")).size(12).color(signal())
                };
                lines.push(
                    container(
                        row![
                            toggle,
                            text(name)
                                .size(14)
                                .font(if on { BOLD } else { iced::Font::DEFAULT })
                                .color(text_color())
                                .width(Length::Fill),
                            status,
                        ]
                        .spacing(14)
                        .align_y(Vertical::Center),
                    )
                    .padding([8, 4])
                    .width(Length::Fill)
                    .style(|_| container::Style {
                        border: Border {
                            color: border(),
                            width: 0.0,
                            radius: 0.0.into(),
                        },
                        ..container::Style::default()
                    })
                    .into(),
                );
            }
            if quiet.is_none() && !data.apps.is_empty() {
                list = list.push(
                    row![
                        hint(
                            "Ohne ein Faderust Kabel hörst du ein aufgenommenes Programm doppelt."
                        ),
                        space().width(Length::Fill),
                        btn("Faderust Kabel einrichten", edit(Edit::UsbSetup), true),
                    ]
                    .spacing(8)
                    .align_y(Vertical::Center),
                );
            }
            list = list.push(
                row![
                    text_input("Programm suchen …", &app.apps_filter)
                        .on_input(|t| edit(Edit::AppsFilter(t))),
                    segmented(vec![
                        (tr("Alle"), !app.apps_only_on, edit(Edit::AppsOnlyOn(false))),
                        (
                            format!("{} ({on_count})", tr("Eingeschaltet")),
                            app.apps_only_on,
                            edit(Edit::AppsOnlyOn(true)),
                        ),
                    ]),
                ]
                .spacing(10)
                .align_y(Vertical::Center),
            );
            if lines.is_empty() {
                lines.push(hint(if total == 0 {
                    "Gerade spielt kein Programm Ton ab. Starte die Wiedergabe und tippe auf „Aktualisieren“."
                } else {
                    "Kein Programm gefunden."
                }));
            }
            list = list.push(card("Programme", column(lines).spacing(2)));
        }
    }
    let body = column![
        error_line(app),
        list,
        hint("Eingeschaltet wird ein Programm auf das stille Faderust Kabel gestellt und als Eingang aufgenommen; ausgeschaltet geht es zurück auf Windows-Standard. Manche Programme übernehmen das erst nach einem Neustart."),
    ]
    .spacing(16);
    frame(
        "Programme".into(),
        560.0,
        false,
        body.into(),
        row![btn("Aktualisieren", edit(Edit::Refresh), false),]
            .spacing(8)
            .into(),
    )
}
