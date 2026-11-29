# Budget

Website für dein Monatsbudget: Einkommen eintragen, auf Kategorien und Positionen verteilen
und im Flussdiagramm sehen, wohin jeder Franken fliesst.

**Deine Daten bleiben bei dir.** Die Website hat keinen Server und keine Datenbank.
Jedes Budget ist eine JSON-Datei, die lokal auf deinem Gerät gespeichert wird – wo genau,
bestimmst du selbst. Du öffnest sie, bearbeitest sie und speicherst sie wieder.
Nichts davon wird hochgeladen.

**Website:** https://stemstem5000.github.io/budget/

## Was die App kann

**Assistent für neue Budgets**
- Fragt Schritt für Schritt Einkommen (ein 13. Monatslohn wird auf 12 Monate verteilt) und Fixkosten ab.
- Schlägt eine Aufteilung in drei Töpfe vor – Fixkosten, Lebensstil & Rückstellungen, Sparen & Vorsorge –
  und erklärt, was sie bedeuten: 50/30/20 (Klassiker), 60/20/20 (hohe Fixkosten) oder 50/20/30 (Sparfokus).
  Empfohlen wird das Modell, das zu den eingegebenen Fixkosten passt.
- Macht Vorschläge für Notgroschen, Säule 3a, Anlegen, Rückstellungen und Freizeit, die sich anpassen lassen.
- Zeigt am Schluss, ob das Budget aufgeht und wie es im Vergleich zum gewählten Modell aussieht.
- Wer lieber selbst einträgt, legt das Budget leer an.

**Eingaben** (alle Beträge pro Monat)
- Beliebig viele Einkommen, z. B. Lohn und Nebenverdienst.
- Beliebig viele Kategorien (z. B. Wohnen, Sparen, Abos). Eine Kategorie hat entweder einen
  eigenen Betrag oder setzt sich aus Positionen zusammen (z. B. Abos → Netflix, Handy).
- Kategorien und Positionen lassen sich umsortieren.

**Auswertung**
- Kennzahlen: Einkommen, verteilter Betrag, nicht verteilt bzw. Fehlbetrag.
- Flussdiagramm (Sankey): Einkommen → Kategorien → Positionen, inkl. «Nicht verteilt»
  oder «Fehlbetrag».
- Umschalter «Fluss / Torte»: alternativ ein Ringdiagramm der Kategorien als Anteil am
  Einkommen. Die gewählte Ansicht merkt sich der Browser.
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
| `src/domain/` | Datenmodell, Validierung, Auswertung, Flussdiagramm-Daten |
| `src/storage/` | Dateiformat mit Versionen, Prüfung und Konflikterkennung |
| `src/web/` | Oberfläche (React), Öffnen/Speichern von Dateien |
| `test/` | Tests (Vitest) mit fiktiven Daten |

Technik: TypeScript, React, Vite, zod, Recharts.

## Veröffentlichen (GitHub Pages)

Bei jedem Push auf `main` testet und veröffentlicht
[`.github/workflows/deploy.yml`](.github/workflows/deploy.yml) die Website.
Einmalig im Repository einstellen: **Settings → Pages → Source: GitHub Actions**.
