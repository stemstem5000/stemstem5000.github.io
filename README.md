# Finanzplan

Die Finanzplan-App in Rust: Vermögensplanung und
Pensionsprojektion für die Schweiz, als WebAssembly direkt im Browser.

Sie ersetzt die frühere TypeScript-Version (in der Git-Historie dieses Repositorys).
Funktionen, Texte, Aussehen und Dateiformat sind gleich geblieben.
Eine Datei, die dort gespeichert wurde, lässt sich hier öffnen und umgekehrt.
Ein Test prüft, dass eine Datei der TypeScript-App Byte für Byte gleich
zurückgeschrieben wird.

**Deine Daten bleiben bei dir.** Die Website hat keinen Server und keine Datenbank.
Jeder Plan ist eine JSON-Datei auf deinem Gerät. Du öffnest sie, bearbeitest sie und
speicherst sie wieder. Nichts davon wird hochgeladen.

## Was die App kann

- **Mandanten**: eine Datei pro Person. Ein Assistent fragt Schritt für Schritt
  Person, Einkommen, Notgroschen, Säule 3a, weitere Anlagen und Annahmen ab und
  zeigt am Schluss, ob die Vorsorgelücke geschlossen ist.
- **Eingaben**: Anlagen (Säule 3a, frei investiert, Liquidität) mit Stand, Sparrate,
  Rendite und optional einem Kurs. Annahmen zu Pensionierung, Lohn, Entnahmerate,
  Inflation und Renten. Historie vergangener Jahre mit «Jahr abschliessen».
- **Auswertung**: Kennzahlen, gestapeltes Diagramm der Vermögensentwicklung,
  Jahr-für-Jahr-Projektion und Kennzahlen pro Anlage. Dazu die erzielte Rendite aus
  der Historie (Modified Dietz).
- **Verlässlichkeit**: Eingaben werden sofort geprüft. Jede Speicherung ist eine neue
  Version. Wurde die Datei anderswo geändert, wird sie nicht stillschweigend
  überschrieben (Chrome/Edge). Ein Zwischenstand bleibt im Browser erhalten.

> **Hinweis:** Vereinfachte Modellrechnungen auf Basis deiner eigenen Annahmen, keine
> Finanz-, Steuer- oder Vorsorgeberatung.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Berechnungen, Validierung, Dateiformat mit Versionen und Migrationen, Geometrie des Diagramms. Reines Rust ohne Browser, getestet mit `cargo test`. |
| `core/tests/` | Tests mit fiktiven Daten (aus den Vitest-Tests übernommen) |
| `web/` | Oberfläche mit [Leptos](https://leptos.dev) (CSR), Öffnen/Speichern von Dateien, Zwischenstand im Browser |
| `assets/` | Stylesheet, Icons, Manifest und `boot.js`, das das WebAssembly startet |
| `index.html`, `Trunk.toml` | Einstieg für [Trunk](https://trunkrs.dev), das die Website baut |

Was aus der TypeScript-Version wohin kam:

| TypeScript | Rust |
|---|---|
| zod | eigene Prüfung in `core/src/validation.rs`, serde für das JSON |
| React | Leptos (feingranulare Signale statt Re-Render) |
| Recharts | eigenes SVG-Diagramm, Kurven wie `curveMonotoneX` (`core/src/chart.rs`) |
| Vitest | `cargo test` |
| `Intl.NumberFormat` | dasselbe, aus Rust über `js-sys` aufgerufen |
| File System Access API | dieselbe, aus Rust über `js_sys::Reflect` aufgerufen |

## Entwickeln

Voraussetzungen: Rust (stable), das WebAssembly-Target und Trunk.

```bash
rustup target add wasm32-unknown-unknown
brew install trunk          # oder: cargo install --locked trunk
```

```bash
cargo test --workspace      # Tests
trunk serve                 # http://localhost:8080 (nach Änderungen Seite neu laden)
trunk build --release       # statische Website nach dist/
```

Trunk lädt beim ersten Build passende Versionen von `wasm-bindgen` und `wasm-opt`
herunter. Die gebaute App ist etwa 750 KB gross (rund 300 KB komprimiert).

## Sicherheit

Die Seite enthält eine Content-Security-Policy. Sie verbietet Inline-Skripte,
fremde Server und Formulare. Gegenüber der TypeScript-Version gibt es zwei
Unterschiede, die WebAssembly braucht:

- `script-src 'wasm-unsafe-eval'`: Damit darf der Browser das eigene WebAssembly
  kompilieren.
- `connect-src 'self'` statt `'none'`: Damit darf die Seite die `.wasm`-Datei von der
  eigenen Adresse laden. Verbindungen zu anderen Servern bleiben verboten.

Deshalb startet `assets/boot.js` die App, und Trunks Live-Reload ist aus: Beide
würden sonst ein Inline-Skript brauchen.

Der Zwischenstand im Browser ist unverschlüsselt und liegt unter demselben Schlüssel
wie in der TypeScript-Version (`finanzapp:working-copy`), damit er beim Wechsel erhalten bleibt.

## Veröffentlichen (GitHub Pages)

Bei jedem Push auf `main` testet und veröffentlicht
[`.github/workflows/deploy.yml`](.github/workflows/deploy.yml) die Website.
Einmalig im Repository einstellen: **Settings → Pages → Source: GitHub Actions**.
