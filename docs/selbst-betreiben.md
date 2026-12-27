# Die Apps selbst betreiben

So bekommst du deine eigene Kopie der Apps mit eigenen, von allen anderen getrennten Daten. Einen Server braucht es nicht, nur
GitHub. Das Ergebnis:

| Repository | Sichtbar | Inhalt |
|---|---|---|
| `<name>.github.io` | öffentlich oder privat | die Website, eine Kopie dieses Repositorys |
| `app-data` | **immer privat** | die verschlüsselten Daten aller, die deine Kopie nutzen |

`<name>` ist überall dein GitHub-Benutzername, in Kleinbuchstaben.

## 1. Die Website

1. Dieses Repository forken und den Fork `<name>.github.io` nennen. Der Name ist wichtig: Die Apps erwarten, dass sie im
   Hauptordner der Adresse liegen.
2. In [`crates/spaces/core/src/app.rs`](../crates/spaces/core/src/app.rs) `OWNER` auf `<name>` setzen. Das bestimmt, wessen `app-data` die
   Apps benutzen und welches Konto der Admin ist. Mehr ist im Code nicht zu ändern.
3. Unter Settings → Pages als Source «GitHub Actions» wählen.
4. Im Reiter «Actions» die Workflows einschalten (in einem Fork sind sie zuerst aus) und die Änderung auf `main` pushen, oder
   «Deploy to GitHub Pages» von Hand starten.

Danach laufen die Apps unter `https://<name>.github.io/`, vorerst nur mit Dateien auf dem Gerät.

## 2. Das Daten-Repository

1. Ein neues, **privates** Repository mit dem Namen `app-data` anlegen, mit einem README, damit es den Branch `main` gibt. Ordner und
   Dateien legen die Apps selbst an.
2. Unter Settings → Rules eine Regel für `main` anlegen, die Löschen und Force-Push sperrt. Der Verlauf ist die Sicherung aller Daten.
3. **Anmelden auf neuen Geräten:** [`app-data/login.yml`](app-data/login.yml) im neuen Repository als `.github/workflows/login.yml` ablegen
   und dort unter Settings → Pages ebenfalls «GitHub Actions» wählen. Veröffentlicht wird nur, was ein Passkey öffnet, sonst nichts aus dem
   Repository. Pages für ein privates Repository braucht einen bezahlten GitHub-Plan. Ohne diesen Schritt geht alles andere auch, nur
   braucht jedes neue Gerät noch einmal den Zugangslink.

## 3. Der erste Zugang

1. Auf GitHub unter Settings → Developer settings einen **Fine-grained Token** erstellen: «Only select repositories» und nur `app-data`,
   Berechtigung «Contents: Read and write».
2. Daraus einen Zugangslink machen. Er besteht aus `https://<name>.github.io/#access=` und der Ausgabe dieses Befehls, mit dem Token
   anstelle von `TOKEN`:

   ```bash
   printf '{"t":"TOKEN"}' | base64 | tr '+/' '-_' | tr -d '=\n'
   ```

3. Den Link öffnen und ein Konto mit dem Benutzernamen `<name>` anlegen. Weil er gleich lautet wie `OWNER`, sieht dieses Konto den
   Adminbereich (`#admin`).

Ab jetzt erstellst du Zugangslinks für andere im Adminbereich unter «Zugang geben», für jede Person mit einem eigenen Token.

## Worauf man achten muss

- **Tokens nie weitergeben oder committen**, ausser als persönlichen Link an die Person, für die er ist. Wer einen hat, kann Dateien in
  `app-data` überschreiben oder löschen, aber nicht lesen, was darin steht.
- **Wer den Code auf `main` ändern kann, könnte die Verschlüsselung umgehen.** Gib nur Leuten Schreibrechte, denen du alle Daten anvertraust.
- **Die Adresse bleibt.** Passkeys gelten nur für die Adresse, auf der sie angelegt wurden.
- **Neue Versionen:** «Sync fork» auf GitHub holt Änderungen aus diesem Repository. `OWNER` bleibt dabei deiner; ändert sich dieselbe Zeile
  auf beiden Seiten, meldet GitHub einen Konflikt.
