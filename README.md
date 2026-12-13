# Mahlzeitenplan

Website für den Essensplan mehrerer Haushalte: Repertoire an Gerichten erfassen, einen Plan für
die nächsten Tage vorschlagen lassen und ihn anpassen – verschieben, fixieren, neu würfeln.
Alle Geräte eines Haushalts sehen denselben Plan.

Die App kennt zwei Arten, einen Plan zu führen – auf der Startseite wählbar:

- **Lokal:** Der Plan ist eine JSON-Datei auf deinem Gerät, wie bei der Budget-App. Kein Konto,
  keine Einladung, kein Server. Du öffnest und speicherst die Datei selbst; jede Speicherung ist
  eine Version in der Datei (die letzten 30 bleiben). Teilen geht nur, indem man die Datei weitergibt.
- **Gemeinsam:** Alle Geräte eines Haushalts sehen denselben Plan und gleichen sich automatisch ab
  (siehe unten). Braucht eine Einladung.

Beide Arten nutzen dieselben Ansichten für Plan, Gerichte und Einstellungen. Über «Mehr» →
«Kopie herunterladen» lässt sich ein Plan als lesbare Kopie sichern; diese Kopie öffnet die
Startseite unter «Plan-Datei öffnen» als neuen lokalen Plan. Ein Gerät, das bei einem Haushalt
angemeldet ist, öffnet beim Start den Modus, der zuletzt offen war; «← Start» führt zurück.

**Gemeinsam: verschlüsselt und nur auf Einladung.** Die Website hat keinen eigenen Server. Jeder Haushalt
speichert seinen Plan als Datei in einem privaten GitHub-Repository (`meals-data`) – verschlüsselt
im Browser mit der Passphrase des Haushalts. Ohne sie kann den Plan niemand lesen, auch nicht der
Admin oder GitHub. Neue Haushalte kann nur der Admin freigeben.

## Was die App kann

**Gerichte (Repertoire)**
- Als Karten mit Foto (ohne Foto ein Symbol nach Name oder Stichwort, z. B. 🍝 oder 🐟), Name, kurz «wie oft» und Aufwand, Stichworten und den Zutaten (ohne Zutaten: Anfang der Zubereitung);
  Suche und Sortierung. Ohne Foto bekommt jedes Gericht eine eigene Farbe.
- Antippen öffnet das Gericht mit grossem Foto und dem ganzen Rezept: Zutaten als Liste, daneben die Zubereitung (Links sind anklickbar).
  Ändern lässt es sich nur über «Bearbeiten».
- Fotos werden beim Hinzufügen verkleinert (höchstens 1200 px, JPEG). Sie liegen getrennt vom
  Plan: lokal in der Plan-Datei (Abschnitt `photos`), gemeinsam als eigene verschlüsselte Dateien
  unter `photos/<Haushalt>/` im Daten-Repository. Auf dem Gerät werden sie zwischengespeichert.
- Pro Gericht: wie oft (oft ~wöchentlich, regelmässig ~2–3 Wochen, gelegentlich ~monatlich,
  selten ~alle 2–3 Monate), Aufwand (schnell, normal, aufwändig), Stichworte, passende
  Mahlzeiten, Zutaten (eine pro Zeile; «Für die Sauce:» wird Zwischentitel, «Für 4 Personen»
  ein Hinweis), Zubereitung (freier Text), Notiz. Rezepte aus der Zeit vor den zwei Feldern werden
  an ihren Überschriften «Zutaten» und «Zubereitung» automatisch aufgeteilt.
- «Zuletzt gekocht» als Startwert, damit der erste Vorschlag weiss, was länger her ist.
- Gerichte lassen sich pausieren (z. B. ausserhalb der Saison), ohne den Verlauf zu verlieren.
- Anzeige, wann ein Gericht zuletzt gegessen wurde, wann es wieder geplant ist und ob es fällig ist.

**Veröffentlichte Rezepte (nur gemeinsamer Modus)**
- Unter «Gerichte» wechselt «Eigene / Veröffentlicht» zwischen dem eigenen Repertoire und dem, was
  alle Haushalte veröffentlicht haben.
- Ein eigenes Gericht lässt sich in seiner Ansicht veröffentlichen. Name, Aufwand, Stichworte, Rezept
  und Foto sind dann für alle Haushalte lesbar. Spätere Änderungen werden
  veröffentlicht, wenn man das Bearbeiten mit «Fertig» abschliesst; «Zurückziehen» nimmt es wieder weg.
- «Übernehmen» nimmt ein fremdes Rezept ins eigene Repertoire. Es bleibt mit dem Original verbunden:
  Neue Versionen kommen von selbst. Ändern lässt sich nur die Planung (wie oft, passende Mahlzeiten,
  zuletzt gekocht, Notiz, pausieren).
- «Als Kopie übernehmen» (in der Liste oder beim übernommenen Gericht) macht daraus ein eigenes
  Gericht, das sich frei bearbeiten und selbst veröffentlichen lässt. Es folgt dem Original nicht mehr.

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

**Gemeinsam nutzen**
- Änderungen werden automatisch gespeichert, aber nicht nach jedem Tastendruck, weil jede Speicherung
  ein Commit ist. Gespeichert wird beim Abschliessen eines Gerichts («Fertig», ✕, Escape), einige
  Sekunden nach Klicks im Plan oder Änderungen der Einstellungen (mehrere Klicks ergeben einen
  Commit), beim Verlassen der App und spätestens 30 Sekunden nach der letzten Eingabe.
- Die App schaut alle 30 Sekunden und beim Zurückkehren in die App nach Änderungen anderer Geräte.
- Ändern zwei Geräte gleichzeitig etwas, werden beide Änderungen zusammengeführt (pro Gericht und
  pro Platz im Plan); nur wenn beide dasselbe geändert haben, gilt die eigene Änderung.
- Jede Speicherung ist ein Commit im Daten-Repository; unter «Mehr» lassen sich frühere Stände
  wiederherstellen (Speicherungen höchstens 10 Minuten auseinander erscheinen als eine Bearbeitung,
  aufklappbar) und eine unverschlüsselte Kopie herunterladen.

## Wie die Daten geschützt sind

```
meals-data (privates Repository)
├── registry.json                  Haushaltsverzeichnis, vom Admin signiert
├── households/<id>.json           Plan eines Haushalts, verschlüsselt
├── households/<id>.signing.json   Signaturschlüssel des Haushalts, verschlüsselt
├── photos/<id>/<foto>.json        Fotos eines Haushalts, verschlüsselt
└── public/                        Veröffentlichte Rezepte, für alle Haushalte lesbar
    ├── keys/<id>.json             öffentlicher Schlüssel eines Haushalts
    ├── recipes/<id>/<rezept>.json Rezept, vom Haushalt signiert
    └── photos/<foto>.json         Foto; die ID ist aus dem Inhalt berechnet
```

- **Verschlüsselung:** AES-GCM mit 256 Bit; der Schlüssel wird mit PBKDF2-SHA-256 (600 000
  Durchgänge) aus der Passphrase abgeleitet. Die Verschlüsselung ist an die Haushalts-ID gebunden:
  Eine kopierte oder veränderte Datei lässt sich nicht öffnen.
- **Auf dem Gerät:** Der Token liegt im Browser-Speicher, der Schlüssel als nicht auslesbarer
  CryptoKey in IndexedDB. «Auf diesem Gerät abmelden» entfernt beides.
- **Haushaltsverzeichnis:** mit ECDSA P-256 signiert. Der öffentliche Schlüssel steht im Code der
  App (`src/web/config.ts`), den privaten hat nur der Admin. Die App öffnet nur Haushalte aus einem
  korrekt signierten Verzeichnis; ist die neueste Version gefälscht, nimmt sie die letzte gültige
  aus der Geschichte (bis 500 Versionen zurück), sonst die letzte, die das Gerät selbst geprüft hat.
- **Versionszähler:** Jede Speicherung erhöht einen Zähler, der mit dem Plan verschlüsselt ist. Ein
  Gerät merkt sich den höchsten gesehenen Stand und lehnt ältere Dateien ab – so fällt auf, wenn
  jemand eine alte Version zurückschreibt.
- **Reparatur:** Ist die Datei eines Haushalts gelöscht, beschädigt, ersetzt oder zurückgesetzt,
  sucht die App im Verlauf die Version mit dem höchsten Zähler, die sich mit dem Schlüssel öffnen
  lässt, und stellt sie wieder her.
- **Grenzen:** GitHub-Tokens gelten fürs ganze Repository. Wer einen Token hat, kann darin Dateien
  schreiben – aber keine fremden Pläne lesen, keinen Haushalt freischalten und dank Branch-Schutz
  nichts endgültig löschen. Jeder Haushalt hat einen eigenen Token, der sich einzeln sperren lässt.
  Alle Tokens gehören dem Admin-Account: Commits zeigen nicht, welcher Haushalt sie gemacht hat.
  Einen Haushalt, der seine Passphrase noch nicht gewählt hat, kann ein anderer Token-Inhaber
  blockieren, indem er die Datei zuerst anlegt; dann den Haushalt entfernen und neu hinzufügen.
- **Veröffentlichte Rezepte:** nicht verschlüsselt, aber von ihrem Haushalt signiert (ECDSA P-256).
  Beim ersten Veröffentlichen legt die App das Schlüsselpaar an. Der private Teil liegt
  verschlüsselt beim Haushalt, der öffentliche unter `public/keys/`. Für jeden Haushalt gilt der
  erste öffentliche Schlüssel, der je dort lag (laut Verlauf). Jedes Gerät merkt sich die Schlüssel,
  die es gesehen hat. Ein Rezept, das ein anderer Haushalt verändert oder unter fremdem Namen
  ablegt, besteht die Prüfung nicht und wird nicht angezeigt. Übernommene Gerichte gehen nie auf
  eine ältere Version zurück. Grenze: Wer zuerst einen Schlüssel für einen fremden Haushalt
  hinterlegt, sperrt diesem das Veröffentlichen (die App meldet das). Löschen kann ein Rezept jeder
  Token-Inhaber. Wer es übernommen hat, behält die letzte Version. Damit «der erste Schlüssel» nicht
  durch Umschreiben des Verlaufs ausgehebelt wird, muss Force-Push auf `meals-data` gesperrt sein.
- Die veröffentlichte Seite erlaubt per Content-Security-Policy nur Verbindungen zur GitHub-API.

## Einrichten (einmalig, Admin)

1. **Daten-Repository:** auf GitHub ein privates Repository `meals-data` anlegen (mit README, damit
   `main` existiert).
2. **Branch-Schutz:** `meals-data` → Settings → Rules → Rulesets → New branch ruleset, Ziel
   «Default branch», «Restrict deletions» und «Block force pushes» aktivieren.
3. **Admin-Token:** GitHub → Settings → Developer settings → Fine-grained tokens → Generate:
   Repository access «Only select repositories» → `meals-data`, Permissions → Contents «Read and
   write». Ablaufdatum wählen (z. B. ein Jahr).
4. **Admin-Schlüssel:** die App mit `#admin` am Ende der Adresse öffnen → «Schlüssel erzeugen».
   Den privaten Schlüssel im Passwortmanager speichern, den öffentlichen in `src/web/config.ts`
   (`PUBLISHED_ADMIN_PUBLIC_KEY`) eintragen und pushen.
5. **Haushalt hinzufügen:** `#admin` → mit privatem Schlüssel und Admin-Token verbinden →
   Bezeichnung eingeben → «Hinzufügen». Für den Haushalt einen eigenen Token wie in Schritt 3
   erstellen und eintragen → Einladungslink kopieren und auf sicherem Weg schicken.
6. **Haushalt:** öffnet den Link, wählt eine Passphrase und kann weitere Personen unter «Mehr» mit
   demselben Link einladen.

**Anfrage aus der App:** Auf der Startseite kann ein neuer Haushalt unter «Noch keine Einladung?»
Namen und eine kurze Nachricht eingeben und «Anfrage teilen». Die App erzeugt daraus einen Link
(`#request=…`, ohne Geheimnisse) und öffnet zum Senden das Teilen-Menü oder kopiert den Link.
Öffnet der Admin den Link, zeigt der Admin-Bereich die Anfrage. Nach dem Anmelden genügen
«Freischalten», das Eintragen des neuen Tokens und das Zurückschicken des Einladungslinks. Der Link
beweist nicht, wer ihn geschickt hat: Freischalten nur, wenn er wirklich von diesem Haushalt kommt.

Einen Haushalt entfernen: in `#admin` «Entfernen» und seinen Token auf GitHub löschen.
Läuft ein Token ab: neuen Token erstellen und unter «Einladungslink» einen neuen Link erzeugen.

## Entwickeln

Voraussetzung: Node.js 22.12 oder neuer.

```bash
npm install
npm run dev     # http://localhost:5173 – Token «dev» speichert im Browser statt auf GitHub
npm run check   # Typecheck und Tests
npm run build   # statische Website nach dist/
npm run preview # gebaute Website lokal ansehen (mit Content-Security-Policy)
```

| Ordner | Inhalt |
|---|---|
| `src/domain/` | Datenmodell, Validierung, Bearbeiten, Verlauf, Vorschlag, Zusammenführen |
| `src/storage/` | Verschlüsselung, Haushaltsdatei, signiertes Verzeichnis, GitHub-Zugriff, Abgleich |
| `src/web/` | Oberfläche (React), Gerätespeicher, Einladungen, Admin-Bereich |
| `test/` | Tests (Vitest) mit fiktiven Daten |

Technik: TypeScript, React, Vite, zod.

## Veröffentlichen (GitHub Pages)

Bei jedem Push auf `main` testet und veröffentlicht
[`.github/workflows/deploy.yml`](.github/workflows/deploy.yml) die Website.
Einmalig im Repository einstellen: **Settings → Pages → Source: GitHub Actions**.
Für ein privates App-Repository braucht es GitHub Pro (oder das Repository öffentlich machen –
es enthält nur Code, keine Daten).
