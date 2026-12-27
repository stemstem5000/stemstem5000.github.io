# Apps für den Alltag

Fünf kleine Web-Apps für den Haushalt, dazu ein gemeinsamer Startbildschirm. Geschrieben in Rust, laufen sie als
WebAssembly ganz im Browser. Man kann sie allein oder mit anderen nutzen: Geteilte Daten sind Ende-zu-Ende verschlüsselt,
und einen eigenen Server gibt es nicht.

| App | Wofür | Ausprobieren | Code |
|---|---|---|---|
| Budget | Monatsbudget mit Flussdiagramm | [öffnen](https://stemstem5000.github.io/budget/) | [`apps/budget`](apps/budget) |
| Finanzen | Vermögen und Pensionierung planen, für die Schweiz | [öffnen](https://stemstem5000.github.io/finance/) | [`apps/finance`](apps/finance) |
| Kochen | Essensplan aus den eigenen Gerichten | [öffnen](https://stemstem5000.github.io/meals/) | [`apps/meals`](apps/meals) |
| Backen | Sammlung von Backrezepten | [öffnen](https://stemstem5000.github.io/baking/) | [`apps/baking`](apps/baking) |
| Einkaufen | Einkaufsliste, auch mit Zutaten aus Kochen und Backen | [öffnen](https://stemstem5000.github.io/shopping/) | [`apps/shopping`](apps/shopping) |
| Home | Startbildschirm, Konto, Neuigkeiten, Feedback | [öffnen](https://stemstem5000.github.io/) | [`apps/hub`](apps/hub) |

**Ohne Konto** arbeitet jede App mit einer Datei auf dem eigenen Gerät; so lässt sich alles gleich ausprobieren.
**Mit Konto** liegen die Daten verschlüsselt online, auf allen eigenen Geräten und mit anderen teilbar. Konten gibt es auf der
Website oben nur mit einem persönlichen Zugang des Betreibers. Wer mag, [betreibt die Apps selbst](#selbst-betreiben).

Oberfläche und Dokumentation sind deutsch (Schweizer Schreibweise), Code und Kommentare englisch.

## Wie es funktioniert

- Die Website ist statisch und liegt auf GitHub Pages. Gerechnet und verschlüsselt wird im Browser.
- Die Online-Daten sind verschlüsselte Dateien in einem privaten GitHub-Repository (`app-data`). Die Apps lesen und
  schreiben sie über die GitHub-API; jede Speicherung ist ein Commit.
- Angemeldet wird mit einem Passkey. Er öffnet das Konto, und darin liegen die Schlüssel zu allen Budgets, Plänen und
  Rezeptbüchern der Person.
- Ändern zwei Leute gleichzeitig etwas, werden beide Änderungen zusammengeführt. Ohne Verbindung geht es mit einer
  verschlüsselten Kopie weiter.

[ARCHITEKTUR.md](ARCHITEKTUR.md) erklärt das mit Diagrammen, samt den Grenzen der Sicherheit.

## Aufbau

Ein Cargo-Workspace mit [Leptos](https://leptos.dev) für die Oberfläche und [Trunk](https://trunk-rs.github.io/trunk/) für den Build.

| Ordner | Inhalt |
|---|---|
| `apps/<app>/` | eine App: `core/` (rechnet und prüft, ohne Browser, getestet), `web/` (Oberfläche), `assets/`, `index.html`, `Trunk.toml`, eigenes README |
| [`crates/spaces/`](crates/spaces) | Konten, Verschlüsselung, Teilen, Speichern und Zusammenführen für alle Apps, dazu gemeinsame Helfer (Datum, Dateien, Browser) |
| [`crates/recipes/`](crates/recipes), `crates/recipe-web/` | Rezepttexte lesen und Fotos der Rezepte, für Kochen, Backen und Einkaufen |
| `crates/take-over/` | Zutaten auf die Einkaufsliste übernehmen |
| `shared/` | gemeinsame Dateien der Website: Service Worker (`sw.js`), Laden neuer Versionen (`update.js`), Versionsnummern der Dateien (`cache-bust.sh`) und Styles |
| `scripts/` | `build.sh` baut die ganze Website nach `dist/`, `build-app.sh` eine einzelne App |
| `docs/app-data/` | was ins Daten-Repository gehört, wenn man die Apps selbst betreibt |

Zum Einlesen eignet sich Budget: Es ist die einfachste App mit allem, was die anderen auch haben. Das Datenmodell steht in
`apps/budget/core/src/budget.rs`, die Anbindung an die gemeinsamen Bereiche in `shared.rs` daneben.

## Entwickeln

Es braucht [Rust](https://rustup.rs) (stable), das WebAssembly-Ziel und Trunk:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install --locked trunk
```

Eine App starten (danach http://localhost:8080 öffnen, nach Änderungen neu laden):

```bash
cd apps/budget && trunk serve
```

Tests und die Prüfungen, die auch vor jedem Veröffentlichen laufen:

```bash
cargo test --workspace
```

```bash
cargo fmt --all
```

```bash
cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings
```

**Online-Funktionen ohne GitHub:** Im Entwicklungs-Build ersetzt der Speicher des Browsers das Daten-Repository. Dieser Link
gibt dem Browser den Zugang `dev`, danach legt man ein Konto an:
`http://localhost:8080/#access=eyJ0IjoiZGV2In0`. Weitere Testpersonen bekommen Tokens, die mit `dev-` anfangen
([Zugangslink bilden](#selbst-betreiben)). Im Release-Build gibt es das nicht.

### Worauf man achten muss

- **Gespeicherte Daten müssen lesbar bleiben.** Feldnamen, ihre Reihenfolge und die Namen im Speicher des Browsers gehören zum
  Dateiformat; Tests vergleichen es mit gespeicherten Beispieldateien (`apps/*/core/tests/`, alles erfundene Daten).
- **Neues Feld in einem gespeicherten Dokument:** `SpaceDocument::VERSION` der App erhöhen. Sonst speichert ein Gerät mit
  der alten Version das Dokument ohne das Feld zurück.
- **Leeres Zahlenfeld:** Es ist beim Tippen NaN und wird im JSON zu `null`. Neue Beträge in Budget und Finanzen brauchen
  deshalb `#[serde(deserialize_with = "amount")]`, sonst geht ein angefangener Entwurf verloren.
- **Neuigkeiten:** Was man in einer App merkt, kommt zuoberst in [`news.rs`](apps/hub/core/src/news.rs).
- **Keine echten Daten ins Repository**, auch keine Tokens oder Schlüssel.

### Regeln für die Oberfläche

- Ein Reiter heisst nach dem, was drin ist, nicht nach dem, was man dort tut. Eingaben sind überall erlaubt.
- Rechnet eine App etwas aus, steht «Übersicht» vorne, sonst die Sache selbst («Gerichte», «Rezepte», «Liste»). «Plan» ist,
  was man sich vornimmt. Bei lokalen Dateien steht «Versionen» am Schluss; gibt es nur einen Reiter, fällt die Reihe weg.
- Die Hauptreiter sind auf jedem Bildschirm unten in der Mitte, mit Symbol über dem Wort (`tabs.rs`). Umschalter innerhalb
  einer Seite stehen rechts. Beide werden nie auf die Breite gezogen. Diagramme mit Umschalter lassen sich auch wischen (`slides.rs`).
- Einstellungen sind kein Reiter: Das Zahnrad neben dem Namen gehört zum offenen Bereich (Leute, Name, Kopie, Löschen), das
  Bild oben rechts zum Konto.
- Nichts wird eingeklappt; stattdessen gibt es Reiter, Umschalter oder ein Fenster.

## Veröffentlichen

Jeder Push auf `main` testet, prüft, baut und veröffentlicht über [`deploy.yml`](.github/workflows/deploy.yml). Ein Pull
Request durchläuft dasselbe ohne Veröffentlichung. Gebaut wird eine App nur, wenn sich ihr Ordner oder etwas Gemeinsames geändert
hat; sonst kommt ihr letzter Build aus dem Zwischenspeicher.

- **Versionsnummer:** «Version 317 vom 27.12.2026» unten in den Einstellungen ist die Zahl der Commits bis zu diesem Build und
  der Tag des letzten (`scripts/build-app.sh`). Den Commit zeigt `git rev-list --reverse main | sed -n 317p`.
- **Bibliotheken:** Hat eine eine bekannte Sicherheitslücke ([RustSec](https://rustsec.org)), wird nicht veröffentlicht;
  [`audit.yml`](.github/workflows/audit.yml) prüft zusätzlich jede Woche. Betrifft eine Lücke die Apps nicht, kommt ihre Nummer mit
  Begründung in `.cargo/audit.toml`.

## Selbst betreiben

Die Apps erwarten, dass sie im Hauptordner einer Adresse liegen, bei GitHub also in einem Repository `<name>.github.io`.

1. **Website:** dieses Repository als `<name>.github.io` übernehmen und unter Settings → Pages als Quelle «GitHub Actions» wählen.
2. **Daten:** ein privates Repository `app-data` anlegen, [`docs/app-data/login.yml`](docs/app-data/login.yml) dort als
   `.github/workflows/login.yml` ablegen und Pages ebenso einschalten. Darüber finden neue Geräte ihr verschlüsseltes Login. Pages für
   ein privates Repository braucht einen bezahlten GitHub-Plan. Eine Regel gegen Force-Push schützt den Verlauf.
3. **Namen ersetzen:** `repo_owner` im `core/src/lib.rs` jeder App, die Adressen in `apps/hub/core/src/lib.rs` und das
   Admin-Konto `ADMINS` in `crates/spaces/core/src/account.rs`. Einige Tests nennen dieselben Namen.
4. **Erster Zugang:** auf GitHub einen Fine-grained Token erstellen, der nur für `app-data` gilt («Contents: Read and write»), und daraus
   einen Zugangslink bilden: `https://<name>.github.io/#access=` und dahinter die Ausgabe von

   ```bash
   printf '{"t":"TOKEN"}' | base64 | tr '+/' '-_' | tr -d '=\n'
   ```

   Damit das Konto mit dem Namen aus `ADMINS` anlegen. Alle weiteren Zugangslinks erstellt danach der Adminbereich (`#admin`).
