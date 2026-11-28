# Finanzapp

Web-App für Vermögensplanung und Pensionsprojektion (Schweiz: Säule 3a, frei verfügbares
Vermögen, AHV/PK). Entstanden als Ersatz für eine Excel-Tabelle: dieselben Berechnungen,
aber mit Validierung, Versionierung und Konsistenzprüfungen.

## Starten

```bash
npm install
npm run dev        # API (Port 3001) + Web-UI (http://localhost:5173)
```

Produktion: `npm run build && npm start` → http://localhost:3001

## Eigene Daten – bleiben lokal

Alles Persönliche liegt im Ordner `data/`, der nicht ins Git kommt:

| Datei | Inhalt |
|---|---|
| `data/finanzapp.db` | deine Daten inkl. aller Versionen (SQLite) |
| `data/seed.json` | optional: Startplan für eine leere Datenbank |

Beim ersten Start mit leerer Datenbank wird `data/seed.json` geladen, falls vorhanden,
sonst ein fiktiver Beispielplan (`src/server/examplePlan.ts`). Danach arbeitest du nur
noch in der App; jede Speicherung landet in der Datenbank.

**Backup:** Im Tab «Versionen» → «Als JSON exportieren» und die Datei als
`data/seed.json` (oder irgendwo sicher) ablegen. Zum Neuaufsetzen: `data/finanzapp.db*`
löschen und die App neu starten – sie importiert dann `data/seed.json`.

Pfade lassen sich über `DATABASE_PATH` und `SEED_PATH` ändern, z. B. um die Daten in
einem verschlüsselten oder synchronisierten Ordner abzulegen.

Eigene Tests gegen die eigenen Zahlen gehören nach `test/local/` (ebenfalls ignoriert,
läuft aber bei `npm test` mit).

```bash
npm run check      # Typecheck + Tests
```

## Architektur

```
src/
  domain/   Reine Fachlogik ohne Abhängigkeiten auf UI/DB – läuft in Browser und Server
    plan.ts         Datenmodell: nur Eingaben, keine abgeleiteten Werte
    projection.ts   Jahresprojektion (Excel-Spalten F–AH)
    summary.ts      Kennzahlen (Excel-Dashboard B5:D33)
    checks.ts       Konsistenzprüfungen (Excel «Kontrolle» B3:D3, erweitert)
    validation.ts   Schema + fachliche Invarianten (zod)
    planEdits.ts    Unveränderliche Bearbeitungsoperationen, z. B. «Jahr abschliessen»
  server/   HTTP-API (Hono), Persistenz (node:sqlite), Startplan-Laden
  web/      React-UI
test/       Vitest (mit fiktivem Testplan in test/fixtures.ts)
```

### Konsistenzschicht

1. **Single Source of Truth** – gespeichert werden nur Eingaben; alle Zahlen werden
   aus dem Plan berechnet und können nicht auseinanderlaufen.
2. **Validierung an jeder Grenze** – derselbe Validator prüft live im Browser, beim
   Speichern auf dem Server und beim Lesen aus der Datenbank.
3. **Fachliche Invarianten** – z. B. Pensionierungsjahr nach aktuellem Jahr, eindeutige
   Anlage-IDs, Historie nur für vergangene Jahre und nur für bekannte Anlagen.
   Entfernt man eine Anlage, wird sie auch aus der Historie entfernt.
4. **Optimistic Locking** – jede Speicherung nennt die erwartete Version; parallele
   Änderungen werden erkannt (HTTP 409) statt still überschrieben.
5. **Append-only Versionierung** – jede Speicherung ist eine neue Version (atomar in
   einer Transaktion). Alte Stände lassen sich wiederherstellen.
6. **Rechenkontrollen** – nach jeder Berechnung werden Integritätsprüfungen
   ausgewertet und angezeigt.

### API

| Methode | Pfad | Zweck |
|---|---|---|
| GET  | `/api/plan` | aktueller Plan mit Version |
| PUT  | `/api/plan` | speichern: `{ expectedVersion, plan, note? }` |
| GET  | `/api/evaluation` | berechnete Projektion, Kennzahlen, Kontrollen |
| GET  | `/api/revisions` | Versionsliste |
| POST | `/api/revisions/:version/restore` | Version wiederherstellen: `{ expectedVersion }` |

## Abweichungen und Erweiterungen gegenüber dem Excel

- Anlagen sind frei definierbar; jede Anlage ist Säule 3a oder frei (3b).
  Ein optionaler Kurs (z. B. Bitcoin-Preis) wird bis zur Pensionierung hochgerechnet.
- In Excel fest codierte Annahmen sind jetzt Eingaben: AHV + PK (60 % des Lohns),
  nötige Rente (80 %), Anzahl Monatslöhne (13).
- «Jahr abschliessen» übernimmt die aktuellen Stände als Ist-Werte und wechselt ins Folgejahr.
- Zusätzliche Kontrolle: aktuelles Jahr im Plan entspricht dem heutigen Datum.

Bewusst übernommene Excel-Logik:

- Im laufenden Jahr wird nur der Restbetrag der Sparraten addiert (inkl. laufendem Monat), ohne Rendite.
- «Anteil Sparen» setzt die volle Jahressparrate ins Verhältnis zum Zuwachs – auch im laufenden Jahr.
- Der Notgroschen wird über alle Jahre konstant gehalten und nicht verzinst.
