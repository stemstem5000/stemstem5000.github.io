# Home

Startbildschirm für alle meine Web-Apps.

**Website:** https://stemstem5000.github.io/

Reines HTML/CSS ohne Build-Schritt – GitHub Pages liefert die Dateien direkt aus.

## Apps

| App        | Link                                       |
| ---------- | ------------------------------------------ |
| Budget     | https://stemstem5000.github.io/budget/     |
| Finanzplan | https://stemstem5000.github.io/finanzapp/  |
| Mahlzeitenplan | https://stemstem5000.github.io/meals/ |

## Neue App hinzufügen

1. Icon (quadratisches PNG, z. B. `icon-192.png` der App) nach `icons/` kopieren.
2. In `index.html` innerhalb von `<nav class="apps">` einen weiteren `<a class="app">`-Block einfügen.

## Veröffentlichen

1. Auf GitHub ein Repository mit dem Namen **`stemstem5000.github.io`** anlegen (genau dieser Name,
   dann ist die Seite unter `https://stemstem5000.github.io/` erreichbar).
2. Pushen:
   ```bash
   git remote add origin https://github.com/stemstem5000/stemstem5000.github.io.git
   git push -u origin main
   ```
3. Unter *Settings → Pages* als Quelle „Deploy from a branch“, Branch `main`, Ordner `/ (root)` wählen.
