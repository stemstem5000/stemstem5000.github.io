# Budget

Website für dein Monatsbudget: Einkommen eintragen, auf Kategorien und Positionen verteilen
und im Flussdiagramm sehen, wohin jeder Franken fliesst.

**Deine Daten bleiben bei dir.** Die Website hat keinen Server und keine Datenbank.
Jedes Budget ist eine JSON-Datei, die lokal auf deinem Gerät gespeichert wird – wo genau,
bestimmst du selbst. Du öffnest sie, bearbeitest sie und speicherst sie wieder.
Nichts davon wird hochgeladen.

**Website:** https://stemstem5000.github.io/budget/

## Was die App kann

**Eingaben** (alle Beträge pro Monat)
- Beliebig viele Einkommen, z. B. Lohn und Nebenverdienst.
- Beliebig viele Kategorien (z. B. Wohnen, Sparen, Abos). Eine Kategorie hat entweder einen
  eigenen Betrag oder setzt sich aus Positionen zusammen (z. B. Abos → Netflix, Handy).
- Kategorien und Positionen lassen sich umsortieren.
- **Finanzfluss-Import:** Ein Link aus dem Finanzfluss-Flussdiagramm-Rechner lässt sich beim
  Anlegen eines neuen Budgets einfügen. Der Link wird nur im Browser ausgelesen, nichts wird abgerufen.

**Auswertung**
- Kennzahlen: Einkommen, verteilter Betrag, nicht verteilt bzw. Fehlbetrag.
- Flussdiagramm (Sankey): Einkommen → Kategorien → Positionen, inkl. «Nicht verteilt»
  oder «Fehlbetrag».
- Tabelle aller Kategorien und Positionen mit Anteil am Einkommen.
- Kontrollen: Einkommen erfasst, Ausgaben im Rahmen, Kategorien mit Betrag, Summen stimmen.

**Verlässlichkeit**
- Eingaben werden sofort geprüft; ungültige Werte lassen sich nicht speichern.
- Beim Öffnen wird die ganze Datei geprüft; beschädigte Dateien werden abgelehnt.
- Jede Speicherung ist eine neue Version in der Datei; frühere Stände lassen sich
  wiederherstellen, und eine Kopie der Datei lässt sich jederzeit herunterladen.
- Wurde die Datei inzwischen anderswo geändert (z. B. auf einem anderen Gerät), wird sie
  nicht stillschweigend überschrieben (in Browsern, die die Datei direkt speichern).
- Ein Zwischenstand bleibt im Browser erhalten, falls du das Speichern vergisst oder
  der Tab geschlossen wird.

## Sicherheit

- Die veröffentlichte Seite enthält eine Content-Security-Policy, die jede Verbindung nach
  aussen verbietet (`connect-src 'none'`, `form-action 'none'`).
- Dependabot meldet Sicherheitsupdates der verwendeten Pakete.
- Der Zwischenstand im Browser ist unverschlüsselt; auf fremden Geräten beim Start «Verwerfen» wählen.
- Das GitHub-Konto mit Zwei-Faktor-Anmeldung schützen: wer Schreibrechte am Repository hat,
  bestimmt den ausgelieferten Code.
- **Keine Budget-Dateien ins Repository committen** – das Repository ist öffentlich.

## Speichern je nach Browser

| Gerät / Browser | Speichern |
|---|---|
| Computer mit Chrome oder Edge | überschreibt die geöffnete Datei direkt |
| Computer mit anderen Browsern (z. B. Safari, Firefox) | lädt die neue Version als Datei herunter |
| Smartphone / Tablet | öffnet das Teilen-Menü; dort einen Speicherort wählen und die alte Datei ersetzen |

Die Website lässt sich auf Smartphones zum Startbildschirm hinzufügen und startet dann
im Vollbild wie eine App.

## Dateiformat

Eine Datei pro Budget, mit allen Versionen:

```json
{
  "format": "budget-app",
  "formatVersion": 1,
  "name": "Mein Budget",
  "revisions": [
    {
      "version": 1,
      "savedAt": "2026-11-28T10:00:00.000Z",
      "note": "Neues Budget",
      "budget": {
        "incomes": [{ "id": "income-1", "name": "Lohn", "amount": 5000 }],
        "categories": [
          { "id": "category-1", "name": "Wohnen", "amount": 1800, "items": [] },
          { "id": "category-2", "name": "Abos", "amount": 0, "items": [
            { "id": "item-1", "name": "Handy", "amount": 30 }
          ] }
        ]
      }
    }
  ]
}
```

Hat eine Kategorie Positionen, ist ihr Total die Summe der Positionen; `amount` der Kategorie
gilt nur ohne Positionen.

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
| `src/domain/` | Datenmodell, Validierung, Auswertung, Flussdiagramm-Daten, Finanzfluss-Import |
| `src/storage/` | Dateiformat mit Versionen, Prüfung und Konflikterkennung |
| `src/web/` | Oberfläche (React), Öffnen/Speichern von Dateien |
| `test/` | Tests (Vitest) mit fiktiven Daten |

Technik: TypeScript, React, Vite, zod, Recharts.

## Veröffentlichen (GitHub Pages)

Bei jedem Push auf `main` testet und veröffentlicht
[`.github/workflows/deploy.yml`](.github/workflows/deploy.yml) die Website.
Einmalig im Repository einstellen: **Settings → Pages → Source: GitHub Actions**.
