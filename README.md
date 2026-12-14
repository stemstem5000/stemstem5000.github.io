# Home

Startbildschirm für alle meine Web-Apps.

**Website:** https://stemstem5000.github.io/

In Rust geschrieben: eine kleine [Leptos](https://leptos.dev)-Seite, die als WebAssembly
im Browser läuft und mit [Trunk](https://trunkrs.dev) gebaut wird.

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | Liste der Apps und Fusszeile (reines Rust), dazu Tests in `core/tests/` |
| `web/` | Oberfläche mit Leptos (CSR) |
| `assets/` | Stylesheet, Icons (`icons/src/` mit den SVG-Quellen), Manifest und `boot.js`, das das WebAssembly startet |
| `index.html`, `Trunk.toml` | Einstieg für Trunk |

## Entwickeln

```bash
cargo test --workspace
trunk serve          # http://localhost:8080
trunk build --release  # fertige Seite in dist/
```

## Apps

| App        | Link                                       |
| ---------- | ------------------------------------------ |
| Budget     | https://stemstem5000.github.io/budget/     |
| Finanzplan | https://stemstem5000.github.io/finanzapp/  |
| Mahlzeitenplan | https://stemstem5000.github.io/meals/ |

## Neue App hinzufügen

1. Icon (quadratisches PNG, z. B. `icon-192.png` der App) nach `assets/icons/` kopieren.
2. In `core/src/lib.rs` einen Eintrag in `APPS` ergänzen. Die Tests prüfen, dass das Icon existiert.

## Veröffentlichen

`.github/workflows/deploy.yml` testet die Seite bei jedem Push auf `main`, baut sie und
veröffentlicht sie auf GitHub Pages. Einmalig unter *Settings → Pages* als Quelle
„GitHub Actions“ wählen (statt „Deploy from a branch“).
