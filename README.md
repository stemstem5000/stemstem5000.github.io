# stemstem5000.github.io

Alle meine Web-Apps in einem Repository, in Rust ([Leptos](https://leptos.dev), als
WebAssembly im Browser, gebaut mit [Trunk](https://trunk-rs.github.io/trunk/)). Jede App bleibt eine eigene
Website mit eigener Adresse, eigenem Symbol auf dem Home-Bildschirm und eigenem Download:

| App | Adresse | Ordner |
|---|---|---|
| Home (Startbildschirm) | https://stemstem5000.github.io/ | [`apps/hub`](apps/hub) |
| Kochen (Mahlzeitenplan) | https://stemstem5000.github.io/meals/ | [`apps/meals`](apps/meals) |
| Backen (Backrezepte) | https://stemstem5000.github.io/baking/ | [`apps/baking`](apps/baking) |
| Einkaufen (Einkaufsliste) | https://stemstem5000.github.io/shopping/ | [`apps/shopping`](apps/shopping) |
| Budget | https://stemstem5000.github.io/budget/ | [`apps/budget`](apps/budget) |
| Finanzen (Finanzplan) | https://stemstem5000.github.io/finance/ | [`apps/finance`](apps/finance) |

Die Daten liegen nicht hier, sondern verschlüsselt im privaten Repository
`stemstem5000/app-data` (oder als Datei auf dem Gerät).

Wie die Apps zusammenhängen und wie Konten, Teilen und Sicherheit funktionieren, erklärt
[ARCHITEKTUR.md](ARCHITEKTUR.md) mit Diagrammen.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `apps/<app>/` | eine App: `core/` (reines Rust, getestet), `web/` (Oberfläche), `assets/`, `index.html`, `Trunk.toml`, eigene README |
| `crates/recipes/` | Rezepttexte lesen, für Kochen, Backen und Einkaufen; Fotos der Rezepte speichern, für Kochen und Backen |
| `crates/recipe-web/` | Fotos der Rezepte im Browser, für Kochen und Backen |
| `crates/take-over/` | Zutaten auf die Einkaufsliste übernehmen, für Kochen, Backen und Einkaufen |
| `crates/spaces/` | gemeinsame, verschlüsselte Bereiche (Speichern, Teilen, Zusammenführen, ohne Verbindung) für Kochen, Backen, Budget, Finanzen und Einkaufen, dazu Helfer für alle Apps: Datum (`dates.rs`), Dateien auf dem Gerät (`file_access.rs`, Editor dazu in `local_file.rs`), Browser (`browser.rs`) |
| `shared/` | was alle Apps gleich haben: Service Worker (`sw.js`, App ohne Verbindung), `update.js` (neue Versionen laden sich selbst; gefragt wird beim Öffnen, beim Zurückkommen und alle 30 Minuten), `cache-bust.sh` (Versionsnummern der Dateien) und die Styles `spaces.css` (gemeinsame Bereiche, Reiter, Fenster), `account.css` (Konto) und `take.css` (Zutaten übernehmen) |
| `scripts/build.sh` | baut die ganze Website nach `dist/`: Home im Hauptordner, jede App in `dist/<ordner>/`; `build-app.sh` baut eine einzelne |

Ein Cargo-Workspace mit einem `Cargo.lock` für alles. Die Apps hängen über den Pfad von
`crates/spaces` ab: Eine Änderung dort wird sofort mit allen Apps getestet.

Die Historie der früheren Repositories `meals`, `budget`, `finance` und `spaces` ist hier
enthalten (je ein Merge-Commit «… mit Historie übernommen»).

## Reiter

In allen Apps gelten dieselben Regeln, eigene Reiter gibt es, wo sie sinnvoll sind:

- Ein Reiter heisst nach dem, was drin ist, nicht nach dem, was man dort tut. Eingaben sind überall erlaubt.
- Rechnet eine App etwas aus, steht «Übersicht» vorne, sonst die Sache selbst («Gerichte», «Rezepte», «Liste»).
- «Plan» ist, was man sich vornimmt: Beträge in Budget und Finanzen, die Gerichte der Woche in Kochen.
- Bei lokalen Dateien steht «Versionen» am Schluss. Gibt es nur einen Reiter, fällt die Reihe weg (Backen online).
- Die Hauptreiter sind auf jedem Bildschirm unten in der Mitte, mit Symbol über dem Wort und nie auf die Breite gezogen (`shared/spaces.css`, Symbole in `tabs.rs`). Auch Umschalter innerhalb einer Seite werden nie auf die Breite gezogen und stehen immer rechts. Diagramme mit Umschalter lassen sich auch wischen (`slides.rs`).
- «Einstellungen» ist kein Reiter, sondern eine Seite: das Zahnrad neben dem Namen für den offenen Bereich (Leute, Name,
  Kopie, Löschen). «Konto» ist eine eigene Seite: oben rechts das Bild der angemeldeten Person, ohne Konto ein Zahnrad. Was zum Inhalt einer App gehört, bekommt einen eigenen Namen («Vorgaben», «Läden»).

## Entwickeln

```bash
rustup target add wasm32-unknown-unknown
brew install trunk          # oder: cargo install --locked trunk
```

```bash
cargo test --workspace      # alle Tests
cd apps/meals && trunk serve  # eine App: http://localhost:8080
sh scripts/build.sh         # ganze Website nach dist/ (Release)
```

Vor dem Veröffentlichen, sonst bricht `deploy.yml` ab:

```bash
cargo fmt --all
cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings
```

Worauf man achten muss:

- **Neues Feld in einem gespeicherten Dokument:** `SpaceDocument::VERSION` der App erhöhen. Sonst speichert ein Gerät mit
  der alten Version das Dokument ohne das Feld zurück.
- **Leeres Zahlenfeld:** Es ist beim Tippen NaN und wird im JSON zu `null`. Neue Beträge in Budget und Finanzen brauchen
  deshalb `#[serde(deserialize_with = "amount")]`, sonst geht ein angefangener Entwurf verloren.
- **Neuigkeiten:** Was man in einer App merkt, kommt zuoberst in [`news.rs`](apps/hub/core/src/news.rs).
- **Platz:** `target/` und `dist/` sind nur Zwischenstände und wachsen mit der Zeit stark; `cargo clean` leert `target/`.

## Veröffentlichen

Bei jedem Push auf `main` testet [`deploy.yml`](.github/workflows/deploy.yml) alles, baut die
Website und veröffentlicht sie auf GitHub Pages (Settings → Pages → Source: GitHub Actions).
Tests, Prüfungen (Format, Bibliotheken und Clippy) und Apps laufen gleichzeitig; erst wenn alles gut ist, wird veröffentlicht. Neu gebaut wird eine App nur, wenn sich ihr Ordner oder
etwas Gemeinsames geändert hat (`crates/`, `shared/`, `scripts/`, `Cargo.toml`, `Cargo.lock`,
`deploy.yml`); sonst kommt ihr letzter Build aus dem Zwischenspeicher. Home wird auch neu
gebaut, wenn sich der `core/` einer App ändert. Eine neue App gehört in die Liste `matrix.app`.

Die **Versionsnummer** unten in den Einstellungen («Version 317 vom 27.12.2026») setzt `scripts/build-app.sh` selbst: die Zahl
der Commits bis zu diesem Build und der Tag des letzten. Jede App hat ihre eigene, sie steigt nur, wenn die App neu gebaut
wird. Welcher Commit es ist, zeigt `git rev-list --reverse main | sed -n 317p`.

Hat eine Bibliothek eine bekannte Sicherheitslücke ([RustSec](https://rustsec.org)), wird nicht veröffentlicht. Weil Lücken
auch ohne Änderung hier bekannt werden, prüft [`audit.yml`](.github/workflows/audit.yml) zusätzlich jeden Montag; schlägt
das fehl, schickt GitHub eine E-Mail. Dependabot schlägt die Korrektur meist selbst als Pull Request vor, sonst hilft
`cargo update -p <bibliothek>`. Gibt es noch keine Korrektur und betrifft
die Lücke die Apps nicht, kommt ihre Nummer mit Begründung in `.cargo/audit.toml`.
