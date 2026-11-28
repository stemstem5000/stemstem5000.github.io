# Finanzapp

Lokale Web-App für Vermögensplanung und Pensionsprojektion in der Schweiz.
Sie rechnet aus, wie sich dein Vermögen bis zur Pensionierung entwickelt und ob
die Rente am Ende reicht.

## Was die App kann

**Mandanten**
- Mehrere voneinander getrennte Pläne verwalten, z. B. deinen eigenen und den eines Freundes.
- Neue Mandanten starten leer oder werden aus einem JSON-Export wiederhergestellt.
- Mandanten umbenennen und löschen.

**Eingaben**
- Beliebig viele Anlagen mit Stand, monatlicher Sparrate und erwarteter Rendite,
  jeweils als Säule 3a oder frei verfügbar (3b). Optional ein Kurs (z. B. Bitcoin),
  der bis zur Pensionierung hochgerechnet wird.
- Annahmen: Pensionierungsjahr, Notgroschen, Nettolohn, Anzahl Monatslöhne,
  Entnahmerate, Inflation, AHV + PK und nötige Rente in Prozent des Lohns.
- Tatsächliche Jahresendstände vergangener Jahre. «Jahr abschliessen» übernimmt die
  aktuellen Stände als Ist-Werte und wechselt ins Folgejahr.

**Auswertung**
- Kennzahlen: Vermögen heute und bei Pensionierung (nominal und real), monatliche Rente
  aus eigenem Vermögen plus AHV/PK im Vergleich zum Bedarf, Sparrate und Sparquote.
- Diagramm der Vermögensentwicklung pro Anlage.
- Jahr-für-Jahr-Projektion bis zur Pensionierung.
- Kennzahlen pro Anlage: Anteile an Sparrate und Vermögen heute und bei Pensionierung.

**Verlässlichkeit**
- Eingaben werden sofort geprüft; ungültige Werte lassen sich nicht speichern.
- Kontrollen prüfen nach jeder Berechnung, ob die Zahlen in sich stimmig sind.
- Jede Speicherung ist eine neue Version: frühere Stände bleiben erhalten und lassen
  sich wiederherstellen. Gleichzeitige Änderungen werden erkannt statt überschrieben.
- Export eines Mandanten als JSON-Datei, z. B. als Backup.

## Starten

Voraussetzung: Node.js 24 oder neuer.

```bash
npm install
npm run dev
```

Dann http://localhost:5173 öffnen.

Produktiv: `npm run build && npm start`, danach läuft alles auf http://localhost:3001.

## Daten

Alle Daten bleiben auf deinem Rechner in `data/finanzapp.db` (SQLite). Der Ordner `data/`
ist von Git ausgeschlossen. Der Speicherort lässt sich mit `DATABASE_PATH` ändern.

Backup: die Datenbank bei gestoppter App kopieren, oder einzelne Mandanten im Tab
«Versionen» als JSON exportieren und bei Bedarf als neuen Mandanten wiederherstellen.

## Entwicklung

```bash
npm run check   # Typecheck und Tests
```

| Ordner | Inhalt |
|---|---|
| `src/domain/` | Berechnungen, Validierung und Kontrollen, ohne Abhängigkeit von UI oder Datenbank |
| `src/server/` | HTTP-API (Hono) und Speicherung (SQLite mit Migrationen) |
| `src/web/` | Oberfläche (React) |
| `test/` | Tests (Vitest) mit fiktiven Daten |

Technik: TypeScript, React, Vite, Hono, zod, Recharts, `node:sqlite`.
