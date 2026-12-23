# Kochen

Die Mahlzeiten-App in Rust: ein Essensplan aus eurem
Repertoire, als WebAssembly direkt im Browser.

Sie ersetzt die frühere TypeScript-Version (in der Git-Historie dieses Repositorys).
Funktionen, Texte, Aussehen und Dateiformate sind gleich geblieben.
Plan-Dateien, Kopien, Haushaltsdateien und veröffentlichte
Rezepte sind dieselben: Beide Apps können dieselben Dateien und dasselbe
Daten-Repository verwenden. Tests prüfen das mit Dateien, die die TypeScript-App
erzeugt hat (`core/tests/compat.rs`).

## Was die App kann

- **Zwei Arten, einen Plan zu führen**
  - *Online*: ein Plan für alle Geräte eines Haushalts, mit eurer Passphrase
    verschlüsselt (PBKDF2 + AES-GCM) und im privaten Repository
    `stemstem5000/app-data` (Ordner `meals/`) gespeichert. Änderungen werden automatisch gespeichert
    und mit anderen Geräten abgeglichen. Ein Gerät kann bei mehreren Haushalten
    angemeldet sein und oben in der App zwischen ihnen wechseln. Mit einem Zugangslink
    (gilt für alle Apps) legt man Haushalte selbst an und lädt andere ein.
  - *Datei auf diesem Gerät*: der Plan ist eine JSON-Datei, ohne Konto und ohne Server.
    Jede Speicherung ist eine neue Version in der Datei.
- **Gerichte**: wie oft, Kategorie, Aufwand, Stichworte, Zutaten, Zubereitung, Foto, Notiz.
  Die Kategorie (Pasta & Nudeln, Reis & Curry, Suppen & Eintöpfe …) ergibt sich aus Name und
  Stichworten (`core/src/category.rs`); gespeichert wird sie nur, wenn man sie von Hand wählt.
  Eigene und veröffentlichte Rezepte lassen sich danach filtern. Zutaten und Zubereitung können
  auch Fotos sein (z. B. Seiten aus einem Kochbuch), je bis zu 10; zum Lesen öffnen sie sich gross.
- **Favoriten**: der Stern, bei eigenen Gerichten und bei veröffentlichten von anderen, mit eigenem
  Reiter neben «Veröffentlicht» und «Eigene». Ein fremdes Rezept bleibt mit dem Original verbunden
  (neue Versionen kommen von selbst) und wird wie die eigenen eingeplant. Ohne Stern verschwindet es
  aus Listen und Vorschlägen; Plan, Verlauf und Einstellungen dazu bleiben. Der Stern selbst wird
  nicht veröffentlicht.
- **Plan**: schlägt Gerichte vor, die wieder dran sind. Aufwand pro Wochentag,
  Abstand zwischen Wiederholungen und Stichworte an Nachbartagen werden beachtet.
  Fixieren, neu würfeln, verschieben (ziehen oder antippen), Verlauf der letzten 14 Tage.
- **Veröffentlichte Rezepte**: Haushalte können Rezepte signiert veröffentlichen. Andere
  nehmen sie mit dem Stern zu ihren Favoriten (verknüpft) oder machen eine eigene Kopie daraus.
- **Schnell laden**: Die veröffentlichten Rezepte zeigt die App vom Gerät und prüft sie mit einer
  Anfrage (alle Dateien unter `public/` mit ihrer Version). Gelesen wird nur, was neu oder geändert
  ist. Fehlende Fotos kommen im Hintergrund, vier aufs Mal.
- **Ohne Verbindung**: Ein Service Worker (`assets/sw.js`) hält die App auf dem Gerät, sie
  startet auch offline. Haushalte, die das Gerät schon einmal geöffnet hat, öffnen sich aus
  einer verschlüsselten Kopie; Änderungen werden gesendet, sobald wieder Verbindung besteht.
  Eine neue Version lädt sich beim Öffnen selbst; ist man schon am Arbeiten, bietet ein
  Hinweis das Neuladen an (`shared/update.js`).
- **Admin** (`#admin`): Zugangslinks für Personen erstellen, auch als Antwort auf eine Anfrage.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Datenmodell, Validierung, Vorschläge, Bearbeitungen, Dateiformate, Fotos und veröffentlichte Rezepte. Reines Rust ohne Browser. Verschlüsselung, Haushaltsdateien, Zugang und Links kommen aus [`spaces-core`](../../crates/spaces). |
| `core/tests/` | Tests aus den Vitest-Tests übernommen, dazu Kompatibilitätstests mit Dateien der TypeScript-App (`core/tests/fixtures/`, fiktive Daten) |
| `web/` | Oberfläche mit [Leptos](https://leptos.dev) (CSR). Entsperren, Speichern, Einladen, Umschalter und Admin kommen aus [`spaces-web`](../../crates/spaces); hier bleiben Plan, Gerichte, Fotos und Rezepte. |
| `assets/` | Stylesheet, Icons, Manifest und `boot.js`, das das WebAssembly startet |
| `index.html`, `Trunk.toml` | Einstieg für [Trunk](https://trunk-rs.github.io/trunk/), das die Website baut |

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
# im Ordner apps/meals
cargo test -p mahlzeiten-core      # Tests dieser App (cargo test --workspace: alle)
trunk serve                 # http://localhost:8080 (nach Änderungen Seite neu laden)
trunk build --release       # nur diese App nach apps/meals/dist/
```

Im Entwicklungs-Build (ohne `--release`) gibt es einen Speicher im Browser statt GitHub:
Unter `#admin` mit dem Token `dev` einen Zugangslink erstellen und öffnen, dann auf der
Startseite einen Haushalt anlegen. Im Release-Build gibt es das nicht.
Ohne Verbindung ausprobieren: In der Konsole
`localStorage.setItem('meal-plan-app:dev-offline', '1')` lässt diesen Speicher wie ein
unerreichbares GitHub antworten (`removeItem` beendet das). Der Service Worker läuft nicht
unter `localhost` (`trunk serve`), damit keine alten Builds hängen bleiben, wohl aber unter
`127.0.0.1` (z. B. `python3 -m http.server --bind 127.0.0.1 --directory dist`).

Die gebaute App ist etwa 1,4 MB gross (rund 550 KB komprimiert).

## Sicherheit

Die Content-Security-Policy verbietet Inline-Skripte, Formulare und fremde Server
ausser `https://api.github.com`. Für WebAssembly kommen `script-src 'wasm-unsafe-eval'`
und `connect-src 'self'` dazu. Deshalb startet `assets/boot.js` die App.

Daten im Browser liegen unter denselben Schlüsseln (`meal-plan-app:…`) und in denselben
IndexedDB-Datenbanken (`meal-plan-app`, `meal-plan-photos`) wie in der TypeScript-Version:
Angemeldete Geräte bleiben beim Wechsel angemeldet.

**Keine Plan-Dateien, Tokens oder privaten Schlüssel ins Repository committen.**

## Veröffentlichen (GitHub Pages)

Die App liegt im Monorepo [`stemstem5000.github.io`](../../README.md). Bei jedem Push auf
`main` testet und veröffentlicht [`deploy.yml`](../../.github/workflows/deploy.yml) alle Apps;
diese unter `https://stemstem5000.github.io/meals/`.
