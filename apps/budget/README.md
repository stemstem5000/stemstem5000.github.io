# Budget

Die Budget-App in Rust: Monatsbudget mit Flussdiagramm,
als WebAssembly direkt im Browser.

Sie ersetzt die frühere TypeScript-Version (in der Git-Historie dieses Repositorys).
Funktionen, Texte, Aussehen und Dateiformat sind gleich geblieben: Alte Dateien lassen sich öffnen.
Ein Test prüft, dass eine Datei der TypeScript-App Byte für Byte gleich
zurückgeschrieben wird.

Ein Budget liegt auf zwei Arten:

- **Online**: verschlüsselt im privaten Repository `stemstem5000/app-data` (Ordner `budget/`),
  für dich allein oder mit anderen geteilt (z. B. ein eigenes und ein Haushaltsbudget).
  Die Passphrase verlässt das Gerät nie, GitHub sieht nur Geheimtext, auch den Namen nicht.
  Änderungen werden automatisch gespeichert und mit anderen Geräten abgeglichen; ändern zwei
  gleichzeitig, werden beide Änderungen zusammengeführt. Ein Gerät kann mehrere Budgets kennen
  und oben in der App zwischen ihnen wechseln. Ein Budget lässt sich als Datei herunterladen,
  und eine Datei lässt sich übernehmen.
- **Datei auf diesem Gerät**: eine JSON-Datei. Du öffnest sie, bearbeitest sie und
  speicherst sie wieder. Nichts davon wird hochgeladen.

Für «Online» braucht es einen Zugangslink vom Admin (`#admin`); er gilt für alle Apps. Damit
legt man Budgets selbst an und lädt andere mit ihrem Benutzernamen dazu ein. Ein neues Online-Budget
startet wahlweise mit dem Assistenten oder mit einer Datei. Auf einem neuen Gerät findet
«Wiederfinden» die eigenen Budgets mit der Passphrase.
Verschlüsselung, Synchronisation, Zugang und Einladungen kommen aus
[`spaces`](../../crates/spaces).

## Was die App kann

- **Assistent für neue Budgets**: fragt Einkommen und Fixkosten ab, schlägt eine Aufteilung
  in drei Töpfe vor (50/30/20, 60/20/20 oder 50/20/30) und macht Vorschläge für Sparen, Rückstellungen und Freizeit.
  Am Schluss zeigt er, ob das Budget aufgeht.
- **13. und 14. Monatslohn**: Der Assistent fragt für jeden einzeln, ob er auf 12 Monate verteilt
  oder schon reserviert ist, z. B. für Steuern. Reservierte Löhne zählen nicht zum Monat; sie stehen
  mit Betrag pro Jahr und Zweck unter «Plan» (`reserved` in der Datei, fehlt ohne Einträge).
- **Monat oder Jahr**: Die Übersicht zeigt beides. Das Jahr ist zwölfmal der Monat plus die
  reservierten Löhne, als Einkommen und in der Kategorie «Reserviert» (`core/src/yearly.rs`).
- **Plan**: beliebig viele Einkommen und Kategorien. Eine Kategorie hat entweder einen
  eigenen Betrag oder setzt sich aus Positionen zusammen. Kategorien und Positionen
  sortiert man durch Ziehen an den sechs Punkten oder dort mit den Pfeiltasten (`DragHandle` in `spaces_web`).
- **Auswertung**: Zuoberst, ob das Budget aufgeht: wie viel des Einkommens verteilt ist (als
  Balken mit den Kategorien), was noch frei ist oder fehlt, und bei einem Fehlbetrag die grössten
  Kategorien. Dieselbe Karte steht kompakt neben den Eingaben. Dazu ein Flussdiagramm (Sankey) Einkommen → Kategorien → Positionen
  inkl. «Nicht verteilt» oder «Fehlbetrag», alternativ ein Ringdiagramm. Dazu eine Tabelle
  mit Anteilen am Einkommen und Kontrollen.
- **Ohne Verbindung**: Ein Service Worker (`assets/sw.js`) hält die App auf dem Gerät, sie
  startet auch offline. Online-Bereiche, die das Gerät schon einmal geöffnet hat, öffnen sich
  aus einer verschlüsselten Kopie; Änderungen werden gesendet, sobald wieder Verbindung
  besteht. Eine neue Version lädt sich beim Öffnen selbst; ist man schon am Arbeiten, bietet ein
  Hinweis das Neuladen an (`shared/update.js`). Zum Ausprobieren im
  Entwicklungs-Build: `localStorage.setItem('budget-app:dev-offline', '1')` lässt den
  Speicher wie ein unerreichbares GitHub antworten; der Service Worker läuft unter
  `127.0.0.1`, nicht unter `localhost`.
- **Verlässlichkeit**: Eingaben werden sofort geprüft. Jede Speicherung ist eine neue
  Version. Wurde die Datei anderswo geändert, wird sie nicht stillschweigend
  überschrieben (Chrome/Edge). Ein Zwischenstand bleibt im Browser erhalten.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Datenmodell, Validierung, Auswertung, Flussdiagramm-Daten, Geometrie von Sankey und Ring, Assistent, Dateiformat mit Versionen, Zusammenführen gleichzeitiger Änderungen (`merge.rs`) und das Budget als Inhalt eines gemeinsamen Bereichs (`shared.rs`). Reines Rust ohne Browser, getestet mit `cargo test`. |
| `core/tests/` | Tests mit fiktiven Daten (aus den Vitest-Tests übernommen und ergänzt) |
| `web/` | Oberfläche mit [Leptos](https://leptos.dev) (CSR), Öffnen/Speichern von Dateien, Zwischenstand im Browser, gemeinsame Budgets über `spaces-web` |
| `assets/` | Stylesheet, Icons, Manifest und `boot.js`, das das WebAssembly startet |
| `index.html`, `Trunk.toml` | Einstieg für [Trunk](https://trunk-rs.github.io/trunk/), das die Website baut |

Was aus der TypeScript-Version wohin kam:

| TypeScript | Rust |
|---|---|
| zod | eigene Prüfung in `core/src/validation.rs`, serde für das JSON |
| React | Leptos (feingranulare Signale statt Re-Render) |
| Recharts `Sankey` | eigenes SVG, Layout wie Recharts in `core/src/sankey.rs` |
| Recharts `PieChart` | eigenes SVG-Ringdiagramm (`core/src/donut.rs`) |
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
# im Ordner apps/budget
cargo test -p budget-core      # Tests dieser App (cargo test --workspace: alle)
trunk serve                 # http://localhost:8080 (nach Änderungen Seite neu laden)
trunk build --release       # nur diese App nach apps/budget/dist/
```

Die gebaute App ist etwa 750 KB gross (rund 300 KB komprimiert).

## Sicherheit

Die Seite enthält eine Content-Security-Policy. Sie verbietet Inline-Skripte,
fremde Server (ausser der GitHub-API für gemeinsame Budgets) und Formulare.
Gegenüber der TypeScript-Version gibt es zwei Unterschiede, die WebAssembly braucht:

- `script-src 'wasm-unsafe-eval'`: Damit darf der Browser das eigene WebAssembly
  kompilieren.
- `connect-src 'self'` statt `'none'`: Damit darf die Seite die `.wasm`-Datei von der
  eigenen Adresse laden. Dazu kommt `https://api.github.com` für gemeinsame Budgets;
  andere Server bleiben verboten.

Deshalb startet `assets/boot.js` die App, und Trunks Live-Reload ist aus: Beide
würden sonst ein Inline-Skript brauchen.

Der Zwischenstand im Browser ist unverschlüsselt und liegt unter demselben Schlüssel
wie in der TypeScript-Version (`budget-app:working-copy`), damit er beim Wechsel erhalten bleibt. **Keine Budget-Dateien ins Repository committen.**

## Veröffentlichen (GitHub Pages)

Die App liegt im Monorepo [`stemstem5000.github.io`](../../README.md). Bei jedem Push auf
`main` testet und veröffentlicht [`deploy.yml`](../../.github/workflows/deploy.yml) alle Apps;
diese unter `https://stemstem5000.github.io/budget/`.
