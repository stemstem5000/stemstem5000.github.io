# Konzept: Einkaufen

Stand 23. Dezember 2026. Alle drei Etappen sind gebaut (`apps/shopping`).

## Worum es geht

Eine gemeinsame Einkaufsliste. Zu Hause füllt sie sich aus dem Wochenplan, aus Rezepten und von Hand;
im Laden hakt man sie ab, auch ohne Empfang und auch zu zweit.

Eigene App unter `/shopping/`, nicht ein Tab in Kochen: Im Laden soll sie mit einem Tipp offen sein, und sie
taugt auch für Putzmittel und für Leute ohne Essensplan.

## So fühlt es sich an

**Liste (Startseite).** Oben ein Eingabefeld: «2 l Milch» tippen, Enter, fertig. Beim Tippen schlägt die App
frühere Artikel vor. Darunter die offenen Artikel nach Abteilung, in der Reihenfolge des Ladens. Ein Tipp hakt
ab; Abgehaktes rutscht nach unten unter «Im Wagen». «Einkauf fertig» räumt es weg.

**Aus dem Plan.** Die App zeigt die Gerichte der nächsten Tage aus Kochen. Man wählt Gerichte und pro Gericht
½×, 1×, 1½× oder 2×. Danach kommt eine Übersicht aller Zutaten zum Abwählen, was noch da ist. Was unter «Immer
im Haus» steht (Salz, Öl, Pfeffer), ist schon abgewählt. Übernommene Gerichte sind markiert, damit nichts
doppelt auf die Liste kommt.

**Aus einem Rezept.** In Kochen und Backen steht beim Rezept «Auf die Einkaufsliste». Der Knopf öffnet
Einkaufen mit derselben Übersicht.

**Alles Geplante.** Ein Knopf nimmt alles Geplante auf einmal, in Kochen beim Plan und in Einkaufen. In
Einkaufen lassen sich auch ungeplante Gerichte und alle Rezepte aus Backen wählen, nur nach Namen: Angeschaut
werden Rezepte in ihrer App.

**Kommentar.** Zu jedem Artikel, zum Beispiel «die grosse Packung».

**Mehr.** Abteilungen ordnen und umbenennen, «Immer im Haus», Leute einladen, Verlauf, Datei herunterladen; wie
in den anderen Apps.

## Zutaten zusammenzählen

Zutaten sind heute freier Text, eine pro Zeile, und das bleibt so. Einkaufen liest jede Zeile beim Übernehmen
in Menge, Einheit und Artikel:

| Zeile im Rezept | Auf der Liste |
|---|---|
| `200 g Mehl` und `0,5 kg Mehl` | Mehl, 700 g |
| `1 Zwiebel, gehackt` und `2 Zwiebeln` | Zwiebeln, 3 |
| `2 EL Olivenöl` und `1 dl Olivenöl` | Olivenöl, 2 EL + 1 dl |
| `Salz und Pfeffer nach Geschmack` | Salz, Pfeffer |
| `1-2 x Zwiebeln` | Zwiebeln, 2 (die höhere Zahl) |
| `2 Dosen à 400 g Pelati` | bleibt, wie es dasteht |

- Umgerechnet wird nur Sicheres: g/kg und ml/cl/dl/l. Anderes steht nebeneinander.
- Lieber zwei Zeilen als eine falsche Summe: Was die App nicht sicher erkennt, bleibt unverändert stehen.
- Bei jedem Artikel sieht man, woher die Mengen kommen («Lasagne, Mittwoch»).
- Zwischentitel («Für die Sauce:») und «Für 4 Personen» kommen nicht auf die Liste.

Rezepte haben kein Feld für Portionen, nur manchmal eine solche Zeile. Darum gibt es Faktoren statt
«für 3 Personen».

**Zutaten als Foto** kann die App nicht lesen. Solche Gerichte zeigt sie mit dem Hinweis «Zutaten nur als
Foto», und man tippt ab, was fehlt.

## Abteilungen

Vorgabe: Früchte und Gemüse, Brot, Milch und Käse, Fleisch und Fisch, Vorrat, Tiefkühler, Getränke, Haushalt,
Sonstiges. Eine eingebaute Liste häufiger Artikel ordnet zu. Wer einen Artikel verschiebt, verschiebt ihn für
alle und dauerhaft.

## Technik

**Bereich.** Wie die anderen Apps über `crates/spaces`: Ordner `shopping`, Präfix `einkaufen-app`, Wort
«Liste». Verschlüsselung, Einladungen, Offline-Kopie, Rückgängig und Verlauf sind damit da. Ohne Konto
arbeitet die App lokal mit einer Datei.

**Daten.**

- `items`: Position mit `id`, Artikel, Menge, Einheit, Herkunft, `done`. Eine Position pro Herkunft; erst die
  Anzeige fasst gleiche Artikel zusammen.
- `articles`: bekannte Artikel mit Abteilung, «Immer im Haus» und wie oft gekauft (für die Vorschläge);
  dazu die letzten Kaufdaten, aus denen der Abstand zwischen zwei Käufen kommt.
- `departments`: Abteilungen in ihrer üblichen Reihenfolge.
- `shops`: Läden. Supermärkte haben alles, mit eigener Reihenfolge der Abteilungen; andere (Apotheke, Bäckerei) nur, was
  ihnen bei `articles` zugeteilt ist. Welcher gerade gilt, merkt sich jedes Gerät für sich.
- `taken`: übernommene Plan-Einträge (Datum und Mahlzeit); vergangene fallen weg.

**Gleichzeitig ändern.** Weil jede Position für sich steht, reicht `merge_keyed` mit `pick_fields`: Hakt
eine Person im Laden Milch ab, während die andere zu Hause noch Milch dazuschreibt, bleibt die neue Position
offen, statt mit der alten zu verschwinden.

**Plan und Rezepte lesen.** Einkaufen öffnet den Haushalt aus Kochen und das Rezeptbuch aus Backen nur lesend.
Alle Apps teilen Anmeldung und Konto mit den Schlüsseln, `open_data_store_of` gibt es schon. Die Liste schreibt
nur Einkaufen. Das geht nur online angemeldet; für lokale Dateien bleibt das Einfügen von Text.

**Gemeinsamer Code.** `recipe_text.rs` ist in Kochen und Backen heute identisch. Es zieht in ein neues Crate
`crates/recipes`. Das Zerlegen der Zutatenzeilen steht in Einkaufen, weil es das Verzeichnis der Artikel braucht.

**Abgleich.** Heute speichert ein fertiger Schritt nach 5 Sekunden und die App schaut alle 30 Sekunden nach
Neuem. Im Laden zu zweit ist das träge. Vorschlag: Abfrage in dieser App alle 10 Sekunden, solange sie offen
ist. Sofort sieht man es trotzdem nicht. Jedes Speichern ist ein Commit in `app-data`; ein Einkauf gibt
wohl ein bis zwei Dutzend kleine.

## Etappen

1. **Liste:** eintippen, Vorschläge, Abteilungen, abhaken, teilen, offline. Allein schon brauchbar.
2. **Aus dem Plan und aus Rezepten:** `crates/recipes`, Zusammenzählen, «Immer im Haus», Knöpfe in Kochen und
   Backen.
3. **Feinschliff nach ein paar Einkäufen:** Läden mit eigener Reihenfolge oder eigenen Artikeln, regelmässige Artikel («Kaffee ist wohl
   bald leer»), beim Anlegen der Liste gleich die Leute aus dem Haushalt einladen.

**Bewusst nicht dabei:** Preise, Strichcodes, Vorratshaltung, Benachrichtigungen (dafür fehlt ein Server).

## Risiken

- **Zerlegen der Zutaten.** Der heikelste Teil. Geprüft an den veröffentlichten Rezepten: 59 von 60 Zutatenzeilen richtig
  zerlegt, eine mit zwei Varianten bleibt absichtlich stehen. Die nicht veröffentlichten sind verschlüsselt und ungeprüft.
- **Einladen.** Bereiche gelten pro App: Wer im Haushalt ist, braucht für die Liste nochmals eine Einladung. Die App
  schlägt die Leute aus Kochen vor, annehmen muss jede Person selbst.
- **Regelmässiges.** Die Kaufdaten sammeln sich erst ab dieser Version. Bis zum dritten Kauf schlägt die Liste nur vor,
  was von Hand eingestellt und seither einmal gekauft ist.

## Offen

1. Eine Liste pro Haushalt, oder mehrere nebeneinander (Wocheneinkauf, Baumarkt)? Vorschlag: eine; weitere gehen
   schon heute als eigener Bereich.
2. Sind die Abteilungen für euren Laden richtig gewählt?
