# Faderust Send für Android

Sendet, was das Handy abspielt, verschlüsselt an den Netzwerk-Eingang von Faderust. Ab Android 10, nur 64-Bit-Geräte (arm64).

1. `faderust-send-android.apk` aus dem Workflow „Android“ laden (GitHub-Anmeldung nötig) und installieren.
2. In Faderust: Einstellungen → Verbindungen → Ton von einem anderen Computer → Koppeln starten.
3. In der App „PC suchen“, den Code eingeben, „Koppeln“, dann „Ton senden“ und die Aufnahme erlauben.

In der App: „Handy-Ton“ oder „Mikrofon“ wählen, auf Wunsch „Beim Öffnen sofort senden“. In den Schnelleinstellungen gibt es die Kachel „Faderust Send“ zum Starten und Stoppen.

Manche Apps sperren die Aufnahme ihres Tons (z. B. einige Streamingdienste, Anrufe); sie bleiben stumm. Das Handy spielt den Ton weiter selbst ab. Beim Öffnen fragt die App bei GitHub nach einer neueren Version.

## Signieren (einmalig)

Ohne eigenen Schlüssel ist jede APK anders signiert, und vor einem Update muss die alte App deinstalliert werden. Schlüssel erzeugen (fragt nach einem Passwort) und als zwei Secrets im Repo ablegen:

```sh
keytool -genkeypair -keystore faderust.jks -alias faderust -keyalg RSA -keysize 4096 -validity 10000 -dname CN=Faderust
base64 -w0 faderust.jks | gh secret set ANDROID_KEYSTORE -R Niklas970/faderust
gh secret set ANDROID_KEYSTORE_PASSWORD -R Niklas970/faderust
```

`faderust.jks` und das Passwort sicher aufbewahren (z. B. Passwort-Manager), nie ins Repo legen. Danach liefern die Workflows „Android“ (auf `main`) und „Release“ eine APK, die sich über die alte installieren lässt.

Selbst bauen: `ANDROID_NDK_HOME=… android/build.sh` (Android SDK 35, NDK, Gradle ab 8.13, `rustup target add aarch64-linux-android`).

Der Netzwerk-Teil ist Rust (`crates/android`) und nutzt dasselbe Koppeln und Paketformat wie `faderust-send`.
