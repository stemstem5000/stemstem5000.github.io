# Einkaufen

Die gemeinsame Einkaufsliste, in Rust als WebAssembly im Browser.

**Website:** https://stemstem5000.github.io/shopping/

## Was die App kann

- **Zwei Arten, eine Liste zu führen**: *online*, verschlüsselt im privaten Repository
  `stemstem5000/app-data` (Ordner `shopping/`), allein oder geteilt; oder als *Datei auf diesem
  Gerät*, ohne Konto. Zugang, Konto und Einladungen sind dieselben wie in den anderen Apps
  ([`crates/spaces`](../../crates/spaces)).
- **Eintippen**: «2 l Milch», «Milch 2 l», «500g Mehl, Brot, 6 Eier» (mehrere mit Komma). Beim
  Tippen kommen Vorschläge: zuerst, was oft gekauft wird, dann aus dem eingebauten Verzeichnis.
- **Zusammenzählen**: Der gleiche Artikel ist eine Zeile («Zwiebel» und «Zwiebeln» auch). Umgerechnet
  werden nur g/kg und ml/cl/dl/l, anderes steht nebeneinander («2 EL + 1 dl»).
- **Zutaten aus Kochen und Backen**: «Aus Kochen und Backen übernehmen» zeigt, was geplant ist, und die Namen
  aller Gerichte und Rezepte; ein Knopf nimmt alles Geplante. In Kochen (beim Plan und beim Gericht) und in
  Backen (beim Rezept), auch bei veröffentlichten Rezepten, trägt «Auf die Einkaufsliste» direkt in die
  Online-Liste ein, ohne die App zu wechseln (`crates/take-over`). Vorher kommt die Übersicht aller Zutaten:
  Menge pro Gericht ½× bis 2×, abwählen, was da ist. Was «Immer im Haus» ist (Salz, Öl, Pfeffer, Wasser;
  änderbar unter «Läden»), ist schon abgewählt. Übernommene Gerichte sind markiert. Braucht ein Konto
  und Verbindung; Einkaufen liest nur und speichert in Kochen und Backen nichts.
- **Kommentar** zu jedem Artikel («die grosse Packung»), unter «⋯».
- **Abteilungen** in der Reihenfolge des Ladens, umbenennbar und durch Ziehen an den sechs Punkten verschiebbar. Wer einen Artikel in
  eine andere Abteilung nimmt, tut es für alle und dauerhaft.
- **Läden** (Migros, Apotheke, Bäckerei, Baumarkt …), angelegt im Tab «Läden». Ein *Supermarkt* hat alles, mit eigener
  Reihenfolge der Abteilungen; jeder andere Laden nur die Artikel, die ihm unter «⋯» zugeteilt sind. Sie stehen auf der
  Liste in einem eigenen Abschnitt. Wählt man auf der Liste einen Laden, sieht man nur, was es dort zu holen gibt; was man
  dabei in einem Spezialgeschäft eintippt, gehört diesem. Die Wahl gilt nur für dieses Gerät.
- **Regelmässig**: Aus den letzten acht Kaufdaten erkennt die Liste ab dem dritten Kauf, wie oft ein Artikel gekauft wird,
  und schlägt ihn unter «Wohl bald leer» vor. ✕ heisst «hat noch» und verschiebt den Vorschlag um etwa einen
  Drittel des Abstands. Der Abstand lässt sich beim Artikel auch selbst einstellen oder ausschalten.
- **Haushalt einladen**: Wer in einer Online-Liste noch allein ist, bekommt die Leute aus seinen Haushalten in Kochen
  vorgeschlagen. Eingeladen wird erst auf Knopfdruck.
- **Abhaken**: Was im Wagen ist, rutscht nach unten; «Einkauf fertig» räumt es weg und merkt sich,
  was gekauft wurde.
- **Zu zweit und ohne Empfang**: Die offene App schaut alle 10 Sekunden nach Neuem (die anderen Apps alle
  30). Änderungen werden zusammengeführt. Schreibt jemand Milch dazu, während sie im Laden abgehakt
  wird, bleibt die neue offen: Auf der Liste steht jede Eingabe für sich, erst die Anzeige fasst
  gleiche Artikel zusammen.

## Bewusst so

- **Zutaten**: Lieber zwei Zeilen als eine falsche Summe. Was die App nicht sicher erkennt, bleibt stehen, wie es
  geschrieben ist. Rezepte haben kein Feld für Portionen, darum gibt es Faktoren statt «für 3 Personen».
- **Zutaten als Foto** kann die App nicht lesen; solche Gerichte sind mit einem Hinweis markiert.
- **Einladen**: Bereiche gelten pro App. Wer im Haushalt ist, braucht für die Liste eine eigene Einladung.
- **Mehrere Listen** nebeneinander sind mehrere Bereiche.
- **Nicht dabei**: Preise, Strichcodes, Vorratshaltung und Benachrichtigungen (dafür fehlt ein Server).

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Datenmodell, Mengen (`quantity.rs`), Verzeichnis der Artikel (`catalog.rs`), Zutatenzeilen (`ingredients.rs`), Gerichte und Übernehmen (`dishes.rs`, `take.rs`), Anzeige und Vorschläge (`view.rs`), Regelmässiges (`regular.rs`), Zusammenführen, Dateiformat. Reines Rust, Tests in `core/tests/`. |
| `web/` | Oberfläche mit [Leptos](https://leptos.dev) (CSR). Entsperren, Speichern, Einladen, Umschalter und Admin kommen aus `spaces-web`. |
| `assets/` | Stylesheet, Icons, Manifest und `boot.js`. Die SVG-Quelle des Icons liegt in `apps/hub/assets/icons/src/einkaufen.svg`. |

Formate: Online-Datei `shopping-space` (Inhalt unter `list`), Datei auf dem Gerät `einkaufen-app`,
heruntergeladene Kopie `einkaufen-export`. Daten im Browser liegen unter `einkaufen-app:…`.

## Entwickeln

```bash
# im Ordner apps/shopping
cargo test -p einkaufen-core   # Tests dieser App
trunk serve                    # http://localhost:8080
```

Im Entwicklungs-Build gibt es einen Speicher im Browser statt GitHub: unter `#admin` mit dem Token
`dev` einen Zugangslink erstellen und öffnen.

Wie Zutatenzeilen gelesen werden, zeigt `cargo run -p einkaufen-core --example zutaten < zutaten.txt`.

## Veröffentlichen

Mit allen Apps zusammen, siehe [README im Hauptordner](../../README.md).
