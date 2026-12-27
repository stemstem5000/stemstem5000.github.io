# Home

Der Startbildschirm der Apps: führt zu ihnen und enthält, was für alle gilt (Konto, Zugang, Einladungen, Feedback,
Neuigkeiten, Adminbereich).

**Website:** https://stemstem5000.github.io/

In Rust geschrieben: eine kleine [Leptos](https://leptos.dev)-Seite, die als WebAssembly
im Browser läuft und mit [Trunk](https://trunk-rs.github.io/trunk/) gebaut wird.

## Admin

Den Adminbereich (`#admin` im Hub; dieselbe Adresse in einer App leitet hierher) sehen nur die Konten in
`ADMINS` (`crates/spaces/core/src/account.rs`). Der Hub öffnet dafür das Konto mit dem
Schlüssel des Geräts. Das hält Neugierige ab; eine Sperre ist es nicht, denn jeder Token kann das
Daten-Repository über GitHub direkt lesen und ändern.

- **Konten** (`users/`): wer ein Konto hat, wie es sich anmeldet und wann es sich zuletzt geändert hat.
- **Bereiche**: alle Bereiche aller Apps im Daten-Repository, pro App mit letzter Änderung und dem
  Konto, das sie gemacht hat. Namen sind verschlüsselt und erscheinen nur bei Bereichen aus dem eigenen Konto. Lesbare
  Namen aus älteren Dateien entfernt die Seite beim Öffnen.
- **Zugang geben**: persönliche Zugangslinks, ein Token pro Person, ohne Ablaufdatum. Der Link öffnet den Hub,
  der den Zugang für alle Apps speichert.

Vergessene Bereiche und Konten lassen sich löschen und unter «Gelöschte anzeigen» wiederherstellen. Gelesen wird mit
dem Zugang dieses Geräts. Die Apps stehen in `SPACE_APPS` in `web/src/main.rs`; ihre Einstellungen
(`SPACE_APP`) liegen im `core` jeder App.

Wer keinen Zugang hat, fragt unter «Anmelden» danach: Es entsteht ein Link mit Name und Nachricht, den die Person
dem Admin schickt. Öffnet der Admin ihn, erscheint die Anfrage im Adminbereich, der Name ist schon eingetragen.

## Ohne Verbindung

Ein Service Worker (`shared/sw.js`, derselbe wie in den Apps) hält die Startseite mit den App-Symbolen auf dem Gerät.
Er liegt an der Wurzel der Website, also über den Apps: Adressen in ihren Ordnern lässt er durch, jede App hat ihren
eigenen. Feedback, Adminbereich und Anmelden brauchen eine Verbindung. Er läuft unter `127.0.0.1`, nicht unter
`localhost`.

## Einladungen

Wartet eine Einladung zu einem Bereich irgendeiner App, steht sie zuoberst im Hub, mit «Annehmen» und
«Ablehnen». Wie sie funktioniert, steht in [`spaces`](../../crates/spaces#einladungen).

## Online oder lokal

Ohne Anmeldung arbeitet jede App lokal mit einer Datei; ihr Startbildschirm zeigt oben, wie man sich anmeldet
(`#anmelden/<app>`, führt danach in die App zurück) oder einen Zugang anfragt (`#zugang`). Angemeldet sind
Kochen, Backen und Einkaufen immer online: Ihre Daten sind nicht heikel und zum Teilen da. Dateien und Kopien lassen sich
dort trotzdem öffnen. Budget und Finanzen haben unter `#einstellungen` einen Schalter (`SpaceApp::local_choice`);
ihr Startbildschirm zeigt nur das Gewählte, ohne Wahl gilt online. Die Wahl liegt im Browser
(`spaces:mode:<Präfix>`), gilt also pro Gerät und bleibt beim Abmelden. Ein geöffneter Zugangslink
oder der Link aus «Bescheid geben» stellt die App auf online. Angefangene Arbeit an einer Datei bleibt unter «Weiterarbeiten»
erreichbar. Code: `crates/spaces/web/src/mode.rs`.

## Feedback

Unter «Feedback» (`#feedback`) melden alle mit einem Konto Fehler, Anregungen und Wünsche für neue
Funktionen oder Apps. Jedes Ticket ist eine Datei `tickets/<id>.json` im Daten-Repository, mit Status und
Kommentaren. Alle Angemeldeten sehen die öffentlichen Tickets und können kommentieren; den Status
ändern die Admins, entfernen können es die Admins und wer es gemeldet hat.

**Private Tickets** sehen nur die Admins und wer sie gemeldet hat (so kommt auch die Antwort an). Weil
jeder Token das ganze Daten-Repository liest, sind sie verschlüsselt, samt Titel und Namen. Lesbar bleibt,
dass es ein privates Ticket gibt und wann es geändert wurde. Dafür hat jeder Admin ein Schlüsselpaar in
`tickets/admins/<name>.json`, der private Teil mit seinem Kontoschlüssel verschlüsselt. Es entsteht, wenn
der Admin den Hub das erste Mal angemeldet öffnet; vorher lässt sich nichts privat melden. Ein neuer Admin
liest nur private Tickets, die danach kommen. Tauscht jemand den Schlüssel aus, holt das Gerät des Admins
den richtigen aus dem Verlauf zurück, und Geräte, die ihn schon kannten, warnen vor dem Senden.

Code: `crates/spaces/core/src/tickets.rs` und `web/src/tickets.rs`.

## Neuigkeiten

Unter «Neuigkeiten» (`#neuigkeiten`, auch ohne Konto) steht, was in den Apps neu ist. Die Einträge stehen in
`core/src/news.rs`, die neusten zuoberst: bei jeder Veröffentlichung mit etwas Sichtbarem einen ergänzen, in
einfachen Worten. Die Startseite zeigt pro Gerät, wie viele Einträge noch nicht gelesen sind.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Liste der Apps, Neuigkeiten und die Texte von «Über die Apps» (`#info`) (reines Rust), dazu Tests in `core/tests/` |
| `web/` | Oberfläche mit Leptos (CSR) |
| `assets/` | Stylesheet, Icons (`icons/src/` mit den SVG-Quellen), Manifest und `boot.js`, das das WebAssembly startet |
| `index.html`, `Trunk.toml` | Einstieg für Trunk |

## Entwickeln

```bash
# im Ordner apps/hub
cargo test -p hub-core
trunk serve          # http://localhost:8080
```

Einrichten und Online-Funktionen ohne GitHub ausprobieren: siehe [README im Hauptordner](../../README.md#entwickeln).

## Neue App hinzufügen

1. Die App als Ordner `apps/<pfad>/` anlegen (wie `apps/budget/`: `core/`, `web/`, `assets/`,
   `index.html`, `Trunk.toml`). In der `Cargo.toml` im Hauptordner `core` und `web` unter
   `members` eintragen (einzeln, Dependabot versteht keine Platzhalter) und den `core` in
   `[workspace.dependencies]`. `scripts/build.sh` baut sie nach `/<pfad>/`;
   für die Veröffentlichung gehört sie in die Liste `matrix.app` in `deploy.yml`.
2. Icon (quadratisches PNG, z. B. `icon-192.png` der App) nach `assets/icons/` kopieren.
3. In `core/src/lib.rs` einen Eintrag in `APPS` ergänzen (`about` steht auf der Seite «Über die Apps»). Die Tests prüfen, dass das Icon existiert.
4. Hat die App gemeinsame Bereiche: ihr `SPACE_APP` in `SPACE_APPS` (`web/src/main.rs`) eintragen,
   dann erscheint sie in der Admin-Übersicht.

## Veröffentlichen

Mit allen Apps zusammen, siehe [README im Hauptordner](../../README.md).
