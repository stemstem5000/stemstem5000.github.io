# Finanzen

Die Finanzplan-App in Rust: Vermögensplanung und
Pensionsprojektion für die Schweiz, als WebAssembly direkt im Browser.

Sie ersetzt die frühere TypeScript-Version (in der Git-Historie dieses Repositorys).
Dateien der TypeScript-App (Format 2) lassen sich öffnen und werden dabei auf Format 3
gehoben: Statt eines Prozentsatzes für AHV + PK zusammen stehen zwei Beträge pro Monat
darin (`ahvMonthly`, `pensionFundMonthly`), ihre Summe ist der frühere Betrag.
Ein Test prüft, dass so eine Datei danach unverändert zurückgeschrieben wird.

Zwei Arten, einen Plan zu führen:

- **Online**: verschlüsselt im privaten Repository `stemstem5000/app-data` (Ordner `finance/`),
  für dich allein oder mit anderen geteilt. Die Passphrase verlässt das Gerät nie, GitHub
  sieht nur Geheimtext, auch den Namen nicht. Änderungen werden automatisch gespeichert und
  mit anderen Geräten abgeglichen; ändern zwei gleichzeitig, werden beide Änderungen
  zusammengeführt (`core/src/merge.rs`). Ein neuer Online-Plan startet mit dem Assistenten
  oder mit einer Datei. Auf einem neuen Gerät findet «Wiederfinden» die eigenen Pläne mit
  der Passphrase.
- **Datei auf diesem Gerät**: eine JSON-Datei. Du öffnest sie, bearbeitest sie und
  speicherst sie wieder. Nichts davon wird hochgeladen.

Für «Online» braucht es einen Zugangslink vom Admin (`#admin`); er gilt für alle Apps.
Verschlüsselung, Synchronisation, Zugang und Einladungen kommen aus
[`spaces`](../../crates/spaces).

## Was die App kann

- **Assistent**: Ein Assistent fragt Schritt für Schritt
  Person, Einkommen, Notgroschen, Säule 3a, weitere Anlagen und Annahmen ab und
  zeigt am Schluss, ob die Vorsorgelücke geschlossen ist.
- **Plan**: Anlagen (Säule 3a, frei investiert, Liquidität) mit Stand, Sparrate,
  Rendite und optional einem Kurs. Direkt ändern lässt sich nur der Stand; alles andere und die
  Annahmen stehen als Text da, bis man «Bearbeiten» wählt. AHV- und PK-Rente pro Monat; leer geschätzt aus dem
  Lohn (AHV-Rentenformel mit den Werten des Planjahrs, PK 25 % des Lohns), die 13. AHV-Rente eingerechnet.
  Standardmässig vorsichtig: Beide Schätzungen nehmen Lücken an und sind 15 % tiefer, eine Faustregel;
  das Kästchen dazu lässt sich wegnehmen, dann gilt die volle Rente.
  Die Renten-Felder stehen bei den Annahmen.
  Die PK-Rente gilt wie auf dem PK-Ausweis in Franken des Pensionierungsjahres und wird
  mit der Inflation in heutige Kaufkraft umgerechnet, auch die Schätzung (25 % des heutigen
  Lohns, wie ein PK-Ausweis ohne Lohnerhöhungen); die AHV-Rente gilt in heutiger Kaufkraft.
  Hinweis, wenn die 3a-Sparrate über dem Maximum liegt. Selbständige ohne Pensionskasse kreuzen das an:
  Dann gelten 20 % des Einkommens bis zum hohen Maximum, und es wird keine PK-Rente geschätzt. Die
  AHV-Renten stehen pro Jahr in `core/src/yearly_limits.rs`; neue Beträge kommen dort dazu, bis
  dahin gelten die letzten bekannten.
  Erklärungen öffnen sich über ein Info-Symbol, seltener Gebrauchtes steht hinter «Bearbeiten».
  Einstellbar, ob die Sparraten mit der Inflation steigen und ob der Notgroschen mitwächst (bis zur Pensionierung; was
  sein Zins nicht bringt, zählt als zusätzliches Sparen). Liquidität (Notgroschen) bleibt auch im
  Alter Reserve und zählt nicht zum Vermögen, das die Rente zahlt.
  Annahmen zu Pensionierung, Lohn, Entnahmerate,
  Inflation und Renten. Die Historie vergangener Jahre mit «Jahr abschliessen» steht unter «Rendite»,
  ab dem 31.12. schlägt ein Hinweis in allen Reitern den Abschluss vor;
  jedes Jahr als Text, bis man bei ihm «Bearbeiten» wählt.
  Das Pensionierungsjahr folgt aus dem Geburtsjahr (mit 65), bis jemand bei den Annahmen ein
  anderes einträgt; Pläne von früher behalten ihres.
- **Auswertung**: Zuoberst, ob die Vorsorgelücke geschlossen ist: wie viel Prozent des
  Bedarfs gedeckt sind (AHV + PK und eigenes Vermögen als Balken) und, falls nicht, wie viel
  zusätzliches Sparen pro Monat oder Vermögen sie schliessen würde. Dieselbe Angabe steht als
  Zeile über den Eingaben und ändert sich beim Tippen. Dazu Kennzahlen und die
  Szenarien. Unter «Projektion» der Weg dorthin: Vermögensentwicklung, die Anlagen heute und bei der Pensionierung in jedem Szenario, Zuwachs pro Jahr (Sparen und
  Rendite), Weg zum Ziel als Kurve und, in einem Fenster, alle Zahlen als Tabelle; im Ruhestand, wer den Bedarf deckt.
  Unter «Rendite» die erzielte Rendite aus der Historie (Modified Dietz), dazu das laufende Jahr bis heute: mit
  den heutigen Ständen und den geplanten Sparraten der vergangenen Monate. Mit dem optionalen «Einzahlungstag» pro
  Anlage zählt auch der laufende Monat ab diesem Tag als einbezahlt, und die Einzahlungen werden danach gewichtet. In den Durchschnitt zählen nur
  abgeschlossene Jahre. Der Rahmen ist grün bei Gewinn über alle Jahre, rot bei Verlust.
- **Ruhestand**: Unter «Plan» steht, ob man arbeitet oder pensioniert ist; derselbe Plan
  gilt für beides. Ist das Pensionierungsjahr erreicht, bietet die App das Umstellen an. Im
  Ruhestand trägt man die ausbezahlten Renten ein und wie viel man pro Monat aus dem Vermögen nimmt;
  zusammen ist das der Bedarf (`core/src/drawdown.rs`). Die App zeigt, ob das Vermögen bis zum geplanten
  Alter (vorgegeben 95) in heutiger Kaufkraft wächst, etwa gleich bleibt (±10 %) oder
  schrumpft, und beim Schrumpfen, bis wann es reicht, auch über dieses Alter hinaus (höchstens bis 110).
  Dazu, wie viel man höchstens entnehmen kann, damit es erhalten bleibt oder reicht. Pläne von früher mit
  einem Bedarf statt einer Entnahme gelten weiter: Die Entnahme ist dort, was die Renten nicht decken.
  Bedarf und AHV steigen mit der Inflation, die PK-Rente nicht. Ohne Haken bei «Entnahme steigt mit der
  Inflation» bleibt die Entnahme in Franken gleich, und der Bedarf ist, was Renten und Entnahme ergeben. Vor 65 kann die AHV noch ausstehen (`ahvStartsLater`), bis dahin kommt mehr aus dem Vermögen. Entnommen wird anteilig aus allen Anlagen zu Beginn des Jahres; ein Überschuss
  der Renten wird nicht gespart. Nicht gerechnet: Paare, Einkommens- und Vermögenssteuern, einmalige Ausgaben.
- **Pensionierung vor 65** (`core/src/bridge.rs`, braucht das Geburtsjahr): Die AHV beginnt mit 65, ohne Vorbezug
  und ohne Kürzung. Die geschätzte PK-Rente ist pro Jahr vor 65 um 6 % tiefer und kommt frühestens mit 58, wer
  vorher aufhört, bekommt sie ab 60. Für die fehlenden Renten wird Vermögen reserviert, ohne Rendite; die Entnahmerate gilt für den Rest.
  Reicht es dafür nicht, zählt, was bis 65 pro Monat möglich ist. Nicht gerechnet: AHV-Beiträge ohne Lohn.
- **Steuer beim Bezug der Säule 3a** (`core/src/capital_tax.rs`): Sie wird vom Vermögen abgezogen, aus dem man lebt,
  bei der Pensionierung und im Ruhestand von dem, was noch in der 3a liegt. Die Beträge stammen vom Steuerrechner des
  Bundes (2026, Hauptort des Kantons, alleinstehend, 65, ohne Kirchensteuer), dazwischen wird interpoliert (höchstens
  0,5 % des Bezugs daneben). Ohne `canton` gilt der Durchschnitt der Kantone; `pillar3aPayoutYears` verteilt den Bezug
  auf bis zu 5 Jahre. Nicht gerechnet: Kapital aus der Pensionskasse, Ehepaare, Gemeinden, Kirchensteuer.
- **Notgroschen** (`core/src/emergency_fund.rs`): Fester Teil jedes Plans, ohne Umbenennen oder
  Entfernen. Pläne ohne einen bekommen beim Laden einen mit Stand 0; ein umbenannter heisst wieder so.
- **Szenarien** (`core/src/scenarios.rs`): Die eingegebene Rendite ist der Base Case. Die Übersicht
  stellt ihm «Nur sparen» (nichts angelegt: alles Freie liegt auf einem Konto mit dem Zins des Notgroschens, die Säule 3a bleibt
  und bringt dasselbe, Liquidität bleibt, wie sie ist)
  sowie einen Bear und einen Bull Case gegenüber, im Arbeitsleben mit Balken bis zum Bedarf, mit jedes Jahr tieferen oder höheren
  Renditen, je nach «Einstufung» der Anlage: Konto ±0,5 Prozentpunkte, gemischt ±1,5, Aktien ±2,
  einzelne Aktien und Krypto ±5 (nie unter 0 %). Dazu «Einzelereignisse», wahlweise im
  Bear, Base oder Bull Case: Inflation 1,5 Punkte
  höher und ein Börsencrash im ungünstigsten Moment (im letzten Jahr vor der Pensionierung, im
  Ruhestand im ersten vollen Jahr, danach die normale Rendite ohne Aufholen). Verlust im Crash:
  Konto 0 %, gemischt 20 %, Aktien 40 %, einzelne Aktien und Krypto 70 %. Ist Krypto im Plan, kommt
  dessen Totalverlust im selben Moment als dritte Probe dazu. Im Arbeitsleben wählt
  man über den Verlusten, wann der Verlust kommt (nächstes Jahr, Mitte, fünf Jahre vor dem letzten, letztes Jahr). Nach einem
  Crash sind Aktien und Gemischtes nach 6 Jahren wieder auf dem Stand davor; im letzten Jahr bleibt dafür keine Zeit. Ist Krypto auf null, fliesst dessen Sparrate in einen Welt-ETF mit 7 % (`WORLD_ETF_RETURN`; Bear 5 %, Bull 9 %).
  Renditen und Verluste pro Anlage zeigt «Womit gerechnet wird» in einem Fenster. Ohne Auswahl erkennt die App Krypto am
  Namen (Bitcoin, BTC, ETH …) und schätzt den Rest aus Kategorie und Rendite; einzelne Aktien wählt
  man selbst. Das Diagramm der Vermögensentwicklung zeigt
  zuerst den Base Case; Wischen oder die Knöpfe darüber führen zu «Nur sparen», zum Bear und zum
  Bull Case, jeder Fall mit eigener Skala.
- **Umschichten vor der Pensionierung** (`run_shift` in `core/src/scenarios.rs`, nur im Arbeitsleben):
  Was es kostet und bringt, in den letzten 5 oder 10 Jahren schrittweise einen Viertel, die Hälfte oder drei
  Viertel der schwankenden Anlagen sicher anzulegen: gedeckter Bedarf bei normalem Verlauf und bei einem Crash im
  letzten Jahr. Sichere Anlagen bringen 0,5 % (`SAFE_RETURN`, eine Annahme). Ohne Steuern und Gebühren.
- **Ohne Verbindung**: Ein Service Worker (`assets/sw.js`) hält die App auf dem Gerät, sie
  startet auch offline. Online-Bereiche, die das Gerät schon einmal geöffnet hat, öffnen sich
  aus einer verschlüsselten Kopie; Änderungen werden gesendet, sobald wieder Verbindung
  besteht. Eine neue Version lädt sich beim Öffnen selbst; ist man schon am Arbeiten, bietet ein
  Hinweis das Neuladen an (`shared/update.js`). Zum Ausprobieren im
  Entwicklungs-Build: `localStorage.setItem('finanzapp:dev-offline', '1')` lässt den
  Speicher wie ein unerreichbares GitHub antworten; der Service Worker läuft unter
  `127.0.0.1`, nicht unter `localhost`.
- **Verlässlichkeit**: Eingaben werden sofort geprüft. Jede Speicherung ist eine neue
  Version. Wurde die Datei anderswo geändert, wird sie nicht stillschweigend
  überschrieben (Chrome/Edge). Ein Zwischenstand bleibt im Browser erhalten.

> **Hinweis:** Vereinfachte Modellrechnungen auf Basis deiner eigenen Annahmen, keine
> Finanz-, Steuer- oder Vorsorgeberatung.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Berechnungen, Validierung, Dateiformat mit Versionen und Migrationen, Geometrie des Diagramms. Reines Rust ohne Browser, getestet mit `cargo test`. |
| `core/tests/` | Tests mit fiktiven Daten (aus den Vitest-Tests übernommen) |
| `web/` | Oberfläche mit [Leptos](https://leptos.dev) (CSR), Öffnen/Speichern von Dateien, Zwischenstand im Browser, Online-Pläne über `spaces-web` |
| `assets/` | Stylesheet, Icons, Manifest und `boot.js`, das das WebAssembly startet |
| `index.html`, `Trunk.toml` | Einstieg für [Trunk](https://trunk-rs.github.io/trunk/), das die Website baut |

Was aus der TypeScript-Version wohin kam:

| TypeScript | Rust |
|---|---|
| zod | eigene Prüfung in `core/src/validation.rs`, serde für das JSON |
| React | Leptos (feingranulare Signale statt Re-Render) |
| Recharts | eigenes SVG-Diagramm, Kurven wie `curveMonotoneX` (`core/src/chart.rs`) |
| Vitest | `cargo test` |
| `Intl.NumberFormat` | dasselbe, aus Rust über `js-sys` aufgerufen |
| File System Access API | dieselbe, aus Rust über `js_sys::Reflect` aufgerufen |

## Entwickeln

Voraussetzungen: Rust (stable), das WebAssembly-Target und Trunk.

```bash
rustup target add wasm32-unknown-unknown
brew install trunk          # oder: cargo install --locked trunk
```

```bash
# im Ordner apps/finance
cargo test -p finanzapp-core      # Tests dieser App (cargo test --workspace: alle)
trunk serve                 # http://localhost:8080 (nach Änderungen Seite neu laden)
trunk build --release       # nur diese App nach apps/finance/dist/
```

Trunk lädt beim ersten Build passende Versionen von `wasm-bindgen` und `wasm-opt`
herunter. Die gebaute App ist etwa 750 KB gross (rund 300 KB komprimiert).

## Sicherheit

Die Seite enthält eine Content-Security-Policy. Sie verbietet Inline-Skripte,
fremde Server und Formulare. Gegenüber der TypeScript-Version gibt es zwei
Unterschiede, die WebAssembly braucht:

- `script-src 'wasm-unsafe-eval'`: Damit darf der Browser das eigene WebAssembly
  kompilieren.
- `connect-src 'self' https://api.github.com` statt `'none'`: Damit darf die Seite die
  `.wasm`-Datei von der eigenen Adresse laden und Online-Pläne (verschlüsselt) mit
  GitHub abgleichen. Verbindungen zu anderen Servern bleiben verboten.

Deshalb startet `assets/boot.js` die App, und Trunks Live-Reload ist aus: Beide
würden sonst ein Inline-Skript brauchen.

Der Zwischenstand im Browser ist unverschlüsselt und liegt unter demselben Schlüssel
wie in der TypeScript-Version (`finanzapp:working-copy`), damit er beim Wechsel erhalten bleibt.

## Veröffentlichen (GitHub Pages)

Die App liegt im Monorepo [`stemstem5000.github.io`](../../README.md). Bei jedem Push auf
`main` testet und veröffentlicht [`deploy.yml`](../../.github/workflows/deploy.yml) alle Apps;
diese unter `https://stemstem5000.github.io/finance/`.
