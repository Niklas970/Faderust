## What's new in 0.8.12

- **Recording:** save what an output plays as a WAV file (24 bit), with running time and "Open folder".
- **Stream Deck plugin 0.3.12:** new "Faderust Seite" page, keys for pause / play and recording (start / stop), larger icons and uniform symbols in the action list. After updating the plugin, delete the old "Faderust" page on your Stream Deck.
- **One settings window** instead of "Devices" and "Design", much simpler.
- **Desk:** clearer symbols on the strips, pause / play on the network strip, **+ Input** and **+ Output**.
- **Tray menu:** mute inputs and load presets.
- **Second device in faderust-send:** it arrives as its own input "Network 2" (UDP 6983). On Linux the sender can create two virtual outputs for that.
- **faderust-send:** its own title bar and logo, resume works reliably after pause, long device names fit.
- **Network sound** is now protected against recorded packets being played again.
- **Report a problem:** a button under Settings → System prepares the report for GitHub.

## Installation

Download and run `Faderust_*_x64-setup.exe` (no admin rights needed). SmartScreen warns because the setup is not signed: "More info" → "Run anyway". If you already have Faderust, the update arrives inside the app. The same program is also there as `Faderust_*_x64.msi` (per user, same folder; the in-app updater keeps using the setup).

`faderust-send` needs no unpacking. Windows: download `faderust-send-windows-x86_64.exe` and run it. Linux: download `faderust-send-linux-x86_64`, allow it to run once (`chmod +x faderust-send-linux-x86_64`, or in the file properties) and start it. Update both sides.

Stream Deck (optional): double-click `com.niklas970.faderust.streamDeckPlugin`, or after the update click "Update plugin" under Settings → Connections in Faderust.

All features and a guide are in the [README](https://github.com/Niklas970/faderust#readme). Please report bugs as an [issue](https://github.com/Niklas970/faderust/issues).

---

<details>
<summary><b>Deutsch</b> (zum Aufklappen)</summary>

## Neu in 0.8.12

- **Aufnahme:** speichert, was ein Ausgang spielt, als WAV-Datei (24 Bit), mit Laufzeit und „Ordner öffnen“.
- **Stream-Deck-Plugin 0.3.12:** neue Seite „Faderust Seite“, Tasten für Pause / Weiter und Aufnahme (Start / Stopp), größere Symbole und einheitliche Zeichen in der Aktionsliste. Nach dem Plugin-Update die alte Seite „Faderust“ im Stream Deck löschen.
- **Ein Einstellungsfenster** statt „Geräte“ und „Design“, deutlich schlichter.
- **Pult:** klarere Symbole an den Streifen, Pause / Weiter am Netzwerk-Streifen, **+ Eingang** und **+ Ausgang**.
- **Tray-Menü:** Eingänge stumm schalten und Presets laden.
- **Zweites Gerät in faderust-send:** kommt als eigener Eingang „Netzwerk 2“ an (UDP 6983). Unter Linux kann der Sender dafür zwei virtuelle Ausgänge anlegen.
- **faderust-send:** eigene Titelleiste mit Logo, Weiter nach Pause klappt zuverlässig, lange Gerätenamen passen.
- **Netzwerk-Ton** ist jetzt dagegen geschützt, dass mitgeschnittene Pakete erneut abgespielt werden.
- **Fehler melden:** ein Knopf unter Einstellungen → System bereitet den Bericht für GitHub vor.

## Installation (DE)

Das Setup `Faderust_*_x64-setup.exe` herunterladen und starten (keine Admin-Rechte nötig). SmartScreen warnt, weil das Setup nicht signiert ist: „Weitere Informationen“ → „Trotzdem ausführen“. Wer Faderust schon hat, bekommt das Update in der App. Dasselbe Programm gibt es auch als `Faderust_*_x64.msi` (pro Benutzer, gleicher Ordner; die App aktualisiert sich weiter über das Setup).

`faderust-send` muss nicht entpackt werden. Windows: `faderust-send-windows-x86_64.exe` herunterladen und starten. Linux: `faderust-send-linux-x86_64` herunterladen, einmal ausführbar machen (`chmod +x faderust-send-linux-x86_64` oder in den Dateieigenschaften) und starten. Beide Seiten aktualisieren.

Stream Deck (optional): das Plugin `com.niklas970.faderust.streamDeckPlugin` doppelt anklicken, oder nach dem Update unter Einstellungen → Verbindungen „Plugin aktualisieren“ wählen.

Alle Funktionen und eine Anleitung stehen in der [README](https://github.com/Niklas970/faderust/blob/main/README.de.md). Fehler bitte als [Issue](https://github.com/Niklas970/faderust/issues) melden.

</details>
