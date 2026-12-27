# Architektur

Wie die Apps zusammenhängen, was sie gemeinsam haben und wie Konten, Teilen und Sicherheit funktionieren.
Einen Überblick über das Repository gibt das [README](README.md), alle Einzelheiten zu den Bereichen stehen in
[`crates/spaces/README.md`](crates/spaces/README.md).

## Das Wichtigste

- **Es gibt keinen eigenen Server.** Die Apps sind eine statische Website und laufen ganz im Browser. Die Daten liegen
  als verschlüsselte Dateien in einem privaten GitHub-Repository.
- **Verschlüsselt wird auf dem Gerät.** GitHub und der Admin sehen Inhalte nur verschlüsselt.
- **Ein Konto gilt für alle Apps.** Es enthält die Schlüssel zu allen Bereichen einer Person.
- **Geteilt wird ein Bereich, nicht ein Konto.** Ein Bereich ist zum Beispiel ein Budget oder ein Rezeptbuch, für eine
  Person oder für mehrere.

## Konten, Schlüssel und Bereiche

Anna und Ben teilen sich ein Budget, Annas Finanzplan gehört ihr allein. Jeder Pfeil heisst «öffnet»:

```mermaid
flowchart TB
    subgraph anna["Anna"]
        aPass["Passkey<br/>(Face ID, Fingerabdruck, PIN)"]
        aRec["Wiederherstellungs-<br/>schlüssel"]
    end
    subgraph ben["Ben"]
        bPass["Passkey"]
        bRec["Wiederherstellungs-<br/>schlüssel"]
    end

    subgraph data["Privates Repository app-data auf GitHub"]
        subgraph aFile["users/anna.json"]
            aKey["Kontoschlüssel<br/>(zufällig)"] --> aRing["Schlüsselbund"]
        end
        subgraph bFile["users/ben.json"]
            bKey["Kontoschlüssel<br/>(zufällig)"] --> bRing["Schlüsselbund"]
        end
        plan["Annas Finanzplan<br/>finance/households/….json"]
        budget["Gemeinsames Budget<br/>budget/households/….json"]
    end

    aPass --> aKey
    aRec --> aKey
    bPass --> bKey
    bRec --> bKey
    aRing -- "Schlüssel Finanzplan" --> plan
    aRing -- "Schlüssel Budget" --> budget
    bRing -- "Schlüssel Budget" --> budget

    classDef person fill:#dbeafe,stroke:#2563eb,color:#111827
    classDef key fill:#fef3c7,stroke:#d97706,color:#111827
    classDef space fill:#dcfce7,stroke:#16a34a,color:#111827
    class aPass,aRec,bPass,bRec person
    class aKey,aRing,bKey,bRing key
    class plan,budget space
```

- **Passkey:** Er gibt nach Face ID, Fingerabdruck oder PIN ein Geheimnis heraus, das nur auf dieser Website gilt.
  Damit wird der Kontoschlüssel entschlüsselt. Ältere Konten können dafür noch ein Passwort haben.
- **Wiederherstellungsschlüssel:** 32 Zeichen, die man aufbewahrt. Sie öffnen das Konto, wenn alle Passkeys weg sind.
  Sind auch sie verloren, kann niemand das Konto öffnen, auch der Admin nicht.
- **Schlüsselbund:** Er enthält pro Bereich einen zufälligen Schlüssel, über alle Apps. Ein neuer Passkey ändert daran
  nichts, weil nur der Kontoschlüssel neu verpackt wird.
- **Bereich:** eine Datei mit eigenem Schlüssel. Darin stehen auch der Name und wer dabei ist.

Verschlüsselt wird mit AES-GCM (256 Bit). Das Verfahren merkt auch, wenn jemand den Geheimtext verändert hat.

## Zugang und Schlüssel sind zweierlei

Zum Lesen eines Bereichs braucht es beides:

| | Was es erlaubt | Woher es kommt |
|---|---|---|
| **Zugang** (GitHub-Token) | die Dateien im Repository `app-data` laden und speichern | einmal vom Admin, als persönlicher Link |
| **Schlüssel** | den Inhalt eines Bereichs entschlüsseln | aus dem eigenen Konto |

Auf einem neuen Gerät genügt der Passkey: Der Token liegt damit verschlüsselt auf einer eigenen kleinen Website von
`app-data`, unter einem Namen, den nur der Passkey ergibt.

## Jemanden einladen

Jedes Konto hat ein Schlüsselpaar: Mit dem öffentlichen Teil verschlüsseln andere etwas für diese Person, nur sie kann es
mit dem privaten Teil öffnen. So kommt der Schlüssel des Bereichs von Anna zu Ben, ohne dass ihn sonst jemand sieht:

```mermaid
sequenceDiagram
    actor Anna
    participant G as app-data (GitHub)
    actor Ben
    Anna->>G: Bens öffentlichen Schlüssel holen (keys/ben.json)
    Note over Anna: verschlüsselt den Schlüssel<br/>des Budgets für Ben
    Anna->>G: Einladung ablegen (invites/ben/….json)
    G->>Ben: Einladung liegt bereit
    Note over Ben: öffnet sie mit seinem<br/>privaten Schlüssel
    Ben->>G: Schlüssel in den eigenen Schlüsselbund, Einladung löschen
    Ben->>G: Budget öffnen und sich als Mitglied eintragen
    opt Prüfcode
        Anna-->>Ben: zwölf Emojis vergleichen: gleich = niemand hat Schlüssel ausgetauscht
    end
```

**Jemanden entfernen** gibt dem Bereich einen neuen Schlüssel. Wer bleibt, bekommt ihn auf demselben Weg automatisch.
Was die entfernte Person früher schon lesen konnte, bleibt für sie im Verlauf lesbar.

## Speichern

```mermaid
flowchart LR
    edit["Änderung<br/>in der App"] --> copy["Verschlüsselte Kopie<br/>auf dem Gerät"]
    copy --> check{"Hat inzwischen<br/>jemand gespeichert?"}
    check -- nein --> save["Verschlüsseln<br/>und speichern"]
    check -- ja --> merge["Beide Änderungen<br/>zusammenführen"] --> save
    save --> git[("app-data<br/>ein Commit")]
    copy -. "ohne Verbindung:<br/>später senden" .-> copy
```

- Haben zwei Geräte dasselbe Feld geändert, zählt die neuere Änderung.
- Neue Einträge haben zufällige IDs, damit zwei Geräte nie dieselbe vergeben.
- Jede Version bleibt im Git-Verlauf. Gelöschte oder beschädigte Bereiche lassen sich daraus zurückholen.
- Ein Zähler im verschlüsselten Teil verrät, wenn jemand eine alte Datei zurückschreibt.

**Lokaler Modus:** Ohne Konto arbeitet man mit einer Datei auf dem eigenen Gerät. Mit Konto lassen sich nur Budget und
Finanzen darauf umstellen, weil Lohn, Ausgaben und Vermögen heikel sind. Diese Datei ist nicht verschlüsselt, und um ihre
Sicherung kümmert man sich selbst.

## Wer sieht was?

| | Leute im Bereich | Admin | Andere mit Zugang | Ohne Zugang |
|---|---|---|---|---|
| Inhalt eines Bereichs | ja | nein | nein | nein |
| Name eines Bereichs | ja | nein | nein | nein |
| Zeitpunkt der Änderungen und wer sie gemacht hat | ja | ja | ja | nein |
| Benutzernamen, für wen eine Einladung bereitliegt | ja | ja | ja | nein |
| Profilbild | ja | nein | nein | nein |
| Veröffentlichte Rezepte, mit dem Namen des Rezeptbuchs oder Haushalts | ja | ja | ja, das ist ihr Zweck | nein |

Der Admin sieht, dass es einen Bereich gibt und welches Konto ihn wann zuletzt gespeichert hat, aber nicht, wie er heisst.
In älteren Versionen im Git-Verlauf kann der Name noch lesbar stehen.

Benutzernamen und Zeitpunkte sieht man nicht in den Apps, sondern nur, wenn man mit dem Token direkt auf das Repository
zugreift. Der Admin sieht sie auch im Admin-Bereich. Private Tickets im Feedback lesen nur der Admin und wer sie
geschrieben hat.

### Grenzen

- Ein Token gilt für das ganze Repository. Wer einen hat, kann fremde Dateien nicht lesen, aber überschreiben oder löschen.
  Die Apps merken das, und der Git-Verlauf hat die letzte echte Version.
- Wer ein entsperrtes Gerät in der Hand hat, auf dem jemand angemeldet ist, kommt an dessen Daten.
- Die Website selbst muss echt sein: Wer den Code auf `main` ändern kann, könnte die Verschlüsselung umgehen.
- Die Verschlüsselung ist stark, aber vollständige Sicherheit kann niemand garantieren.

## Wie der Code aufgeteilt ist

Alles zu Konten, Teilen und Verschlüsselung steht einmal in `crates/spaces`. Eine App beschreibt nur noch ihr eigenes
Dokument: wie es geprüft und wie es zusammengeführt wird (`SpaceDocument`).

```mermaid
flowchart TB
    hub["Home<br/>Anmelden, Admin, Feedback"]
    subgraph apps["Apps"]
        direction LR
        meals["Kochen"]
        baking["Backen"]
        shopping["Einkaufen"]
        budget["Budget"]
        finance["Finanzen"]
    end
    subgraph food["Rund ums Essen"]
        direction LR
        recipes["recipes, recipe-web<br/>Rezepttexte und Fotos"]
        take["take-over<br/>Zutaten auf die Einkaufsliste"]
    end
    subgraph spaces["crates/spaces: für alle Apps"]
        direction LR
        web["spaces-web<br/>Browser, GitHub, Oberfläche"] --> core["spaces-core<br/>Konten, Verschlüsselung,<br/>Einladungen, Zusammenführen"]
    end
    hub --> spaces
    meals & baking & shopping --> food
    food --> spaces
    budget & finance --> spaces

    classDef app fill:#dbeafe,stroke:#2563eb,color:#111827
    classDef shared fill:#dcfce7,stroke:#16a34a,color:#111827
    class hub,meals,baking,shopping,budget,finance app
    class recipes,take,web,core shared
```

Jede App hat zwei Teile: `core/` rechnet und prüft ohne Browser und ist getestet, `web/` ist die Oberfläche. Dieselbe
Trennung gilt für `spaces`.

| Thema | Datei in `crates/spaces/core/src/` |
|---|---|
| Konto, Schlüsselbund, Wiederherstellung | [`account.rs`](crates/spaces/core/src/account.rs) |
| Passkeys | [`passkey.rs`](crates/spaces/core/src/passkey.rs) |
| Bereiche: Format, Speichern, Reparieren | [`space.rs`](crates/spaces/core/src/space.rs) |
| Einladungen und Prüfcode | [`invites.rs`](crates/spaces/core/src/invites.rs), [`keypair.rs`](crates/spaces/core/src/keypair.rs) |
| Zusammenführen | [`merge.rs`](crates/spaces/core/src/merge.rs) |
| Arbeiten ohne Verbindung | [`offline.rs`](crates/spaces/core/src/offline.rs) |
| Verschlüsselung | [`crypto.rs`](crates/spaces/core/src/crypto.rs), im Browser [`web_crypto.rs`](crates/spaces/web/src/web_crypto.rs) |
