# Finanzplan

Website für Vermögensplanung und Pensionsprojektion in der Schweiz. Sie rechnet aus,
wie sich dein Vermögen bis zur Pensionierung entwickelt und ob die Rente am Ende reicht.

**Deine Daten bleiben bei dir.** Die Website hat keinen Server und keine Datenbank.
Jeder Plan ist eine JSON-Datei auf deinem Gerät, z. B. in iCloud Drive. Du öffnest sie,
bearbeitest sie und speicherst sie wieder. Nichts davon wird hochgeladen.

**Website:** https://stemstem5000.github.io/finanzapp/

## Was die App kann

**Mandanten**
- Jeder Mandant ist eine eigene Datei, z. B. deine und die eines Freundes.
- Neuer Mandant: startet mit einem leeren Plan; beim ersten Speichern entsteht die Datei.
- Ungespeicherte Arbeit lässt sich auf der Startseite mit «Weiterarbeiten» fortsetzen.

**Eingaben**
- Beliebig viele Anlagen mit Stand, monatlicher Sparrate und erwarteter Rendite,
  jeweils als Säule 3a oder frei verfügbar (3b). Optional ein Kurs (z. B. Bitcoin),
  der bis zur Pensionierung hochgerechnet wird.
- Annahmen: Pensionierungsjahr, Notgroschen, Nettolohn, Anzahl Monatslöhne,
  Entnahmerate, Inflation, AHV + PK und nötige Rente in Prozent des Lohns.
- Tatsächliche Jahresendstände vergangener Jahre. «Jahr abschliessen» übernimmt die
  aktuellen Stände als Ist-Werte und wechselt ins Folgejahr; frühere Jahre lassen sich
  mit «+ Jahr … hinzufügen» nachträglich erfassen.

**Auswertung**
- Kennzahlen: Vermögen heute und bei Pensionierung (nominal und real), monatliche Rente
  aus eigenem Vermögen plus AHV/PK im Vergleich zum Bedarf, Sparrate und Sparquote.
- Diagramm der Vermögensentwicklung pro Anlage.
- Jahr-für-Jahr-Projektion bis zur Pensionierung.
- Kennzahlen pro Anlage: Anteile an Sparrate und Vermögen heute und bei Pensionierung.

**Verlässlichkeit**
- Eingaben werden sofort geprüft; ungültige Werte lassen sich nicht speichern.
- Beim Öffnen wird die ganze Datei geprüft; beschädigte Dateien werden abgelehnt
  statt falsch angezeigt.
- Kontrollen prüfen nach jeder Berechnung, ob die Zahlen in sich stimmig sind.
- Jede Speicherung ist eine neue Version in der Datei; frühere Stände lassen sich
  wiederherstellen, und eine Kopie der Datei lässt sich jederzeit herunterladen.
- Wurde die Datei inzwischen anderswo geändert (z. B. auf dem iPhone), wird sie nicht
  stillschweigend überschrieben (in Chrome und Edge, die die Datei direkt speichern).
- Ein Zwischenstand bleibt im Browser erhalten, falls du das Speichern vergisst oder
  der Tab geschlossen wird.

> **Hinweis:** Die Berechnungen sind vereinfachte Modellrechnungen auf Basis deiner
> eigenen Annahmen – keine Finanz-, Steuer- oder Vorsorgeberatung. Tatsächliche Renditen,
> Renten und Inflation können stark abweichen.

## Sicherheit

- Die veröffentlichte Seite enthält eine Content-Security-Policy, die jede Verbindung nach
  aussen verbietet (`connect-src 'none'`, `form-action 'none'`). Selbst ein fehlerhaftes oder
  kompromittiertes Paket könnte keine Daten verschicken.
- Dependabot meldet Sicherheitsupdates der verwendeten Pakete.
- Der Zwischenstand im Browser ist unverschlüsselt; auf fremden Geräten beim Start «Verwerfen» wählen.
- Wer Schreibrechte am Repository hat, bestimmt den ausgelieferten Code. Das GitHub-Konto
  deshalb mit Zwei-Faktor-Anmeldung schützen.

## Speichern je nach Browser

| Browser | Speichern |
|---|---|
| Chrome, Edge (Mac/PC) | überschreibt die geöffnete Datei direkt |
| Safari (Mac) | lädt die neue Version als Datei herunter |
| iPhone / iPad | öffnet das Teilen-Menü: «In Dateien sichern» wählen und die alte Datei ersetzen |

Tipp fürs iPhone: In Safari «Teilen» → «Zum Home-Bildschirm». Dann startet die App
im Vollbild wie eine normale App.

Am Mac ist Chrome oder Edge am bequemsten: Die Datei in iCloud Drive wird direkt
aktualisiert und ist danach auch auf dem iPhone auf dem neuesten Stand.

## Dateiformat

Eine Datei pro Mandant, mit allen Versionen:

```json
{
  "format": "finanzapp-plan",
  "formatVersion": 1,
  "name": "Anna",
  "revisions": [
    { "version": 1, "savedAt": "2026-11-28T10:00:00.000Z", "note": "Neuer Mandant", "plan": { "…": "…" } }
  ]
}
```

Dateien aus früheren Versionen der App (reiner Plan-Export) lassen sich direkt öffnen
und werden beim nächsten Speichern ins aktuelle Format übernommen.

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
| `src/domain/` | Berechnungen, Validierung und Kontrollen |
| `src/storage/` | Dateiformat mit Versionen, Prüfung und Konflikterkennung |
| `src/web/` | Oberfläche (React), Öffnen/Speichern von Dateien |
| `test/` | Tests (Vitest) mit fiktiven Daten |

Technik: TypeScript, React, Vite, zod, Recharts.

## Veröffentlichen (GitHub Pages)

Bei jedem Push auf `main` testet und veröffentlicht
[`.github/workflows/deploy.yml`](.github/workflows/deploy.yml) die Website.
Einmalig im Repository einstellen: **Settings → Pages → Source: GitHub Actions**.
