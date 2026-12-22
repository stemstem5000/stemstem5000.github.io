//! The page about the apps (`#info` in the hub): what someone new wants to
//! know, by topic. The apps themselves are in [`crate::APPS`].

/// A topic that folds open.
pub struct Topic {
    pub title: &'static str,
    /// What is in it, shown while it is closed.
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
                 sie auf dieselbe Weise zusätzlich mit eigenem Symbol installieren.",
            ),
            text(
                "Nach dem Installieren abgemeldet?",
                "Das kann vorkommen, vor allem auf dem iPhone. Tippe oben rechts auf «Anmelden» und melde dich \
                 mit Benutzername und Passwort an.",
            ),
        ],
    },
    Topic {
        title: "Zugang und Konto",
        hint: "Anmelden, neues Gerät, Passwort vergessen",
        blocks: &[
            steps(
                "So fängst du an",
                &[
                    "Tippe auf der Startseite auf «Anmelden» und dann auf «Zugang anfragen». Schick die Anfrage der \
                     Person, die dir die Apps gezeigt hat.",
                    "Du bekommst deinen persönlichen Zugangslink zurück. Er gilt für alle Apps.",
                    "Öffne ihn und lege dein Konto an, mit Benutzername und Passwort. Lass das Passwort am besten \
                     von deinem Passwortmanager erzeugen: Damit meldest du dich auf jedem Gerät an.",
                    "Zeig in den Einstellungen (Zahnrad oben rechts) deinen Wiederherstellungsschlüssel an und \
                     bewahre ihn sicher auf.",
                ],
            ),
            text(
                "Neues Gerät",
                "Tippe auf «Anmelden» und gib Benutzername und Passwort ein. Alles, was in deinem Konto ist, ist \
                 wieder da, in allen Apps. Klappt das noch nicht, weil dein Konto älter ist, öffne dort einmal \
                 deinen Zugangslink und richte unter «Einstellungen» «Anmelden ohne Link» ein.",
            ),
            text(
                "Passwort vergessen",
                "Beim Anmelden setzt du mit dem Wiederherstellungsschlüssel ein neues Passwort. Hast du beides nicht \
                 mehr und bist nirgends mehr angemeldet, kommst du nicht mehr an deine Daten. Auch der Admin kann \
                 dann nicht helfen.",
            ),
            text(
                "Zugang läuft ab",
                "Ein Zugangslink kann ein Ablaufdatum haben. Du siehst es in jeder App unter «Mehr», und die App \
                 erinnert dich 30 Tage vorher. Mit einem neuen Link vom Admin geht es im gleichen Konto weiter.",
            ),
        ],
    },
    Topic {
        title: "Deine Daten",
        hint: "Wo sie liegen und wer sie lesen kann",
        blocks: &[
            text(
                "Online und verschlüsselt",
                "Deine Daten liegen online bei GitHub. Verschlüsselt wird schon auf deinem Gerät: Ohne den Schlüssel \
                 kann sie niemand lesen, auch GitHub und der Admin nicht.",
            ),
            text(
                "Was andere sehen",
                "Alle mit einem Zugang können die Benutzernamen und die Namen von Budgets, Plänen und \
                 Rezeptbüchern lesen, nicht aber den Inhalt. Rezepte, die du veröffentlichst, und Feedback, das du \
                 nicht privat meldest, sind für alle mit einem Zugang lesbar.",
            ),
            text(
                "Oder nur auf deinem Gerät",
                "Jede App arbeitet auch mit einer Datei, die du selbst öffnest und speicherst. Dann wird nichts \
                 hochgeladen, und du brauchst kein Konto.",
            ),
            text(
                "Ohne Internet",
                "Einmal geöffnet, starten die Apps auch ohne Verbindung. Deine Änderungen werden gesendet, sobald \
                 du wieder online bist.",
            ),
        ],
    },
    Topic {
        title: "Gemeinsam nutzen",
        hint: "Budget, Essensplan oder Rezeptbuch teilen",
        blocks: &[
            text(
                "Einladen",
                "Unter «Mehr» in der App erstellst du einen Einladungslink. Schick ihn nur über einen verschlüsselten \
                 Messenger, denn er enthält den Schlüssel. Wer mitmacht, braucht einen eigenen Zugang und ein Konto.",
            ),
            text(
                "Gleichzeitig arbeiten",
                "Ihr könnt gleichzeitig ändern, die App führt alles zusammen. Ändert ihr genau dasselbe, gilt eine \
                 der beiden Änderungen.",
            ),
            text(
                "Jemanden ausschliessen",
                "Mit «Schlüssel erneuern» unter «Mehr» sind alle anderen draussen, bis sie einen neuen \
                 Einladungslink von dir haben.",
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
                "Etwas klappt nicht?",
                "Melde es unter «Feedback geben» auf der Startseite. Dort hinterlässt du auch Ideen und Wünsche.",
            ),
        ],
    },
];
