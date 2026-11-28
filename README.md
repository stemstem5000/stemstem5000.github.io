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

## Mandanten

Beim Start wählst du einen **Mandanten** – z. B. dich selbst oder einen Freund, für den du
eine Projektion machst. Jeder Mandant hat einen eigenen Plan mit eigenem Versionsverlauf.
Ein neuer Mandant startet immer mit einem leeren Plan (keine Anlagen, alle Beträge 0);
nur allgemeine Annahmen wie Inflation oder Entnahmerate sind vorbelegt.
Die Adresse (`#/mandant/<id>`) lässt sich als Lesezeichen speichern.

## Eigene Daten – bleiben lokal

Alles Persönliche liegt im Ordner `data/`, der nicht ins Git kommt:

| Pfad | Inhalt |
|---|---|
| `data/finanzapp.db` | alle Mandanten inkl. aller Versionen (SQLite) |

**Backup:** `data/finanzapp.db` kopieren (bei gestoppter App) oder pro Mandant im Tab
«Versionen» als JSON exportieren. Der Pfad lässt sich über `DATABASE_PATH` ändern,
z. B. um die Daten in einem verschlüsselten oder synchronisierten Ordner abzulegen.

Ältere Datenbanken (vor den Mandanten) werden beim Start automatisch migriert: der
bisherige Plan wird zum Mandanten «Mein Plan».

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
  server/   HTTP-API (Hono) und Persistenz (node:sqlite)
    database.ts       Schema-Migrationen, Transaktionen
    clientService.ts  Mandanten anlegen (mit leerem Plan), umbenennen, löschen
    revisionStore.ts  Versionen eines Mandanten (append-only)
    planService.ts    Validierung + Optimistic Locking pro Mandant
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
| GET    | `/api/clients` | Mandanten |
| POST   | `/api/clients` | mit leerem Plan anlegen: `{ name }` |
| PATCH  | `/api/clients/:id` | umbenennen: `{ name }` |
| DELETE | `/api/clients/:id` | löschen inkl. aller Versionen |
| GET    | `/api/clients/:id/plan` | aktueller Plan mit Version |
| PUT    | `/api/clients/:id/plan` | speichern: `{ expectedVersion, plan, note? }` |
| GET    | `/api/clients/:id/evaluation` | Projektion, Kennzahlen, Kontrollen |
| GET    | `/api/clients/:id/revisions` | Versionsliste |
| POST   | `/api/clients/:id/revisions/:version/restore` | wiederherstellen: `{ expectedVersion }` |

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
