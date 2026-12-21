# Home

Startbildschirm für alle meine Web-Apps.

**Website:** https://stemstem5000.github.io/

In Rust geschrieben: eine kleine [Leptos](https://leptos.dev)-Seite, die als WebAssembly
im Browser läuft und mit [Trunk](https://trunk-rs.github.io/trunk/) gebaut wird.

## Admin

Den Adminbereich (`#admin` im Hub und in jeder App) sehen nur die Konten in `ADMINS`
(`crates/spaces/core/src/account.rs`), heute `stemstem5000`. Die App öffnet dafür das Konto mit dem
Schlüssel des Geräts. Das hält Neugierige ab; eine Sperre ist es nicht, denn jeder Token kann das
Daten-Repository über GitHub direkt lesen und ändern.

Unter `https://stemstem5000.github.io/#admin` erstellst du persönliche Zugangslinks (ein Token
pro Person; der Link öffnet den Hub, der den Zugang für alle Apps speichert). Darunter stehen die
Konten (`users/`) und alle Bereiche aller Apps im Daten-Repository: pro App mit Namen und letzter
Änderung. Vergessene Bereiche und Konten lassen sich dort löschen, gelöschte unter «Gelöschte
anzeigen» wiederherstellen. Ohne
eingetippten Token gilt der Zugang dieses Geräts. Die Apps stehen in `SPACE_APPS` in
`web/src/main.rs`; ihre Einstellungen (`SPACE_APP`) liegen im `core` jeder App.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Liste der Apps und Fusszeile (reines Rust), dazu Tests in `core/tests/` |
| `web/` | Oberfläche mit Leptos (CSR) |
| `assets/` | Stylesheet, Icons (`icons/src/` mit den SVG-Quellen), Manifest und `boot.js`, das das WebAssembly startet |
| `index.html`, `Trunk.toml` | Einstieg für Trunk |

## Entwickeln

```bash
# im Ordner apps/hub
cargo test -p hub-core
trunk serve          # http://localhost:8080
```

## Apps

| App        | Link                                       |
| ---------- | ------------------------------------------ |
| Budget     | https://stemstem5000.github.io/budget/     |
| Finanzen   | https://stemstem5000.github.io/finance/    |
| Kochen     | https://stemstem5000.github.io/meals/      |
| Backen     | https://stemstem5000.github.io/baking/     |

## Neue App hinzufügen

1. Die App als Ordner `apps/<pfad>/` anlegen (wie `apps/budget/`: `core/`, `web/`, `assets/`,
   `index.html`, `Trunk.toml`). In der `Cargo.toml` im Hauptordner `core` und `web` unter
   `members` eintragen (einzeln, Dependabot versteht keine Platzhalter) und den `core` in
   `[workspace.dependencies]`. `scripts/build.sh` baut sie nach `/<pfad>/`;
   für die Veröffentlichung gehört sie in die Liste `matrix.app` in `deploy.yml`.
2. Icon (quadratisches PNG, z. B. `icon-192.png` der App) nach `assets/icons/` kopieren.
3. In `core/src/lib.rs` einen Eintrag in `APPS` ergänzen. Die Tests prüfen, dass das Icon existiert.
4. Hat die App gemeinsame Bereiche: ihr `SPACE_APP` in `SPACE_APPS` (`web/src/main.rs`) eintragen,
   dann erscheint sie in der Admin-Übersicht.

## Veröffentlichen

Mit allen Apps zusammen, siehe [README im Hauptordner](../../README.md).
