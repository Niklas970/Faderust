//! Stream Deck, log and self-test.

use super::*;
use iced::widget::column;

pub(super) fn deck_section(app: &App) -> Element<'_, Message> {
    let Some(deck) = &app.deck else {
        return hint("Lade …");
    };
    let Some(bundled) = &deck.bundled else {
        return hint("Dieses Faderust enthält kein Stream-Deck-Plugin.");
    };
    let label = if deck.refused {
        "Das Plugin ist zu alt und darf sich nicht mehr verbinden. Bitte aktualisieren:".to_string()
    } else if !deck.connected {
        "Stream Deck nicht verbunden. Plugin einrichten oder neu installieren:".to_string()
    } else if deck.update {
        format!(
            "Plugin {} → {bundled} {}",
            deck.installed.as_deref().unwrap_or("(alt)"),
            tr("verfügbar")
        )
    } else {
        format!(
            "Plugin {} {}",
            deck.installed.as_deref().unwrap_or(""),
            tr("ist aktuell")
        )
    };
    let action = if deck.connected && !deck.update {
        None
    } else if deck.connected || deck.refused {
        Some("Plugin aktualisieren")
    } else {
        Some("Plugin installieren")
    };
    let mut r = row![hint(label), space().width(Length::Fill)]
        .spacing(8)
        .align_y(Vertical::Center);
    if let Some(a) = action {
        r = r.push(btn(a, edit(Edit::InstallDeck), false));
    }
    column![r, error_text(&app.deck_error)].spacing(6).into()
}

pub(super) fn error_text(e: &str) -> Element<'static, Message> {
    if e.is_empty() {
        space().height(0).into()
    } else {
        text(e.to_string()).size(13).color(danger()).into()
    }
}

pub(super) fn log(app: &App) -> Element<'_, Message> {
    // As high as the window allows, so the buttons never fall off the bottom.
    let log_height = app
        .size_keep
        .map_or(390.0, |s| (s.height - 404.0).clamp(120.0, 390.0));
    let empty = match &app.log_text {
        None => Some("Lade …"),
        Some(t) if t.trim().is_empty() => Some("Noch nichts protokolliert."),
        // Nothing passes the filter or the search.
        Some(_) if app.log_view.text().trim().is_empty() => Some("Keine passenden Zeilen."),
        Some(_) => None,
    };
    let filters = crate::logview::Filter::EVERY
        .map(|f| (tr(f.label()), f == app.log_filter, Message::LogFilter(f)));
    let view: Element<'_, Message> = match empty {
        Some(t) => text(t).size(12).color(muted_color()).into(),
        None => iced::widget::text_editor(&app.log_view)
            .on_action(Message::LogAction)
            .size(12)
            .height(log_height)
            .padding(10)
            .style(|_, _| iced::widget::text_editor::Style {
                background: Background::Color(bg()),
                border: Border {
                    color: border(),
                    width: 1.0,
                    radius: 3.0.into(),
                },
                placeholder: muted_color(),
                value: text_color(),
                selection: Color { a: 0.4, ..accent() },
            })
            .into(),
    };
    let body = column![
        hint("Was Faderust gemeldet hat, das Neueste unten. „Kopieren“ nimmt nur die gezeigten Zeilen, „Alles kopieren“ das ganze Protokoll. Bei einem Fehler bitte in ein Issue einfügen."),
        row![
            btn("Aktualisieren", edit(Edit::Refresh), false),
            btn("Kopieren", edit(Edit::CopyLog), false),
            btn("Alles kopieren", edit(Edit::CopyLogAll), false),
            btn("Ordner öffnen", edit(Edit::OpenLogFolder), false),
        ]
        .spacing(8),
        row![
            text_input("Suchen …", &app.log_search).on_input(Message::LogSearch),
            segmented(filters.into()),
        ]
        .spacing(8)
        .align_y(Vertical::Center),
        view,
    ]
    .spacing(10);
    frame("Protokoll".into(), 900.0, false, body.into(), no_footer())
}

pub(super) fn selftest(app: &App) -> Element<'_, Message> {
    use faderust_core::selftest::Status;
    let mut body = column![
        error_line(app),
        hint("Prüft Geräte, Puffer, Fernsteuerung und Plugin. Der Bericht lässt sich in ein Issue kopieren."),
    ]
    .spacing(10);
    match &app.checks {
        None => body = body.push(hint("Prüfe …")),
        Some(checks) => {
            let problems = checks
                .iter()
                .filter(|c| matches!(c.status, Status::Warn | Status::Fail))
                .count();
            body = body.push(
                text(if problems == 0 {
                    "Alles in Ordnung".to_string()
                } else {
                    format!("{problems} {}", tr("Punkte brauchen einen Blick"))
                })
                .size(15)
                .color(if problems == 0 { signal() } else { amber() }),
            );
            for c in checks {
                let (mark, color) = match c.status {
                    Status::Ok => ("✓", signal()),
                    Status::Warn => ("!", amber()),
                    Status::Fail => ("✕", danger()),
                    Status::Info => ("i", muted_color()),
                };
                body = body.push(
                    row![
                        container(text(mark).size(14).font(BOLD).color(color)).width(20),
                        column![
                            text(c.title.clone())
                                .size(13)
                                .font(BOLD)
                                .color(text_color()),
                            text(c.detail.clone()).size(12).color(muted_color()),
                        ]
                        .spacing(2),
                    ]
                    .spacing(8),
                );
            }
        }
    }
    frame(
        "Selbsttest".into(),
        700.0,
        false,
        body.into(),
        row![
            btn("Nochmal prüfen", edit(Edit::Refresh), false),
            btn("Bericht kopieren", edit(Edit::CopyChecks), false),
        ]
        .spacing(8)
        .into(),
    )
}
