# Finanzplan

Website für Vermögensplanung und Pensionsprojektion in der Schweiz. Sie rechnet aus,
wie sich dein Vermögen bis zur Pensionierung entwickelt und ob die Rente am Ende reicht.

**Deine Daten bleiben bei dir.** Die Website hat keinen Server und keine Datenbank.
Jeder Plan ist eine JSON-Datei, die lokal auf deinem Gerät gespeichert wird – wo genau,
bestimmst du selbst. Du öffnest sie, bearbeitest sie und speicherst sie wieder.
Nichts davon wird hochgeladen.

**Website:** https://stemstem5000.github.io/finanzapp/

## Was die App kann

**Mandanten**
- Jeder Mandant ist eine eigene Datei, z. B. deine und die eines Freundes.
- Neuer Mandant: Ein Assistent fragt Schritt für Schritt Person, Einkommen, Notgroschen,
  Säule 3a, weitere Anlagen und Annahmen ab, erklärt jede Angabe und zeigt am Schluss,
  ob die Vorsorgelücke geschlossen ist – und falls nicht, wie viel Vermögen dafür fehlt.
  Alternativ lässt sich ein leerer Plan anlegen. Beim ersten Speichern entsteht die Datei.
- Ungespeicherte Arbeit lässt sich auf der Startseite mit «Weiterarbeiten» fortsetzen.

**Eingaben**
- Beliebig viele Anlagen mit Stand, monatlicher Sparrate und erwarteter Rendite bzw. Zins,
  jeweils als Säule 3a, frei verfügbar investiert (3b) oder Liquidität (z. B. Notgroschen;
  zählt nicht zum investierten Vermögen). Optional ein Kurs (z. B. Bitcoin), der bis zur
  Pensionierung hochgerechnet wird.
- Annahmen: Pensionierungsjahr, Nettolohn, Anzahl Monatslöhne, Entnahmerate, Inflation,
  AHV + PK und nötige Rente in Prozent des Lohns.
- Tatsächliche Werte vergangener Jahre: Stand am Jahresende und im Jahr eingezahlter
  Betrag pro Anlage (Entnahmen negativ). «Jahr abschliessen» übernimmt die aktuellen
  Stände und die geplanten Sparraten und wechselt ins Folgejahr; frühere Jahre lassen
  sich mit «+ Jahr … hinzufügen» nachträglich erfassen.

**Auswertung**
- Kennzahlen: Vermögen heute (total, investiert in 3a + 3b, ohne 3a) und bei Pensionierung (nominal und real), monatliche Rente
  aus eigenem Vermögen plus AHV/PK im Vergleich zum Bedarf, Sparrate und Sparquote.
- Diagramm der Vermögensentwicklung pro Anlage.
- Jahr-für-Jahr-Projektion bis zur Pensionierung.
- Kennzahlen pro Anlage: Anteile an Sparrate und Vermögen heute und bei Pensionierung.
- Erzielte Rendite pro Jahr und Anlage aus der Historie (Modified-Dietz-Methode:
  Einzahlungen zählen halb, weil sie übers Jahr verteilt fliessen), dazu pro Anlage
  Gewinn, Einzahlungen und Ø Rendite p.a. im Vergleich zur Annahme der Projektion.
  Dafür braucht es zwei aufeinanderfolgende Jahre in der Historie.

**Verlässlichkeit**
- Eingaben werden sofort geprüft; ungültige Werte lassen sich nicht speichern.
- Beim Öffnen wird die ganze Datei geprüft; beschädigte Dateien werden abgelehnt
  statt falsch angezeigt.
- Kontrollen prüfen nach jeder Berechnung, ob die Zahlen in sich stimmig sind.
- Jede Speicherung ist eine neue Version in der Datei; frühere Stände lassen sich
  wiederherstellen, und eine Kopie der Datei lässt sich jederzeit herunterladen.
- Wurde die Datei inzwischen anderswo geändert (z. B. auf einem anderen Gerät), wird sie
  nicht stillschweigend überschrieben (in Browsern, die die Datei direkt speichern).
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

Wie gespeichert wird, hängt davon ab, was der Browser erlaubt:

| Gerät / Browser | Speichern |
|---|---|
| Computer mit Chrome oder Edge | überschreibt die geöffnete Datei direkt |
| Computer mit anderen Browsern (z. B. Safari, Firefox) | lädt die neue Version als Datei herunter |
| Smartphone / Tablet | öffnet das Teilen-Menü; dort einen Speicherort wählen und die alte Datei ersetzen |

Die Website lässt sich auf Smartphones zum Startbildschirm hinzufügen und startet dann
im Vollbild wie eine App (im Browser-Menü «Zum Home-Bildschirm» bzw. «Zum Startbildschirm
hinzufügen»).

Wer dieselbe Datei auf mehreren Geräten nutzen will, legt sie in einen synchronisierten
Ordner (z. B. einen Cloud-Speicher). Am Computer ist dann ein Browser bequem, der die
Datei direkt überschreibt.

## Dateiformat

Eine Datei pro Mandant, mit allen Versionen:

```json
{
  "format": "finanzapp-plan",
  "formatVersion": 2,
  "name": "Anna",
  "revisions": [
    { "version": 1, "savedAt": "2026-11-28T10:00:00.000Z", "note": "Neuer Mandant", "plan": { "…": "…" } }
  ]
}
```

Dateien aus früheren Versionen der App lassen sich direkt öffnen und werden beim
nächsten Speichern ins aktuelle Format übernommen (`src/storage/migrations.ts`):
reine Plan-Exporte werden zu Version 1, und der frühere feste Notgroschen wird zu
einer Anlage «Notgroschen» der Kategorie Liquidität – auch in der Historie, sodass
alle Totale gleich bleiben.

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
