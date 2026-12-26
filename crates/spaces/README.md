# Spaces

Gemeinsame, verschlüsselte Bereiche für die Web-Apps (Backen, Budget, Einkaufen, Finanzen, Kochen),
in Rust, als WebAssembly im Browser.

Ein **Bereich** ist eine verschlüsselte Datei mit eigenem Schlüssel in einem privaten
Daten-Repository auf GitHub, für eine Person oder mehrere. Ein Gerät kann mehrere Bereiche
kennen und oben in der App zwischen ihnen wechseln.

**Schlüssel der Bereiche** (seit 2026-12-19): Ein neuer Bereich bekommt einen zufälligen
Schlüssel, keine Passphrase. Er liegt im Konto der Person, also geschützt durch ihr Passwort.
Geteilt wird mit einer **Einladung an den Benutzernamen** (siehe unten). Die Datei sagt mit `kdf.random: true`, dass
keine Passphrase sie öffnet; der Salt benennt dann nur den Schlüssel. Im verschlüsselten Inhalt
steht, **wer dabei ist** (`members`: Konto-Id, Benutzername und öffentlicher Schlüssel),
eingetragen beim Öffnen, und wer eingeladen ist (`invited`).
**Entfernen** (in den Einstellungen, alle dürfen es) verschlüsselt den Bereich mit einem neuen Schlüssel
und schickt ihn allen, die bleiben. Ältere
Versionen im Verlauf bleiben mit dem alten Schlüssel lesbar. Bereiche von früher behalten ihre
Passphrase: Wer sie noch nicht im Konto hat, gibt sie beim Öffnen einmal ein (oder lässt sich
einladen). Einladen und Entfernen geht dort genauso.

### Profilbilder

Seit 2026-12-25, `spaces_core::pictures`. Ein Bild ist eine kleine verschlüsselte Datei `pictures/<id>.json`
(128 × 128 Pixel, JPEG, höchstens 30 kB) mit eigenem Schlüssel. Id und Schlüssel stehen im Schlüsselbund der Person und
bei ihrem Namen in `members`: So sehen es nur Leute, die einen Bereich mit ihr teilen, und beim Speichern eines Bereichs
wird das Bild nicht mitgeschrieben. Ein neues Bild ersetzt den Inhalt derselben Datei. In die Listen der anderen Bereiche
kommt ein erstes Bild, wenn die Person sie das nächste Mal öffnet. Wer entfernt wurde, behält den Schlüssel des Bildes;
frühere Bilder bleiben im Verlauf des Repositorys. Löscht ein Admin das Konto, bleibt die Datei liegen (die Id steht nur verschlüsselt im Konto).

### Einladungen

Seit 2026-12-23, `spaces_core::invites`. Einladungslinks mit Schlüssel (`#join=…`) nimmt die App
nicht mehr an; sie verweist auf die Einladung mit Benutzernamen. Der Schlüssel in einem alten Link
bleibt gültig, bis der Bereich einen neuen hat («Schlüssel erneuern» oder jemanden entfernen).

- **Schlüsselpaar pro Konto** (ECDH P-256) in `keys/<benutzername>.json`: der öffentliche Teil
  lesbar, der private mit dem Kontoschlüssel verschlüsselt. Es entsteht, wenn jemand Hub oder App
  angemeldet öffnet; vorher lässt sich die Person nicht einladen. Ersetzt jemand die Datei, holt
  das Gerät der Person die echte aus dem Verlauf zurück (`keypair.rs`, auch für die Ticket-Schlüssel).
- **Einladung** in `invites/<benutzername>/<id>.json`: App, Bereich, Schlüssel, Name und Absender.
  Die äussere Schicht (Wegwerf-Schlüsselpaar mit dem Schlüssel der eingeladenen Person) verbirgt,
  von wem sie ist; die innere entsteht aus den Schlüsseln beider Personen und beweist den Absender.
  Sichtbar bleibt, für wen eine Einladung bereitliegt und seit wann. Annehmen legt den Schlüssel ins
  Konto; Annehmen und Ablehnen entfernen die Datei.
- **Bekannte Schlüssel**: Der Schlüsselbund merkt sich die öffentlichen Schlüssel der Leute
  (`people`) und warnt, wenn sich einer ändert. Der **Prüfcode** (zwölf Emojis aus 256, mit PBKDF2 aus beiden
  öffentlichen Schlüsseln) ist bei beiden gleich, wenn niemand einen Schlüssel ausgetauscht hat.
- **Neuer Schlüssel** (`renewal`): Wer bleibt, bekommt ihn auf demselben Weg. Die Geräte übernehmen
  ihn ohne Rückfrage, aber nur von jemandem, der nach ihrem letzten Stand dabei war. Wer noch keinen
  öffentlichen Schlüssel hat oder dessen Schlüssel nicht passt, wird vorher genannt und braucht eine
  neue Einladung.
- **Zurückziehen** hilft nur, solange die Person die Einladung nicht geöffnet hat; danach hilft
  Entfernen oder ein neuer Schlüssel.

**Zugang und Konto** (seit 2026-12-18): Der Admin erstellt pro Person einen eigenen Token für
das Daten-Repository und schickt ihn als persönlichen Zugangslink (`#admin` im
Hub). Alle Apps laufen unter derselben Adresse und teilen ihn, ein Link reicht für alle.
Beim ersten Öffnen legt die Person ein **Konto** an: Benutzername und Passkey (bis 2026-12-25 Passwort). Das Konto
(`users/<name>.json`, `formatVersion` 2) hat einen eigenen zufälligen Schlüssel, mit dem der
**Schlüsselbund** verschlüsselt ist: die Schlüssel all ihrer Bereiche in allen Apps. Dieser
Kontoschlüssel steht zweimal verschlüsselt in der Datei: mit dem Passwort und mit dem
**Wiederherstellungsschlüssel** (32 Zeichen, Crockford-Base32, in Achtergruppen). Lesbar stehen
nur der Benutzername und Fingerabdrücke (SHA-256) ihrer Tokens, nicht die Tokens selbst. Konten
der Version 1 (Schlüsselbund direkt mit dem Passwort verschlüsselt) werden beim nächsten
Anmelden oder in den Einstellungen umgestellt; Geräte, die noch den Passwort-Schlüssel halten,
kommen damit an den Kontoschlüssel und bleiben angemeldet.

- **Neues Gerät** (seit 2026-12-22): Benutzername und Passwort genügen. Die Kontodatei hat
  dafür das Feld `login`: der Token und sein Ablaufdatum, verschlüsselt mit dem Schlüssel aus
  dem Passwort. Ein Workflow in `app-data` (`.github/workflows/login.yml`) veröffentlicht bei
  jedem Push auf `users/` nur diese Felder auf GitHub Pages, unter
  `/app-data/login/<login.name>.json`. Der Name ist PBKDF2 (600 000 Runden) aus dem Passwort,
  Salz aus dem Benutzernamen (`login_name`); Pages listet keine Dateien. Ohne Passwort findet
  also niemand die Datei, und offline lässt sich nichts durchprobieren: Jeder Versuch ist eine
  Anfrage an die Website. Der Browser lädt die Datei, entschlüsselt den Token und meldet sich
  wie mit dem Zugangslink an. Wer einen Token hat, kann die Kontodateien lesen und dort
  Passwörter offline durchprobieren; darum muss ein neues Passwort schwer zu erraten sein
  (`new_password_problem`: 16 Zeichen, oder 12 mit drei Zeichenarten, gezählt ohne bekannte
  Wörter, Benutzername, Jahreszahlen, Wiederholungen und Folgen). Ältere Konten mit
  schwächerem Passwort bekommen kein `login`, bis sie ein neues wählen; mit starkem Passwort
  kommt es beim nächsten Anmelden. Die Umstellung ist seit 2026-12-23 Pflicht: Wer angemeldet ist und
  noch kein `login` hat, bestätigt beim Öffnen sein Passwort oder wählt ein neues, in einem Dialog über der
  Seite (`components/login_gate.rs`; nicht in lokal gestellten Apps und nicht ohne Verbindung). Ein
  neuer Token (neuer Zugangslink), ein neues Passwort, der Wiederherstellungsschlüssel und ein
  neuer Benutzername schreiben `login` neu. Den Zugangslink braucht es nur noch beim ersten Mal
  und wenn der Token abgelaufen ist; er geht weiterhin auch auf einem neuen Gerät.
- **Passkeys** (seit 2026-12-25, `spaces_core::passkey`, im Browser `spaces_web::passkey`): zusätzlich zum
  Passwort. Ohne Server prüft niemand die Signatur; es zählt das Geheimnis, das der Passkey mit der
  WebAuthn-Erweiterung PRF herausgibt (32 Bytes, immer dieselben für `PRF_INPUT`, nur auf dieser Adresse). Daraus
  entstehen per SHA-256 ein Dateiname und ein Schlüssel. Unter `passkeys` hat die Kontodatei je Passkey den
  Namen, den Kontoschlüssel und das Login (Benutzername, Token, Ablauf), beides mit dem Schlüssel des Passkeys
  verschlüsselt. Der Workflow veröffentlicht nur Name und Login, neben denen der Passwörter. Bezeichnung, Datum
  und Schlüssel der Passkeys stehen im Schlüsselbund: So kommen ein neuer Token und ein neuer Benutzername in
  alle Logins, ohne jeden Passkey zu fragen. Entfernen löscht die Datei auf der Website; ältere Versionen der
  Kontodatei im Verlauf öffnet der Passkey weiterhin (wie ein altes Passwort). Ein Passkey hängt an der Adresse
  `stemstem5000.github.io`: Unter einer neuen müssten alle neu angelegt werden.
- **Ohne Passwort** (seit 2026-12-25): Einstellungen bestätigt man mit Passwort oder Passkey (`Proof`); nur der
  Benutzername braucht das Passwort, solange es eines gibt (das Login hängt daran). Bei der dritten
  Anmeldung mit einem Passkey (`passkeySignIns` im Schlüsselbund) entfernt die App das Passwort (`remove_password`:
  `kdf`, `wrappedKey` und `login`), in den Einstellungen geht es sofort. Danach zeigt dieses Gerät den
  Wiederherstellungsschlüssel, bis die Person bestätigt, dass sie ihn gespeichert hat (`key_to_save`). Der letzte Passkey lässt sich dann nicht entfernen. Neue Konten entstehen nur mit
  Passkey, und ein Konto ohne Passwort bekommt nie wieder eines. Sind alle Passkeys verloren, legt man mit
  Zugangslink und Wiederherstellungsschlüssel einen neuen an (`recover_with_passkey`); ein vergessenes Passwort
  fällt dabei weg. Nur Konten mit Passwort können stattdessen ein neues Passwort setzen, für Browser ohne Passkeys. `components/passkey_prompt.rs` fordert auf, einen Passkey anzulegen; «Später» gilt 14 Tage pro Gerät. Der
  Adminbereich zeigt pro Konto, wie weit es ist. «Anmelden» fragt
  zuerst nach dem Passkey, die Felder für das Passwort erscheinen erst danach. Ein neuer Token über den Passkey
  entfernt das Login des Passworts.
- **Formatversion der Kontodatei**: Konten mit Passkeys haben Version 3, damit Apps von vorher sie nicht öffnen und
  beim Speichern die neuen Felder verlieren; mit Profilbild ist es aus demselben Grund Version 4. Wer ein Feld ergänzt (auch im Schlüsselbund), erhöht die Version
  (`ACCOUNT_FORMAT_VERSION`). Ältere Apps speichern dann nichts, bis sie neu geladen sind.
- **Neuer Token** (abgelaufen): mit Benutzername und Passwort anmelden, der neue Fingerabdruck
  kommt dazu. Ein Token gehört zu höchstens einem Konto.
- **Teilen**: Wer eingeladen wird, braucht ein eigenes Konto; danach liegt der Schlüssel darin.
- **Anmelden im Hub** (`#anmelden`, Knopf oben rechts; die Startseiten der Apps verweisen dorthin):
  mit Benutzername und Passwort. Einen Zugangslink fügt man nicht ein, man öffnet ihn (seit
  2026-12-22 gibt es kein Feld mehr dafür); er führt direkt zu «Konto anlegen» oder «Anmelden».
  Wer die App auf dem iPhone-Home-Bildschirm hat (eigener Speicher), legt das Konto im Browser
  an und meldet sich danach in der App mit Benutzername und Passwort an. Ein neuer Zugangslink
  nach Ablauf lässt sich in der App einfügen, zusammen mit dem Passwort: So kommt der neue Token
  ins Konto und in das `login` (`components/access.rs`). Auf den anderen Geräten genügt dann das
  Passwort, sie holen den Token aus dem `login`. Beim Start ersetzt der eigene Token die älteren,
  die der Browser noch bei den Bereichen hat (`drop_old_tokens`). Das Feld zeigt sich ab 30 Tagen vor dem
  Ablauf, danach, und wenn GitHub den Token ablehnt; in den Einstellungen immer, wenn es
  ein Ablaufdatum gibt. Wer einen Zugang ohne Ablauf hat, sieht nichts davon.
- **Menü** (`components/app_menu.rs`): Das App-Symbol oben links wechselt zwischen den Bereichen, führt zur
  Startseite der App und zu den anderen Apps. Das Zahnrad daneben öffnet die Einstellungen des offenen Bereichs (`#bereich`). Einzeln installiert fehlen die anderen Apps
  (`launch.rs`: als App gestartet und in diesem Tab nie im Hub gewesen). «Home» im App-Menü geht im Verlauf zum Hub
  zurück oder ersetzt die App durch ihn, eine andere App ersetzt die offene: «Zurück» führt danach nicht wieder hinein.
- **Konto** (`#einstellungen`, oben rechts das Bild der Person, im Hub und in jeder App selbst, `components/account_pages.rs`; ebenso
  `#anmelden` und `#zugang`): Wiederherstellungsschlüssel anzeigen oder neu
  erzeugen, Passwort ändern, Benutzername ändern. Alles fragt nach dem Passwort. Ein neues
  Passwort lässt die anderen Geräte angemeldet (der Kontoschlüssel bleibt); ein neuer
  Benutzername verschiebt die Datei samt Schlüsselpaar und Einladungen, die anderen Geräte finden sie über ihren Token wieder.
  Admin-Konten (`ADMINS`) behalten ihren Namen. Abmelden geht ebenfalls dort.
- **Passwort vergessen**: Beim Anmelden «Passwort vergessen?», mit dem
  Wiederherstellungsschlüssel ein neues setzen. Ohne Passwort und ohne ihn sind Bereiche, die
  die Person mit niemandem teilt, verloren.
- Ändern zwei Geräte das Konto gleichzeitig, wird der Schlüsselbund zusammengeführt (pro
  Bereich gewinnt die neuere Änderung, Entferntes bleibt entfernt).

Alle Apps teilen sich ein Daten-Repository; jede legt ihre Dateien in einem eigenen Ordner
ab (`data_dir`: `meals/`, `budget/`, `finance/`).

Der Code stammt aus dem Mahlzeitenplan. Dateiformat und Speicherschlüssel im Browser sind
dieselben geblieben, so bleiben Geräte angemeldet und Dateien lesbar. Das vom Admin signierte
Verzeichnis der Bereiche (`registry.json`) ist seit 2026-12-18 entfernt: Bereiche legen ihre
Leute selbst an, und der Name steht lesbar in jeder Datei. Die alte Datei im Ordner `meals/`
liest keine App mehr.

## Was die Crates können

- **Verschlüsselung**: zufälliger Schlüssel (ältere Bereiche: aus der Passphrase, PBKDF2-SHA-256, 600 000 Durchgänge),
  AES-GCM. Das Format der App und die ID des Bereichs sind an den Geheimtext gebunden.
  GitHub sieht nur Geheimtext.
- **Speichern ohne Überschreiben**: Jede Speicherung ist ein Commit. Hat jemand anderes
  inzwischen gespeichert, werden beide Änderungen zusammengeführt (Dreiweg-Merge der App).
  Haben beide dasselbe geändert, zählt die neuere Änderung, nicht das Gerät, das zuletzt speichert. Jede Speicherung
  nennt im Geheimtext den Editor, der sie gemacht hat (`savedBy`): So erkennt ein Gerät Änderungen, die schon
  angekommen sind, obwohl die Antwort fehlte (App geschlossen, Verbindung weg), und spielt sie nicht nochmals ein
  (`rebase_edits`).
- **Wann gespeichert wird**, in allen Apps gleich (`editor.rs`, `typing.rs`): 5 Sekunden nach der letzten Änderung.
  Wer gerade tippt, wird nicht unterbrochen: dann 30 Sekunden nach dem letzten Zeichen, oder 5 Sekunden nachdem die
  Textfelder verlassen sind. Beim Wechsel des Reiters und beim Verlassen der App sofort. Die Apps melden dafür nichts selbst.
- **Schutz vor Manipulation**: Ein Zähler im Geheimtext erkennt alte, zurückgeschriebene
  Dateien. Die neuste echte Version lässt sich aus dem Verlauf wiederherstellen.
- **Name**: steht verschlüsselt in der Datei; ändern zwei Geräte gleichzeitig, gewinnt
  die Umbenennung. Seit 2026-12-18 steht er zusätzlich lesbar in der Datei (`name`), damit der
  Admin die Bereiche auseinanderhält; lesen kann ihn jede Person mit Zugang zum Repository.
  Massgebend für die Leute im Bereich bleibt der verschlüsselte. Dateien ohne lesbaren Namen
  bekommen ihn, sobald jemand den Bereich öffnet.
- **Kopieren** (eigene Karte auf der Startseite, also auch unter «Hinzufügen …», in Budget und Finanzen; ein neuer Bereich fängt immer leer an): legt einen neuen Bereich mit demselben Inhalt und
  eigenem Schlüssel an, nur für die Person, die kopiert. Mitglieder, Einladungen und Verlauf kommen nicht mit.
  Noch nicht gesendete Änderungen dieses Geräts sind dabei. Eine App bietet es mit `Starter.copy` an.
- **Verlassen**: Wer geht, trägt sich aus der Liste der Leute aus; der Bereich verschwindet aus
  dem eigenen Konto. Ist sonst niemand eingetragen, lässt sich ein Bereich nur löschen, damit
  keiner zurückbleibt, den niemand mehr öffnen kann.
- **Löschen**: Wer dabei ist, löscht einen Bereich in den Einstellungen für alle (Name zur Bestätigung
  eintippen). Vorher wird eine letzte Version verschlüsselt als gelöscht markiert: Die Geräte der
  anderen erkennen daran ein absichtliches Löschen (statt einer von Fremden entfernten Datei),
  bieten «Von diesem Gerät entfernen» an und können die letzte Version noch zurückholen.
- **Admin-Übersicht** (`#admin` im Hub, für alle Apps zusammen): die Konten und alle
  Bereiche im Repository mit Namen, letzter Änderung und wer sie gemacht hat; vergessene lassen
  sich dort löschen. «Gelöschte anzeigen» sucht im Verlauf nach gelöschten Bereichen und Konten
  und holt sie mit «Wiederherstellen» zurück, so verschlüsselt, wie sie waren. Bei einem in der
  App gelöschten Bereich kommt die Version vor der Löschmarkierung zurück. Auf GitHub prüft die
  Suche die neusten 500 Commits des Ordners und davon höchstens 40 im Detail (gewöhnliches
  Speichern überspringt sie anhand der Commit-Nachricht); Älteres steht im Git-Verlauf.
- **Wer was geändert hat**: Alle Tokens laufen über das Konto des Admins, git allein zeigt also
  nicht, wer gespeichert hat. Jedes Gerät hängt deshalb den Namen seiner Person an die
  Commit-Nachricht (`Von: anna`): den Benutzernamen des Kontos. Das ist eine Angabe des Geräts,
  kein Beweis.
- **Ablauf des Tokens**: Neue Tokens laufen nicht ab. Ältere Zugangslinks nennen noch ein Datum;
  ab 30 Tagen vorher erinnert die App daran, um einen neuen Zugangslink zu bitten.
- **Links** (alles im Fragment, nie an einen Server): Zugang (Token, früher auch ein Ablaufdatum, Vorschlag für
  den Benutzernamen) und Anfragen für einen Zugang. `#einladung` öffnet nur die Startseite.
- **Gerät**: Liste der Bereiche mit Token und Namen, offener Bereich. Den einzelnen Zugang
  früherer Versionen übernimmt sie automatisch.
- **Ohne Verbindung**: Jedes Gerät hält pro Bereich eine verschlüsselte Kopie (IndexedDB
  `spaces-offline`): den letzten Stand und noch nicht gesendete Änderungen. Ist GitHub nicht
  erreichbar, öffnet sich der Bereich aus der Kopie; die Änderungen werden gesendet (und mit
  denen anderer Geräte zusammengeführt), sobald die Verbindung wieder da ist.
- **Oberfläche** (`spaces-web`): automatisch speichernder Editor, Entsperren, Einrichten,
  Reparieren, Einladen, Umbenennen, Verlassen, Löschen, Umschalter, Startkarten
  (Konto anlegen, Anmelden, Bereiche, neu anlegen, Einladungen, Zugang anfragen),
  Admin-Bereich (Zugangslinks, Konten).

## Aufbau

| Ordner | Inhalt |
|---|---|
| `core/` | `spaces-core`: alles ohne Browser, getestet mit `cargo test`. Das Feature `test-support` liefert reine Rust-Implementierungen für die Tests der Apps. |
| `web/` | `spaces-web`: WebCrypto, GitHub-API, IndexedDB, local storage, Leptos-Ansichten |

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

Die Apps im selben Monorepo hängen über den Pfad davon ab (`[workspace.dependencies]` der
`Cargo.toml` im Hauptordner): Eine Änderung hier gilt sofort für alle und wird mit ihnen getestet.

## Grenzen und Ideen für später

Bewusst so entschieden:

- «Persönlich» und «Haushalt» sind kein eigenes Konzept: Ob einen Bereich eine Person nutzt
  oder mehrere, hängt nur davon ab, wer eingeladen ist.
- Ein Token gilt für das ganze Daten-Repository, nicht für eine Datei. Die Bereiche
  trennen ihre Schlüssel, die Konten die Passwörter. Wer einen Token hat, kann Dateien
  löschen; den Verlauf schützt die Regel gegen Force-Push im Daten-Repository.
- Im Debug-Build (`trunk serve`) speichern die Tokens `dev` und `dev-…` (eine pro
  Testperson) im local storage statt auf GitHub.
- Es ist immer nur ein Bereich offen. Andere Bereiche werden nicht im Hintergrund
  synchronisiert, sondern beim Öffnen geladen.
- Der lokale Modus (Datei auf dem Gerät) bleibt ohne Konto in allen Apps, mit Konto nur in Budget und Finanzen.

Noch nicht umgesetzt:

- Synchronisieren im Hintergrund für Bereiche, die nicht offen sind.
- Bereiche zwischen Apps teilen, z. B. Budget und Finanzen in einer Datei.
- Ein Finanzplan-Bereich für mehrere Personen (Paar mit gemeinsamer Projektion); heute ist
  er für eine Person gedacht, technisch aber wie jeder Bereich teilbar.
