//! The page about the apps (`#info` in the hub): what someone new wants to
//! know, by topic. The apps themselves are in [`crate::APPS`].

/// A topic that opens in a window.
pub struct Topic {
    pub title: &'static str,
    /// What is in it, shown before it is opened.
    pub hint: &'static str,
    pub blocks: &'static [Block],
}

/// A short heading, then a text or numbered steps (or both).
pub struct Block {
    pub heading: &'static str,
    pub text: &'static str,
    pub steps: &'static [&'static str],
}

const fn text(heading: &'static str, text: &'static str) -> Block {
    Block { heading, text, steps: &[] }
}

const fn steps(heading: &'static str, steps: &'static [&'static str]) -> Block {
    Block { heading, text: "", steps }
}

/// Only for those whose access has an end.
pub const EXPIRY_HEADING: &str = "Zugang läuft ab";

pub const TOPICS: &[Topic] = &[
    Topic {
        title: "Als App installieren",
        hint: "Auf iPhone, Android und Computer, ohne App Store",
        blocks: &[
            text(
                "Wie das geht",
                "Die Apps sind Web-Apps: Du installierst sie direkt aus dem Browser. Danach öffnest du sie wie jede \
                 andere App über ein Symbol, im Vollbild ohne Adressleiste.",
            ),
            steps(
                "iPhone und iPad (Safari)",
                &[
                    "Die Startseite in Safari öffnen.",
                    "Unten (iPad: oben) auf «Teilen» tippen, das Quadrat mit dem Pfeil nach oben.",
                    "«Zum Home-Bildschirm» wählen; falls es fehlt, in der Liste nach unten scrollen.",
                    "Falls angezeigt, «Als Web-App öffnen» eingeschaltet lassen, dann auf «Hinzufügen» tippen.",
                ],
            ),
            steps(
                "Android (Chrome)",
                &[
                    "Die Startseite in Chrome öffnen.",
                    "Oben rechts auf das Menü ⋮ tippen.",
                    "«App installieren» oder «Zum Startbildschirm hinzufügen» wählen.",
                    "Mit «Installieren» bzw. «Hinzufügen» bestätigen.",
                ],
            ),
            steps(
                "Computer",
                &[
                    "Chrome oder Edge: in der Adressleiste rechts auf das Symbol zum Installieren klicken.",
                    "Safari auf dem Mac: im Menü «Ablage» die Option «Zum Dock hinzufügen» wählen.",
                ],
            ),
            text(
                "Eine genügt",
                "Installiere nur die Startseite, von dort erreichst du alle Apps. Brauchst du eine App oft, kannst du \
                 sie auf dieselbe Weise mit eigenem Symbol installieren. Einzeln installiert bleibt sie für sich und \
                 führt nicht zu den anderen Apps.",
            ),
            text(
                "Nach dem Installieren abgemeldet?",
                "Das kann vorkommen, vor allem auf dem iPhone. Tippe oben rechts auf «Anmelden» und bestätige mit \
                 deinem Passkey.",
            ),
        ],
    },
    Topic {
        title: "Zugang und Konto",
        hint: "Anmelden, neues Gerät, Passkey verloren",
        blocks: &[
            steps(
                "So fängst du an",
                &[
                    "Tippe auf der Startseite auf «Anmelden» und dann auf «Zugang anfragen». Schick die Anfrage der \
                     Person, die dir die Apps gezeigt hat.",
                    "Du bekommst deinen persönlichen Zugangslink zurück. Er gilt für alle Apps.",
                    "Öffne ihn, wähl einen Benutzernamen und leg einen Passkey an: Damit meldest du dich auf jedem Gerät \
                     an, mit Face ID, Fingerabdruck oder PIN. Du brauchst dafür einen aktuellen Browser.",
                    "Schreib deinen Wiederherstellungsschlüssel auf und bewahre ihn sicher auf. Du findest ihn auch \
                     unter «Konto» (dein Bild oben rechts).",
                ],
            ),
            text(
                "Neues Gerät",
                "Tippe auf «Anmelden» und bestätige mit deinem Passkey. Alles, was in deinem Konto ist, ist wieder \
                 da, in allen Apps.",
            ),
            text(
                "Passkey",
                "Mit einem Passkey meldest du dich mit Face ID, Fingerabdruck oder PIN an, ohne etwas einzutippen. \
                 Er liegt dort, wo dein Gerät Passkeys aufbewahrt, z. B. in Apple Passwörter oder im Google \
                 Passwortmanager, und ist auf allen Geräten da, die denselben Speicherort benutzen. Nicht jeder \
                 eignet sich, die App sagt es dir beim Erstellen. Weitere Passkeys fügst du unter «Konto» \
                 hinzu, z. B. für ein Gerät einer anderen Marke.",
            ),
            text(
                "Passkey verloren",
                "Öffne deinen Zugangslink und wähle «Wiederherstellen»: Mit dem Wiederherstellungsschlüssel legst \
                 du einen neuen Passkey an. Hast du auch ihn nicht mehr und bist nirgends mehr angemeldet, kommst \
                 du nicht mehr an deine Daten. Auch der Admin kann dann nicht helfen.",
            ),
            text(
                "Dein Konto hat noch ein Passwort?",
                "Das ist nur bei älteren Konten so. Füg unter «Konto» einen Passkey hinzu. Nach der dritten \
                 Anmeldung damit entfernt die App das Passwort und zeigt dir den Wiederherstellungsschlüssel zum \
                 Aufschreiben. Bis dahin kannst du dich auch mit Benutzername und Passwort anmelden.",
            ),
            text(
                EXPIRY_HEADING,
                "Dein Zugang hat ein Ablaufdatum. Du siehst es unter «Konto», und die App erinnert dich 30 \
                 Tage vorher. Den neuen Link vom Admin fügst du auf der Startseite oder unter «Konto» ein; im \
                 gleichen Konto geht es weiter.",
            ),
        ],
    },
    Topic {
        title: "Deine Daten",
        hint: "Wo sie liegen und wer sie lesen kann",
        blocks: &[
            text(
                "Online und Ende-zu-Ende verschlüsselt",
                "Deine Daten liegen online bei GitHub, Ende-zu-Ende verschlüsselt: Dein Gerät verschlüsselt sie, bevor \
                 sie es verlassen, und erst deine Geräte und die der Leute, mit denen du teilst, entschlüsseln sie \
                 wieder. Dazwischen kann sie niemand lesen, auch GitHub und der Admin nicht.",
            ),
            text(
                "Was andere sehen",
                "In den Apps sehen andere nur, was du mit ihnen teilst. Rezepte, die du veröffentlichst, und Feedback, \
                 das du nicht privat meldest, sehen alle mit einem Zugang, samt dem Namen dazu.",
            ),
            text(
                "Wer Namen sieht",
                "Wie deine Budgets, Pläne, Rezeptbücher und Listen heissen, sehen nur du und die Leute, mit denen du sie \
                 teilst. Auch der Admin sieht die Namen nicht, nur dass es etwas gibt und welches Konto wann zuletzt \
                 gespeichert hat. Veröffentlichst du ein Rezept, steht der Name des Rezeptbuchs oder Plans dabei. \
                 Benutzernamen sind nicht verschlüsselt: Der Admin sieht sie in seinem Bereich, andere mit einem Zugang nur, \
                 wenn sie damit direkt auf das Daten-Repository zugreifen. Wähl also einen Benutzernamen, der nichts verrät.",
            ),
            text(
                "Budget und Finanzen: auch nur auf deinem Gerät",
                "Online sind deine Daten sehr gut geschützt, aber hundertprozentige Sicherheit kann niemand garantieren. \
                 Lohn, Ausgaben und Vermögen sind besonders heikel. Willst du sie darum lieber nicht online haben, stellst \
                 du Budget und Finanzen unter «Konto» (dein Bild oben rechts) auf lokal. Dann arbeitest du mit einer Datei, \
                 die du selbst öffnest und speicherst, und nichts davon wird hochgeladen. Um die Sicherung der Datei \
                 kümmerst du dich selbst.",
            ),
            text(
                "Kochen, Backen und Einkaufen: mit Konto immer online",
                "Rezepte und Einkaufslisten sind nicht heikel, und ihr Nutzen liegt im Teilen und darin, dass sie auf allen \
                 Geräten da sind. Darum gibt es hier mit Konto keine Wahl. Verschlüsselt sind sie genauso.",
            ),
            text(
                "Ohne Konto",
                "Ohne Konto arbeitet jede App lokal mit einer Datei auf deinem Gerät. Teilen und Abgleichen gehen dann nicht.",
            ),
            text(
                "Ohne Internet",
                "Einmal geöffnet, starten die Apps auch ohne Verbindung. Deine Änderungen werden gesendet, sobald \
                 du wieder online bist.",
            ),
        ],
    },
    Topic {
        title: "Sicherheit im Detail",
        hint: "Für alle, die genau wissen wollen, wie die Apps deine Daten schützen",
        blocks: &[
            text(
                "Der Grundsatz",
                "Die Apps verschlüsseln Ende-zu-Ende: Verschlüsselt und entschlüsselt wird nur in den Browsern der Leute, \
                 die dabei sind, und nur sie haben die Schlüssel. Bei GitHub liegt der Inhalt verschlüsselt, in einem \
                 privaten Repository. Ausgenommen sind Rezepte, die du veröffentlichst, öffentliches Feedback und die \
                 Namen. Die Apps haben keinen eigenen Server, keine \
                 Werbung und kein Tracking, und sie laden keinen Code von fremden Seiten.",
            ),
            text(
                "Die Verfahren",
                "Alles ist mit AES-GCM und 256-Bit-Schlüsseln verschlüsselt, mit einem zufälligen Startwert für \
                 jede Verschlüsselung. AES-GCM bemerkt auch, wenn jemand die verschlüsselten Daten verändert. \
                 Gerechnet wird mit der eingebauten Kryptografie des Browsers (Web Crypto).",
            ),
            text(
                "Budgets, Pläne, Rezeptbücher, Einkaufslisten",
                "Jedes hat einen eigenen, zufälligen Schlüssel. Er liegt nur in den Konten derer, die dabei sind. \
                 Entfernt ihr jemanden, wird alles mit einem neuen Schlüssel verschlüsselt, den nur die \
                 Verbleibenden bekommen.",
            ),
            text(
                "Einladungen",
                "Jedes Konto hat ein Schlüsselpaar: Der öffentliche Teil verschlüsselt, nur der private öffnet \
                 wieder. Eine Einladung enthält den Schlüssel des Budgets, Plans oder Rezeptbuchs und ist mit dem \
                 öffentlichen Schlüssel der eingeladenen Person verschlüsselt (ECDH mit P-256 und AES-GCM). Dein \
                 Konto merkt sich die öffentlichen Schlüssel der Leute, mit denen du zu tun hast, und warnt, wenn \
                 sich einer ändert. Wer ganz sicher sein will, vergleicht den Prüfcode: Beide sehen dieselben zwölf Emojis.",
            ),
            text(
                "Dein Konto",
                "Dein Konto ist ein verschlüsselter Schlüsselbund mit den Schlüsseln all deiner Bereiche. Er ist \
                 mit einem zufälligen Kontoschlüssel verschlüsselt. Diesen Kontoschlüssel gibt es mehrfach \
                 verpackt: mit jedem deiner Passkeys und mit deinem Wiederherstellungsschlüssel (160 zufällige \
                 Bits). Dein Gerät behält den Kontoschlüssel so, dass er sich benutzen, aber nicht auslesen lässt.",
            ),
            text(
                "Der Zugang",
                "Dein Zugangslink enthält einen persönlichen GitHub-Token, der nur das Daten-Repository öffnet. Neue \
                 Tokens laufen nicht ab, der Admin kann sie aber jederzeit sperren. Im Konto steht von ihm nur ein Fingerabdruck. Für die Anmeldung ohne Link liegt er \
                 zusätzlich auf der Website, verschlüsselt mit deinem Passkey. Auch den Namen dieser Datei \
                 errechnet die App aus dem Passkey, und die Website zeigt keine Liste ihrer Dateien.",
            ),
            text(
                "Passkeys",
                "Ein Passkey gibt nach Face ID, Fingerabdruck oder PIN ein Geheimnis aus 256 zufälligen Bits \
                 heraus, und nur auf dieser Website (WebAuthn mit der Erweiterung PRF). Daraus entsteht ein \
                 Schlüssel, der deinen Kontoschlüssel und deinen Token verpackt. Zu erraten gibt es dabei nichts, \
                 und eine gefälschte Website bekommt das Geheimnis nicht.",
            ),
            text(
                "Ältere Konten mit Passwort",
                "Hier verpackt auch das Passwort den Kontoschlüssel und den Token. Der Schlüssel dafür entsteht mit \
                 PBKDF2-SHA-256 und 600 000 Durchgängen, damit Raten langsam und teuer ist. Das Passwort wird \
                 nirgends gespeichert und nie gesendet. Wer einen Zugang hat, kann die Kontodatei aber lesen und \
                 darin Passwörter durchprobieren. Darum ist ein Passkey sicherer. Ist das Passwort entfernt, öffnet \
                 es ältere Versionen der Kontodatei im Verlauf weiterhin.",
            ),
            text(
                "Fremde Bausteine",
                "Die Apps bestehen auch aus frei verfügbaren Programmbibliotheken. Vor jeder Veröffentlichung und einmal pro \
                 Woche wird automatisch geprüft, ob in einer davon eine Sicherheitslücke bekannt ist. Mit einer bekannten \
                 Lücke wird in der Regel nichts veröffentlicht.",
            ),
            text(
                "Wo die Grenzen sind",
                "Wer mit seinem Zugang an den Apps vorbei direkt auf das Daten-Repository zugreift, sieht Benutzernamen, \
                 die Namen der Bereiche, wer wann etwas geändert hat und für wen eine Einladung bereitliegt, aber nicht \
                 wozu und von wem. So lassen sich auch Dateien löschen, ihr Verlauf bleibt aber bei GitHub. Wer entfernt wurde, könnte ältere \
                 Versionen im Verlauf weiterhin lesen. Wer dein entsperrtes Gerät in der Hand hat, kommt an deine \
                 Daten: Abmelden löscht die Schlüssel vom Gerät. Und die Verschlüsselung schützt dich vor GitHub \
                 und vor anderen Nutzern, nicht vor dem Code selbst: Wer die Apps ändern kann, könnte eine Version \
                 ausliefern, die Schlüssel abgreift. Da vertraust du dem Admin.",
            ),
        ],
    },
    Topic {
        title: "Gemeinsam nutzen",
        hint: "Budget, Essensplan, Rezeptbuch oder Einkaufsliste teilen",
        blocks: &[
            text(
                "Einladen",
                "In den Einstellungen (Zahnrad oben neben dem Namen) gibst du den Benutzernamen ein. Die andere Person sieht die Einladung auf \
                 der Startseite und in der App und nimmt sie an oder lehnt ab. Sie braucht einen eigenen Zugang und \
                 ein Konto. Bis sie angenommen hat, kannst du die Einladung zurückziehen.",
            ),
            text(
                "Gleichzeitig arbeiten",
                "Ihr könnt gleichzeitig ändern, die App führt alles zusammen. Ändert ihr genau dasselbe, gilt die \
                 neuere Änderung.",
            ),
            text(
                "Jemanden ausschliessen",
                "In den Einstellungen (Zahnrad oben) steht, wer dabei ist, mit «Entfernen» daneben. Alle anderen bleiben dabei und merken \
                 nichts. Entfernen können alle, die dabei sind.",
            ),
        ],
    },
    Topic {
        title: "Neue Versionen und Hilfe",
        hint: "Was sich ändert und wo du dich meldest",
        blocks: &[
            text(
                "Aktualisieren",
                "Neue Versionen kommen von selbst, ohne App Store. Bist du gerade am Arbeiten, fragt die App zuerst. \
                 Was neu ist, steht unter «Neuigkeiten».",
            ),
            text(
                "Welche Version habe ich?",
                "Die Nummer steht ganz unten auf der Seite «Konto» (ohne Konto «Einstellungen»), zum Beispiel «Version 317 \
                 vom 27.12.2026». Die Startseite und jede App haben ihre eigene, die Nummern dürfen sich also unterscheiden. \
                 Ist dieselbe App auf einem Gerät älter, öffne sie dort mit Internet neu.",
            ),
            text(
                "Etwas klappt nicht?",
                "Melde es unter «Feedback geben» auf der Startseite. Dort hinterlässt du auch Ideen und Wünsche.",
            ),
        ],
    },
];
