# Spaces

Gemeinsame, verschlüsselte Bereiche für die Web-Apps (Mahlzeitenplan, Budget, …),
in Rust, als WebAssembly im Browser.

Ein **Bereich** ist eine verschlüsselte Datei mit eigener Passphrase in einem privaten
Daten-Repository auf GitHub, für eine Person oder mehrere. Ein Gerät kann mehrere Bereiche
kennen und oben in der App zwischen ihnen wechseln.

**Zugang:** Der Admin gibt einer Person einen Zugangslink mit ihrem Token für das
Daten-Repository (`#admin` in jeder App). Alle Apps laufen unter derselben Adresse und teilen
sich den Token, ein Link reicht also für alle. Damit legt die Person selbst Bereiche an
(Name, Passphrase) und lädt andere mit einem Einladungslink dazu ein.
Auf einem neuen Gerät (oder ohne den alten Link) genügen ein Zugangslink und die
Passphrase: «Wiederfinden» probiert sie an allen Bereichen der App aus. Bereiche öffnen sich
immer mit dem aktuellen Zugang des Geräts, ein neuer Zugangslink bringt also alles wieder
zum Laufen.

Alle Apps teilen sich ein Daten-Repository; jede legt ihre Dateien in einem eigenen Ordner
ab (`data_dir`: `meals/`, `budget/`, `finance/`).

Der Code stammt aus dem Mahlzeitenplan. Dateiformat und Speicherschlüssel im Browser sind
dieselben geblieben, so bleiben Geräte angemeldet und Dateien lesbar. Das vom Admin signierte
Verzeichnis der Bereiche (`registry.json`) ist seit 2026-12-18 entfernt: Bereiche legen ihre
Leute selbst an, und der Name steht lesbar in jeder Datei. Die alte Datei im Ordner `meals/`
liest keine App mehr.

## Was die Crates können

- **Verschlüsselung**: Schlüssel aus der Passphrase (PBKDF2-SHA-256, 600 000 Durchgänge),
  AES-GCM. Das Format der App und die ID des Bereichs sind an den Geheimtext gebunden.
  GitHub sieht nur Geheimtext.
- **Speichern ohne Überschreiben**: Jede Speicherung ist ein Commit. Hat jemand anderes
  inzwischen gespeichert, werden beide Änderungen zusammengeführt (Dreiweg-Merge der App).
- **Schutz vor Manipulation**: Ein Zähler im Geheimtext erkennt alte, zurückgeschriebene
  Dateien. Die neuste echte Version lässt sich aus dem Verlauf wiederherstellen.
- **Name**: steht verschlüsselt in der Datei; ändern zwei Geräte gleichzeitig, gewinnt
  die Umbenennung. Seit 2026-12-18 steht er zusätzlich lesbar in der Datei (`name`), damit der
  Admin die Bereiche auseinanderhält; lesen kann ihn jede Person mit Zugang zum Repository.
  Massgebend für die Leute im Bereich bleibt der verschlüsselte. Dateien ohne lesbaren Namen
  bekommen ihn, sobald jemand den Bereich öffnet.
- **Löschen**: Wer dabei ist, löscht einen Bereich unter «Mehr» für alle (Name zur Bestätigung
  eintippen). Vorher wird eine letzte Version verschlüsselt als gelöscht markiert: Die Geräte der
  anderen erkennen daran ein absichtliches Löschen (statt einer von Fremden entfernten Datei),
  bieten «Von diesem Gerät entfernen» an und können die letzte Version noch zurückholen.
- **Admin-Übersicht** (`#admin` jeder App, für alle Apps zusammen im Hub): alle Bereiche im
  Repository mit Namen, letzter Änderung und wer sie gemacht hat; vergessene lassen sich dort löschen.
- **Wer was geändert hat**: Alle Tokens laufen über das Konto des Admins, git allein zeigt also
  nicht, wer gespeichert hat. Jedes Gerät hängt deshalb den Namen seiner Person an die
  Commit-Nachricht (`Von: Anna`). Er kommt aus dem Zugangslink und lässt sich unter «Mehr» →
  «Dieses Gerät» ändern. Das ist eine Angabe des Geräts, kein Beweis.
- **Ablauf des Tokens**: GitHub gibt das Ablaufdatum eines Tokens nicht an Browser heraus. Der
  Admin trägt es deshalb beim Zugangslink ein; Einladungen geben es weiter. Ab 30 Tagen vorher
  erinnert die App daran, um einen neuen Zugangslink zu bitten.
- **Links** (alles im Fragment, nie an einen Server): Zugang (Token, Ablaufdatum, Name der
  Person), Einladungen (Bereich, Token, Name, Ablaufdatum) und Anfragen für einen Zugang.
- **Gerät**: Liste der Bereiche mit Token und Namen, offener Bereich. Den einzelnen Zugang
  früherer Versionen übernimmt sie automatisch.
- **Ohne Verbindung**: Jedes Gerät hält pro Bereich eine verschlüsselte Kopie (IndexedDB
  `spaces-offline`): den letzten Stand und noch nicht gesendete Änderungen. Ist GitHub nicht
  erreichbar, öffnet sich der Bereich aus der Kopie; die Änderungen werden gesendet (und mit
  denen anderer Geräte zusammengeführt), sobald die Verbindung wieder da ist.
- **Oberfläche** (`spaces-web`): automatisch speichernder Editor, Entsperren, Einrichten,
  Reparieren, Einladen, Umbenennen, Abmelden, Löschen, Umschalter, Startkarten
  (Bereiche, neu anlegen, Link einfügen, Zugang anfragen), Admin-Bereich (Zugangslinks).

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

2. Im `core` der App ein `pub const SPACE_APP: SpaceApp` (aus `spaces-core`), beim Start
   einmal `spaces_web::configure(&SPACE_APP)`. Es enthält Namen, Speicherpräfix,
   Daten-Repository und Ordner darin.
3. `space_gate` öffnet den aktiven Bereich, `SpaceEditor` speichert, `SpaceSwitcher` wechselt.

Die Apps im selben Monorepo hängen über den Pfad davon ab (`[workspace.dependencies]` der
`Cargo.toml` im Hauptordner): Eine Änderung hier gilt sofort für alle und wird mit ihnen getestet.

## Grenzen und Ideen für später

Bewusst so entschieden:

- «Persönlich» und «Haushalt» sind kein eigenes Konzept: Ob einen Bereich eine Person nutzt
  oder mehrere, hängt nur davon ab, wer eingeladen ist.
- Ein Token gilt für das ganze Daten-Repository, nicht für eine Datei. Die Bereiche
  trennen die Passphrasen; ein Einladungslink darf deshalb ein Token weitergeben.
- Es ist immer nur ein Bereich offen. Andere Bereiche werden nicht im Hintergrund
  synchronisiert, sondern beim Öffnen geladen.
- Der lokale Modus (Datei auf dem Gerät) bleibt in allen Apps.

Noch nicht umgesetzt:

- Ein persönlicher Schlüssel, der alle Bereiche einer Person entsperrt, statt einer
  Passphrase pro Bereich.
- Synchronisieren im Hintergrund für Bereiche, die nicht offen sind.
- Bereiche zwischen Apps teilen, z. B. Budget und Finanzen in einer Datei.
- Ein Finanzplan-Bereich für mehrere Personen (Paar mit gemeinsamer Projektion); heute ist
  er für eine Person gedacht, technisch aber wie jeder Bereich teilbar.
