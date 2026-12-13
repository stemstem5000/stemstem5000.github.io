# Mahlzeitenplan

Website für euren Essensplan: Repertoire an Gerichten erfassen, einen Plan für die nächsten
Tage vorschlagen lassen und ihn anpassen – verschieben, fixieren, neu würfeln.

**Eure Daten bleiben bei euch.** Die Website hat keinen Server und keine Datenbank.
Ein Plan ist eine JSON-Datei, die lokal auf eurem Gerät gespeichert wird (z. B. in einem
geteilten iCloud-Ordner). Nichts davon wird hochgeladen.

## Was die App kann

**Gerichte (Repertoire)**
- Pro Gericht: wie oft (oft ~wöchentlich, regelmässig ~2–3 Wochen, gelegentlich ~monatlich,
  selten ~alle 2–3 Monate), Aufwand (schnell, normal, aufwändig), Stichworte, passende
  Mahlzeiten, Notiz.
- «Zuletzt gekocht» als Startwert, damit der erste Vorschlag weiss, was länger her ist.
- Gerichte lassen sich pausieren (z. B. ausserhalb der Saison), ohne den Verlauf zu verlieren.
- Anzeige, wann ein Gericht zuletzt gegessen wurde, wann es wieder geplant ist und ob es fällig ist.

**Einstellungen**
- Mahlzeiten pro Tag frei festlegen (z. B. Mittag, Abend).
- Wochenablauf: pro Wochentag, welche Mahlzeiten geplant werden und wie viel Aufwand drinliegt.
- Wie weit der Plan reicht (Standard 14 Tage) und wie lange ein Gericht frühestens wieder drankommt.

**Plan**
- Fortlaufende Tage ab heute statt einer festen Woche, mit Kalenderwochen als Trennlinien.
- «Plan vorschlagen» füllt alle offenen und nicht fixierten Plätze.
- Pro Platz: Gericht direkt wählen, «Auswärts / nichts» oder «Reste», 📌 fixieren, 🎲 anderes
  Gericht, ⇄ verschieben (ziehen am Computer, antippen und Ziel wählen auf dem Handy).
- Was von Hand gewählt oder verschoben wird, ist automatisch fixiert.
- Vergangene Tage gelten als gegessen und bilden den Verlauf; unter «Frühere Tage» korrigierbar.

**So entsteht der Vorschlag**
Für jeden offenen Platz (in Datumsreihenfolge) bekommt jedes passende Gericht eine Punktzahl:
Abstand in Tagen zum nächsten Mal, an dem es gegessen wurde oder geplant ist, geteilt durch
seinen Zielabstand. Ausgeschlossen sind Gerichte, die zu aufwändig für den Tag sind, nicht zur
Mahlzeit passen, innerhalb des Mindestabstands liegen oder noch nicht die Hälfte ihres Abstands
erreicht haben. Gleiche Stichworte an Nachbartagen geben Abzug, etwas Zufall sorgt für
Abwechslung. Passt nichts, bleibt der Platz offen.

**Verlässlichkeit** (wie in der Budget-App)
- Eingaben werden sofort geprüft; ungültige Werte lassen sich nicht speichern.
- Beim Öffnen wird die ganze Datei geprüft; beschädigte Dateien werden abgelehnt.
- Jede Speicherung ist eine neue Version in der Datei; frühere Stände lassen sich wiederherstellen.
- Wurde die Datei inzwischen anderswo geändert, wird sie nicht stillschweigend überschrieben
  (in Browsern, die die Datei direkt speichern).
- Ein Zwischenstand bleibt im Browser erhalten, falls das Speichern vergessen geht.

## Sicherheit

- Die veröffentlichte Seite enthält eine Content-Security-Policy, die jede Verbindung nach
  aussen verbietet (`connect-src 'none'`, `form-action 'none'`).
- Dependabot meldet Sicherheitsupdates der verwendeten Pakete.
- **Keine Plan-Dateien ins Repository committen** – das Repository wird öffentlich.

## Speichern je nach Browser

| Gerät / Browser | Speichern |
|---|---|
| Computer mit Chrome oder Edge | überschreibt die geöffnete Datei direkt |
| Computer mit anderen Browsern (z. B. Safari, Firefox) | lädt die neue Version als Datei herunter |
| Smartphone / Tablet | öffnet das Teilen-Menü; dort einen Speicherort wählen und die alte Datei ersetzen |

## Dateiformat

```json
{
  "format": "meal-plan-app",
  "formatVersion": 1,
  "name": "Unser Essen",
  "revisions": [
    {
      "version": 1,
      "savedAt": "2026-12-13T10:00:00.000Z",
      "note": "Neuer Plan",
      "plan": {
        "meals": [
          { "id": "meal-1", "name": "Lasagne", "frequency": "occasional", "effort": "elaborate",
            "tags": ["Pasta"], "slotIds": [], "active": true, "lastCooked": "2026-11-20", "note": "" }
        ],
        "settings": {
          "slots": [{ "id": "slot-1", "name": "Mittag" }, { "id": "slot-2", "name": "Abend" }],
          "week": [[{ "slotId": "slot-2", "maxEffort": "normal" }], "… 7 Einträge, Montag zuerst"],
          "horizonDays": 14,
          "minRepeatDays": 5
        },
        "entries": [
          { "date": "2026-12-19", "slotId": "slot-2", "kind": "meal", "mealId": "meal-1", "pinned": true }
        ]
      }
    }
  ]
}
```

`slotIds: []` heisst «passt zu jeder Mahlzeit». `kind` ist `meal`, `out` (auswärts / nichts) oder
`leftovers` (Reste); `mealId` ist nur bei `meal` gesetzt.

## Entwickeln

Voraussetzung: Node.js 22.12 oder neuer.

```bash
npm install
npm run dev     # http://localhost:5173
npm run check   # Typecheck und Tests
npm run build   # statische Website nach dist/
npm run preview # gebaute Website lokal ansehen (mit Content-Security-Policy)
```

| Ordner | Inhalt |
|---|---|
| `src/domain/` | Datenmodell, Validierung, Bearbeiten, Verlauf, Vorschlag |
| `src/storage/` | Dateiformat mit Versionen, Prüfung und Konflikterkennung |
| `src/web/` | Oberfläche (React), Öffnen/Speichern von Dateien |
| `test/` | Tests (Vitest) mit fiktiven Daten |

Technik: TypeScript, React, Vite, zod.

## Veröffentlichen (GitHub Pages)

Bei jedem Push auf `main` testet und veröffentlicht
[`.github/workflows/deploy.yml`](.github/workflows/deploy.yml) die Website.
Einmalig im Repository einstellen: **Settings → Pages → Source: GitHub Actions**.
