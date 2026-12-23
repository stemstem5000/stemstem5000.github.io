# Backen

Eure Backrezepte gesammelt, in Rust als WebAssembly im Browser. Gebaut wie
[Kochen](../meals), aber ohne Plan: Gebacken wird nicht jeden Tag, die App sammelt nur Rezepte.

**Website:** https://stemstem5000.github.io/baking/

## Was die App kann

- **Zwei Arten, ein Rezeptbuch zu führen**
  - *Online*: ein Rezeptbuch für dich allein oder mit anderen geteilt, mit eurer Passphrase
    verschlüsselt und im privaten Repository `stemstem5000/app-data` (Ordner `baking/`)
    gespeichert. Änderungen werden automatisch gespeichert und mit anderen Geräten abgeglichen.
    Ein Gerät kann mehrere Rezeptbücher kennen und oben in der App zwischen ihnen wechseln.
    Zugang und Konto sind dieselben wie in den anderen Apps ([`crates/spaces`](../../crates/spaces)).
  - *Datei auf diesem Gerät*: das Rezeptbuch ist eine JSON-Datei, ohne Konto und ohne Server.
    Jede Speicherung ist eine neue Version in der Datei.
- **Rezepte**: Name, Kategorie (Kuchen, Torten, Guetzli & Kleingebäck, Brot & Zopf, Salzig,
  Desserts, Anderes), Stichworte, Menge/Form, Backen (Temperatur, Zeit), Zutaten, Zubereitung,
  Fotos (vom Ergebnis, dazu je bis zu 10 für Zutaten und Zubereitung, z. B. Buchseiten),
  Notiz, Favorit und wann es zuletzt gebacken wurde («Heute gebacken»).
- **Finden**: Suche über Name, Zutaten, Zubereitung, Notiz und Stichworte; Filter nach
  Kategorie (auch bei den veröffentlichten); Favoriten in einem eigenen Reiter; sortiert nach Name, Kategorie,
  wie erfasst oder zuletzt gebacken.
- **Veröffentlichte Rezepte** (nur online, wie in Kochen): Ein Rezept lässt sich für alle mit
  Zugang zur App veröffentlichen. Unter «Rezepte → Veröffentlicht» sieht man die Rezepte aller
  Rezeptbücher und kann sie mit dem Stern **zu den Favoriten** nehmen (bleiben mit dem Original
  verbunden, neue Versionen kommen von selbst; Notiz und «zuletzt gebacken» bleiben eigene) oder
  **als Kopie** übernehmen. Jedes Rezeptbuch signiert seine Rezepte; Geändertes wird mit «Fertig» im
  Bearbeiten nachveröffentlicht. Ablage im Repository unter `baking/public/…`.
- **Schnell laden**: Die veröffentlichten Rezepte zeigt die App vom Gerät und prüft sie mit einer
  Anfrage (alle Dateien unter `public/` mit ihrer Version). Gelesen wird nur, was neu oder geändert
  ist. Fehlende Fotos kommen im Hintergrund, vier aufs Mal.
- **Ohne Verbindung**: wie die anderen Apps (Service Worker und verschlüsselte Kopie pro Rezeptbuch).
- **Admin** (`#admin`): Zugangslinks erstellen, wie in jeder App.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Datenmodell, Prüfung, Zusammenführen (Dreiweg, Feld für Feld), Dateiformat mit Versionen, Fotos. Reines Rust, Tests in `core/tests/`. |
| `web/` | Oberfläche mit [Leptos](https://leptos.dev) (CSR). Entsperren, Speichern, Einladen, Umschalter und Admin kommen aus `spaces-web`. |
| `assets/` | Stylesheet, Icons, Manifest und `boot.js`, das das WebAssembly startet. Die SVG-Quelle des Icons liegt in `apps/hub/assets/icons/src/backen.svg`. |
| `index.html`, `Trunk.toml` | Einstieg für [Trunk](https://trunk-rs.github.io/trunk/) |

Formate: Online-Datei `baking-space` (Inhalt unter `book`), Fotos `baking-photo`, Datei auf dem
Gerät `backen-app`, heruntergeladene Kopie `backen-export`. Daten im Browser liegen unter
`backen-app:…` und in der IndexedDB `backen-photos`.

## Entwickeln

```bash
# im Ordner apps/baking
cargo test -p backen-core   # Tests dieser App
trunk serve                 # http://localhost:8080
```

Im Entwicklungs-Build gibt es wie in Kochen einen Speicher im Browser statt GitHub: unter
`#admin` mit dem Token `dev` einen Zugangslink erstellen und öffnen.

## Veröffentlichen

Mit allen Apps zusammen, siehe [README im Hauptordner](../../README.md): unter
`https://stemstem5000.github.io/baking/`.
