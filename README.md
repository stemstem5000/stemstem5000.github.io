# Spaces

Gemeinsame, verschlüsselte Bereiche für die Web-Apps (Mahlzeitenplan, Budget, …),
in Rust, als WebAssembly im Browser.

Ein **Bereich** ist eine verschlüsselte Datei mit eigener Passphrase in einem privaten
Daten-Repository auf GitHub. Ob ihn eine Person nutzt oder ein ganzer Haushalt, hängt nur
davon ab, wer eingeladen ist. Ein Gerät kann mehrere Bereiche kennen und zwischen ihnen
wechseln.

Alle Apps teilen sich ein Daten-Repository; jede legt ihre Dateien in einem eigenen Ordner
ab (`data_dir`, z. B. `meals/`, `budget/`). So reicht ein Token pro Person für alle Apps.

Der Code stammt aus dem Mahlzeitenplan. Dateiformat, Verzeichnis und Speicherschlüssel
im Browser sind dieselben geblieben, so bleiben Geräte angemeldet und Dateien lesbar.

## Was die Crates können

- **Verschlüsselung**: Schlüssel aus der Passphrase (PBKDF2-SHA-256, 600 000 Durchgänge),
  AES-GCM. Das Format der App und die ID des Bereichs sind an den Geheimtext gebunden.
  GitHub sieht nur Geheimtext.
- **Speichern ohne Überschreiben**: Jede Speicherung ist ein Commit. Hat jemand anderes
  inzwischen gespeichert, werden beide Änderungen zusammengeführt (Dreiweg-Merge der App).
- **Schutz vor Manipulation**: Ein Zähler im Geheimtext erkennt alte, zurückgeschriebene
  Dateien. Die neuste echte Version lässt sich aus dem Verlauf wiederherstellen.
- **Verzeichnis**: Liste der Bereiche, vom Admin signiert (ECDSA P-256). Der Formatname
  der App ist mitsigniert, so nimmt keine App das Verzeichnis einer anderen an.
- **Links**: Einladungen (Bereich und Token im Fragment, nie an einen Server) und
  Anfragen für neue Bereiche.
- **Gerät**: Liste der Bereiche mit Token und Namen, offener Bereich. Den einzelnen Zugang
  früherer Versionen übernimmt sie automatisch.
- **Oberfläche** (`spaces-web`): automatisch speichernder Editor, Entsperren, Einrichten,
  Reparieren, Versionen, Einladen, Abmelden, Umschalter, Admin-Bereich.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | `spaces-core`: alles ohne Browser, getestet mit `cargo test`. Das Feature `test-support` liefert reine Rust-Implementierungen für die Tests der Apps. |
| `web/` | `spaces-web`: WebCrypto, GitHub-API, IndexedDB, local storage, Leptos-Ansichten |

## In einer App verwenden

1. Das Dokument der App beschreibt, wie es heisst, gelesen und zusammengeführt wird:

   ```rust
   impl spaces_core::SpaceDocument for Budget {
       const FILE_FORMAT: &'static str = "budget-space";
       const CONTENT_KEY: &'static str = "budget";
       fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> { … }
       fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self { … }
   }
   ```

2. Beim Start einmal `spaces_web::configure(&APP)` mit Namen, Speicherpräfix,
   Daten-Repository und Ordner darin, Format des Verzeichnisses und öffentlichem Admin-Schlüssel.
3. `space_gate` öffnet den aktiven Bereich, `SpaceEditor` speichert, `SpaceSwitcher` wechselt.

Abhängigkeit mit fester Version:

```toml
spaces-core = { git = "https://github.com/stemstem5000/spaces", rev = "…" }
```
