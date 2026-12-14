# Mahlzeitenplan (Rust)

Die [Mahlzeiten-App](../mahlzeiten) neu geschrieben in Rust: ein Essensplan aus eurem
Repertoire, als WebAssembly direkt im Browser.

Funktionen, Texte, Aussehen und Dateiformate entsprechen der TypeScript-Version.
Plan-Dateien, Kopien, Haushaltsdateien, das Haushaltsverzeichnis und veröffentlichte
Rezepte sind dieselben: Beide Apps können dieselben Dateien und dasselbe
Daten-Repository verwenden. Tests prüfen das mit Dateien, die die TypeScript-App
erzeugt hat (`core/tests/compat.rs`).

## Was die App kann

- **Zwei Arten, einen Plan zu führen**
  - *Lokal*: der Plan ist eine JSON-Datei auf deinem Gerät, ohne Konto und ohne Server.
    Jede Speicherung ist eine neue Version in der Datei.
  - *Gemeinsam*: ein Plan für alle Geräte eines Haushalts, mit eurer Passphrase
    verschlüsselt (PBKDF2 + AES-GCM) und im privaten Repository
    `stemstem5000/meals-data` gespeichert. Änderungen werden automatisch gespeichert
    und mit anderen Geräten abgeglichen.
- **Gerichte**: wie oft, Aufwand, Stichworte, Zutaten, Zubereitung, Foto, Notiz.
- **Plan**: schlägt Gerichte vor, die wieder dran sind. Aufwand pro Wochentag,
  Abstand zwischen Wiederholungen und Stichworte an Nachbartagen werden beachtet.
  Fixieren, neu würfeln, verschieben (ziehen oder antippen), Verlauf der letzten 14 Tage.
- **Veröffentlichte Rezepte**: Haushalte können Rezepte signiert veröffentlichen. Andere
  übernehmen sie (bleiben verknüpft) oder machen eine eigene Kopie daraus.
- **Admin** (`#admin`): signiertes Haushaltsverzeichnis, Einladungslinks, Anfragen
  von Haushalten mit einem Klick freischalten.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Datenmodell, Validierung, Vorschläge, Bearbeitungen, Dateiformate, Verschlüsselung und Synchronisation (über die Traits `Crypto` und `DataStore`). Reines Rust ohne Browser. |
| `core/tests/` | Tests aus den Vitest-Tests übernommen, dazu Kompatibilitätstests mit Dateien der TypeScript-App (`core/tests/fixtures/`, fiktive Daten) |
| `web/` | Oberfläche mit [Leptos](https://leptos.dev) (CSR), Web Crypto, GitHub-API, IndexedDB für Schlüssel und Fotos |
| `assets/` | Stylesheet, Icons, Manifest und `boot.js`, das das WebAssembly startet |
| `index.html`, `Trunk.toml` | Einstieg für [Trunk](https://trunkrs.dev), das die Website baut |

| TypeScript | Rust |
|---|---|
| zod | eigene Prüfung in `core/src/validation.rs`, serde für das JSON |
| React | Leptos |
| Vitest | `cargo test` |
| Web Crypto, IndexedDB, File System Access API | dieselben, über `web-sys` |

## Entwickeln

```bash
rustup target add wasm32-unknown-unknown
brew install trunk          # oder: cargo install --locked trunk
```

```bash
cargo test --workspace      # Tests
trunk serve                 # http://localhost:8080 (nach Änderungen Seite neu laden)
trunk build --release       # statische Website nach dist/
```

Im Entwicklungs-Build (ohne `--release`) gibt es einen Speicher im Browser statt GitHub:
Unter `#admin` einen Schlüssel erzeugen (er gilt dann in diesem Browser), mit dem
Token `dev` anmelden, einen Haushalt anlegen und dessen Einladungslink mit dem Token
`dev` öffnen. Im Release-Build gibt es das nicht.

Die gebaute App ist etwa 1,4 MB gross (rund 550 KB komprimiert).

## Sicherheit

Die Content-Security-Policy verbietet Inline-Skripte, Formulare und fremde Server
ausser `https://api.github.com`. Für WebAssembly kommen `script-src 'wasm-unsafe-eval'`
und `connect-src 'self'` dazu. Deshalb startet `assets/boot.js` die App.

Daten im Browser haben eigene Schlüssel mit dem Präfix `mahlzeiten-rs:` (und eigene
IndexedDB-Datenbanken), damit sie der TypeScript-Version auf derselben Domain nicht in
die Quere kommen. Ein Gerät, das im TS-Haushalt angemeldet ist, muss sich hier also
nochmals mit Einladungslink und Passphrase anmelden.

**Keine Plan-Dateien, Tokens oder privaten Schlüssel ins Repository committen.**

## Veröffentlichen (GitHub Pages)

Bei jedem Push auf `main` testet und veröffentlicht
[`.github/workflows/deploy.yml`](.github/workflows/deploy.yml) die Website.
Einmalig im Repository einstellen: **Settings → Pages → Source: GitHub Actions**.
