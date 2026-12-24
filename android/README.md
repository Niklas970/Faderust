# Faderust Send für Android

Sendet, was das Handy abspielt, verschlüsselt an den Netzwerk-Eingang von Faderust. Ab Android 10, nur 64-Bit-Geräte (arm64).

1. `faderust-send-android.apk` aus dem Workflow „Android“ laden (GitHub-Anmeldung nötig) und installieren.
2. In Faderust: Einstellungen → Verbindungen → Ton von einem anderen Computer → Koppeln starten.
3. In der App „PC suchen“, den Code eingeben, „Koppeln“, dann „Ton senden“ und die Aufnahme erlauben.

Manche Apps sperren die Aufnahme ihres Tons (z. B. einige Streamingdienste, Anrufe); sie bleiben stumm. Das Handy spielt den Ton weiter selbst ab. Die APK ist mit einem Wegwerf-Schlüssel signiert: Vor einem Update muss die alte App deinstalliert und neu gekoppelt werden.

Selbst bauen: `ANDROID_NDK_HOME=… android/build.sh` (Android SDK 35, NDK, Gradle ab 8.13, `rustup target add aarch64-linux-android`).

Der Netzwerk-Teil ist Rust (`crates/android`) und nutzt dasselbe Koppeln und Paketformat wie `faderust-send`.
