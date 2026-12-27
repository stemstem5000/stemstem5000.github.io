# Spaces

Gemeinsame, verschlüsselte Bereiche für alle Apps: Konten, Verschlüsselung, Teilen, Speichern, Zusammenführen und die Oberfläche
dazu. Einen Überblick mit Diagrammen gibt [ARCHITEKTUR.md](../../ARCHITEKTUR.md); hier stehen die Einzelheiten.

| Ordner | Inhalt |
|---|---|
| `core/` | `spaces-core`: alles ohne Browser, getestet mit `cargo test`. Das Feature `test-support` liefert reine Rust-Implementierungen für die Tests der Apps. |
| `web/` | `spaces-web`: WebCrypto, GitHub-API, IndexedDB, local storage, Leptos-Ansichten |

**Begriffe**

- **Bereich** (`space`): eine verschlüsselte Datei mit eigenem Schlüssel im Daten-Repository, für eine Person oder mehrere,
  z. B. ein Budget oder ein Rezeptbuch. Jede App hat dort ihren Ordner (`data_dir`). Die Dateien liegen unter `households/`, weil
  Kochen die erste App war; der Name gehört zum Format und bleibt.
- **Token**: der Zugang zum Daten-Repository, einer pro Person. Damit lädt und speichert man Dateien, lesen kann man sie damit nicht.
- **Konto**: `users/<benutzername>.json`, mit dem Schlüsselbund einer Person über alle Apps.
- **Admin**: wer Zugänge vergibt. Der Admin kann keine Inhalte lesen.

## In einer App verwenden

1. Das Dokument der App beschreibt, wie es heisst, gelesen und zusammengeführt wird:

   ```rust
   impl spaces_core::SpaceDocument for Budget {
       const FILE_FORMAT: &'static str = "budget-space";
       const CONTENT_KEY: &'static str = "budget";
       fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> { … }
       fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self { … }
   }
   ```

2. Im `core` der App ein `pub const SPACE_APP: SpaceApp` (aus `spaces-core`), beim Start
   einmal `spaces_web::configure(&SPACE_APP)`. Es enthält Namen, Speicherpräfix,
   Daten-Repository und Ordner darin.
3. `space_gate` öffnet den aktiven Bereich, `SpaceEditor` speichert, `SpaceSwitcher` wechselt.

## Zugang

Der Admin erstellt pro Person einen Token und schickt ihn als persönlichen Zugangslink (`#admin` im Hub). Alle Apps laufen unter
derselben Adresse und teilen ihn, ein Link reicht für alle. Beim ersten Öffnen legt die Person ihr Konto an. Links tragen
ihre Daten im Fragment, das nie an einen Server geht.

- Wer keinen Zugang hat, erzeugt unter `#zugang` einen Link mit Name und Nachricht und schickt ihn dem Admin.
- Neue Tokens laufen nicht ab. Ältere Links nennen ein Datum: Ab 30 Tagen vorher, danach, und wenn GitHub den Token ablehnt, zeigt
  die App ein Feld für einen neuen Link (`components/access.rs`). Der neue Token kommt ins Konto; andere Geräte holen ihn von dort.
- Ein Token gehört zu höchstens einem Konto.
- Alle Tokens laufen über das GitHub-Konto des Admins, git allein zeigt also nicht, wer gespeichert hat. Jedes Gerät hängt deshalb den
  Benutzernamen an die Commit-Nachricht (`Von: anna`). Das ist eine Angabe des Geräts, kein Beweis.

## Konto

Das Konto hat einen eigenen zufälligen Schlüssel, mit dem der **Schlüsselbund** verschlüsselt ist: die Schlüssel aller Bereiche der
Person in allen Apps. Dieser Kontoschlüssel liegt mehrfach verschlüsselt in der Datei, einmal pro Passkey und einmal mit dem
**Wiederherstellungsschlüssel** (32 Zeichen, Crockford-Base32, in Achtergruppen). Lesbar stehen in der Datei nur der Benutzername und
Fingerabdrücke (SHA-256) der Tokens, nicht die Tokens selbst.

Ändern zwei Geräte das Konto gleichzeitig, wird der Schlüsselbund zusammengeführt: Pro Bereich gewinnt die neuere Änderung,
Entferntes bleibt entfernt.

### Passkeys

`spaces_core::passkey`, im Browser `spaces_web::passkey`. Ohne Server prüft niemand die Signatur; es zählt das Geheimnis, das der
Passkey mit der WebAuthn-Erweiterung PRF herausgibt (32 Bytes, immer dieselben für `PRF_INPUT`, nur auf dieser Adresse). Daraus
entstehen per SHA-256 ein Dateiname und ein Schlüssel. Unter `passkeys` hat die Kontodatei je Passkey den Namen, den Kontoschlüssel und
das Login (Benutzername und Token), beides mit dem Schlüssel des Passkeys verschlüsselt.

- **Neues Gerät:** Ein Workflow im Daten-Repository ([`login.yml`](../../docs/app-data/login.yml)) veröffentlicht nur Name und Login auf
  GitHub Pages, unter `/app-data/login/<name>.json`. Der Browser findet die Datei mit dem Passkey, entschlüsselt den Token und ist
  angemeldet. Pages listet keine Dateien: Ohne Passkey findet sie niemand.
- **Neuer Token oder Benutzername:** Bezeichnung, Datum und Schlüssel der Passkeys stehen im Schlüsselbund. So kommt beides in alle
  Logins, ohne jeden Passkey zu fragen.
- **Entfernen** löscht die Datei auf der Website. Ältere Versionen der Kontodatei im Verlauf öffnet der Passkey weiterhin.
- **Alle Passkeys verloren:** Mit Zugangslink und Wiederherstellungsschlüssel legt man einen neuen an (`recover_with_passkey`). Fehlt
  auch dieser, sind Bereiche verloren, die man mit niemandem teilt.
- **Neue Adresse:** Ein Passkey hängt an der Adresse der Website. Unter einer anderen müssen alle neu angelegt werden.

### Konten mit Passwort

Neue Konten entstehen nur mit Passkey. Ältere können noch ein Passwort haben; `components/passkey_prompt.rs` fordert dann auf, einen
Passkey anzulegen.

- Der Kontoschlüssel ist zusätzlich mit dem Passwort verschlüsselt, das Login steht im Feld `login`. Dessen Dateiname ist PBKDF2
  (600 000 Runden) aus dem Passwort, das Salz kommt aus dem Benutzernamen (`login_name`).
- Wer einen Token hat, kann die Kontodateien lesen und Passwörter offline durchprobieren. Darum muss ein neues Passwort schwer zu erraten
  sein (`new_password_problem`: 16 Zeichen, oder 12 mit drei Zeichenarten, gezählt ohne bekannte Wörter, Benutzername, Jahreszahlen,
  Wiederholungen und Folgen). Mit einem schwächeren gibt es kein `login`; `components/login_gate.rs` verlangt dann ein neues.
- Bei der dritten Anmeldung mit einem Passkey entfernt die App das Passwort (`remove_password`), in den Einstellungen geht es sofort. Danach
  zeigt das Gerät den Wiederherstellungsschlüssel, bis die Person bestätigt, dass sie ihn gespeichert hat (`key_to_save`). Ein Konto ohne
  Passwort bekommt nie wieder eines, und sein letzter Passkey lässt sich nicht entfernen.

### Konto verwalten

- Unter `#einstellungen` (`components/account_pages.rs`), im Hub und in jeder App: Wiederherstellungsschlüssel zeigen oder erneuern,
  Passkeys, Benutzername, Abmelden. Bestätigt wird mit Passkey oder Passwort (`Proof`).
- Ein neuer Benutzername verschiebt die Datei samt Schlüsselpaar und Einladungen; andere Geräte finden sie über ihren Token
  wieder. Admin-Konten (`ADMINS`) behalten ihren Namen.
- **Formatversion:** Wer ein Feld ergänzt (auch im Schlüsselbund), erhöht `ACCOUNT_FORMAT_VERSION`. Ältere Apps speichern dann nichts,
  bis sie neu geladen sind, statt das Feld zu verlieren. Geschrieben wird Version 2 (nur Passwort), 3 (mit Passkeys) oder 4 (mit
  Profilbild); Version 1 wird beim nächsten Anmelden umgestellt.

### Profilbilder

`spaces_core::pictures`. Ein Bild ist eine kleine verschlüsselte Datei `pictures/<id>.json` (128 × 128 Pixel, JPEG, höchstens 30 kB) mit
eigenem Schlüssel. Id und Schlüssel stehen im Schlüsselbund der Person und bei ihrem Namen in `members`: So sehen es nur Leute, die einen
Bereich mit ihr teilen. Ein neues Bild ersetzt den Inhalt derselben Datei. In die anderen Bereiche kommt ein erstes Bild, wenn die Person
sie das nächste Mal öffnet. Wer entfernt wurde, behält den Schlüssel des Bildes; frühere Bilder bleiben im Verlauf. Löscht ein Admin das
Konto, bleibt die Datei liegen (die Id steht nur verschlüsselt im Konto).

## Bereiche

- **Schlüssel**: zufällig, einer pro Bereich, im Konto jeder Person, die dabei ist (`kdf.random: true`; das Salz benennt dann nur den
  Schlüssel). Verschlüsselt wird mit AES-GCM; das Format der App und die ID des Bereichs sind an den Geheimtext gebunden. Ältere Bereiche
  haben stattdessen eine Passphrase (PBKDF2-SHA-256, 600 000 Runden): Wer ihren Schlüssel noch nicht im Konto hat, gibt sie einmal ein.
- **Leute**: Im verschlüsselten Inhalt steht, wer dabei ist (`members`: Konto-Id, Benutzername, öffentlicher Schlüssel), eingetragen beim
  Öffnen, und wer eingeladen ist (`invited`).
- **Name**: steht nur verschlüsselt im Inhalt, auch der Admin kann ihn nicht lesen. Ältere Dateien haben ihn zusätzlich lesbar (`name`);
  das nächste Speichern oder der Adminbereich entfernt ihn (`spaces_core::plain_name`), im Git-Verlauf bleibt er.
- **Entfernen** (alle dürfen es) verschlüsselt den Bereich mit einem neuen Schlüssel und schickt ihn allen, die bleiben. Ältere Versionen
  im Verlauf bleiben mit dem alten Schlüssel lesbar.
- **Verlassen**: Wer geht, trägt sich aus der Liste aus, und der Bereich verschwindet aus dem eigenen Konto. Ist sonst niemand eingetragen,
  lässt er sich nur löschen, damit keiner zurückbleibt, den niemand mehr öffnen kann.
- **Löschen** gilt für alle (Name zur Bestätigung eintippen). Vorher wird eine letzte Version verschlüsselt als gelöscht markiert: Daran
  erkennen die Geräte der anderen ein absichtliches Löschen und können die letzte Version noch zurückholen.
- **Kopieren** (`Starter.copy`, in Budget und Finanzen) legt einen neuen Bereich mit demselben Inhalt und eigenem Schlüssel an, nur für die
  Person, die kopiert. Mitglieder, Einladungen und Verlauf kommen nicht mit.

### Einladungen

`spaces_core::invites`. Eingeladen wird mit dem Benutzernamen; die Person braucht ein Konto.

- **Schlüsselpaar pro Konto** (ECDH P-256) in `keys/<benutzername>.json`: der öffentliche Teil lesbar, der private mit dem Kontoschlüssel
  verschlüsselt. Es entsteht, wenn jemand Hub oder App angemeldet öffnet; vorher lässt sich die Person nicht einladen. Ersetzt jemand die
  Datei, holt das Gerät der Person die echte aus dem Verlauf zurück (`keypair.rs`, auch für die Ticket-Schlüssel).
- **Einladung** in `invites/<benutzername>/<id>.json`: App, Bereich, Schlüssel, Name und Absender. Die äussere Schicht
  (Wegwerf-Schlüsselpaar mit dem Schlüssel der eingeladenen Person) verbirgt, von wem sie ist; die innere entsteht aus den Schlüsseln
  beider Personen und beweist den Absender. Sichtbar bleibt, für wen eine Einladung bereitliegt und seit wann. Annehmen legt den Schlüssel
  ins Konto; Annehmen und Ablehnen entfernen die Datei.
- **Bekannte Schlüssel**: Der Schlüsselbund merkt sich die öffentlichen Schlüssel der Leute (`people`) und warnt, wenn sich einer ändert. Der
  **Prüfcode** (zwölf Emojis aus 256, mit PBKDF2 aus beiden öffentlichen Schlüsseln) ist bei beiden gleich, wenn niemand einen Schlüssel
  ausgetauscht hat.
- **Neuer Schlüssel** (`renewal`): Wer bleibt, bekommt ihn auf demselben Weg. Die Geräte übernehmen ihn ohne Rückfrage, aber nur von
  jemandem, der nach ihrem letzten Stand dabei war. Wer noch keinen öffentlichen Schlüssel hat oder dessen Schlüssel nicht passt, wird
  vorher genannt und braucht eine neue Einladung.
- **Zurückziehen** hilft nur, solange die Person die Einladung nicht geöffnet hat; danach hilft Entfernen oder ein neuer Schlüssel.
- Einladungslinks mit Schlüssel (`#join=…`) aus früheren Versionen nimmt die App nicht mehr an.

## Speichern

- **Ohne Überschreiben**: Jede Speicherung ist ein Commit. Hat inzwischen jemand anderes gespeichert, werden beide Änderungen zusammengeführt
  (Dreiweg-Merge der App). Haben beide dasselbe geändert, zählt die neuere Änderung, nicht das Gerät, das zuletzt speichert. Jede
  Speicherung nennt im Geheimtext den Editor, der sie gemacht hat (`savedBy`): So erkennt ein Gerät Änderungen, die schon angekommen sind,
  obwohl die Antwort fehlte, und spielt sie nicht nochmals ein (`rebase_edits`). Aus demselben Grund merkt sich das Gerät seine letzten
  Editoren (`note_editor`): Der Hinweis «Auf einem anderen Gerät wurde etwas geändert» kommt nur, wenn Inhalt oder Name anders sind und
  die Speicherung nicht von hier stammt (`changed_elsewhere`).
- **Wann** (`editor.rs`, `typing.rs`), in allen Apps gleich: 5 Sekunden nach der letzten Änderung. Wer gerade tippt, wird nicht unterbrochen:
  dann 30 Sekunden nach dem letzten Zeichen, oder 5 Sekunden nachdem die Textfelder verlassen sind. Beim Wechsel des Reiters und beim
  Verlassen der App sofort. Die Apps melden dafür nichts selbst.
- **Schutz vor Manipulation**: Ein Zähler im Geheimtext erkennt alte, zurückgeschriebene Dateien. Die neuste echte Version lässt sich aus dem
  Verlauf wiederherstellen.
- **Ohne Verbindung**: Jedes Gerät hält pro Bereich eine verschlüsselte Kopie (IndexedDB `spaces-offline`): den letzten Stand und noch nicht
  gesendete Änderungen. Ist GitHub nicht erreichbar, öffnet sich der Bereich daraus; gesendet und zusammengeführt wird, sobald die Verbindung
  wieder da ist.

## Oberfläche

- **Menü** (`components/app_menu.rs`): Das App-Symbol oben links wechselt zwischen den Bereichen und führt zu den anderen Apps. Das Zahnrad
  daneben öffnet die Einstellungen des offenen Bereichs (`#bereich`), das Bild oben rechts das Konto. Einzeln installierte Apps führen nicht
  zu den anderen (`launch.rs`). «Home» und andere Apps ersetzen die offene im Verlauf, «Zurück» führt nicht wieder hinein.
- **Adminbereich** (`components/admin.rs`, `#admin` im Hub): Speicher des Daten-Repositorys (`usage.rs`), Konten, Bereiche aller Apps mit letzter Änderung (Namen nur bei
  denen im eigenen Konto), Zugangslinks. Vergessenes
  lässt sich löschen; «Gelöschte anzeigen» sucht im Verlauf danach und stellt es wieder her, so verschlüsselt, wie es war. Die Suche
  prüft die neusten 500 Commits des Ordners und davon höchstens 40 im Detail; Älteres steht im Git-Verlauf.

## Grenzen

Bewusst so:

- Ein Token gilt für das ganze Daten-Repository, nicht für eine Datei. Wer einen hat, kann Dateien überschreiben oder löschen; den
  Verlauf schützt eine Regel gegen Force-Push.
- Es ist immer nur ein Bereich offen. Andere werden beim Öffnen geladen, nicht im Hintergrund.
- «Persönlich» und «Haushalt» sind kein eigenes Konzept: Es hängt nur davon ab, wer eingeladen ist.
- Der lokale Modus (Datei auf dem Gerät) gilt ohne Konto in allen Apps, mit Konto nur in Budget und Finanzen (`web/src/mode.rs`).
- Im Debug-Build speichern die Tokens `dev` und `dev-…` im local storage statt auf GitHub.
