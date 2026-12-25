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
                "Das kann vorkommen, vor allem auf dem iPhone. Tippe oben rechts auf «Anmelden» und melde dich \
                 mit Passkey oder mit Benutzername und Passwort an.",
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
                    "Öffne ihn, wähl einen Benutzernamen und leg einen Passkey an: Damit meldest du dich auf jedem Gerät \
                     an, mit Face ID, Fingerabdruck oder PIN. Du brauchst dafür einen aktuellen Browser.",
                    "Schreib deinen Wiederherstellungsschlüssel auf und bewahre ihn sicher auf. Du findest ihn auch in \
                     den Einstellungen (Zahnrad oben rechts).",
                ],
            ),
            text(
                "Neues Gerät",
                "Tippe auf «Anmelden» und bestätige mit deinem Passkey. Hast du noch keinen, gib Benutzername und Passwort ein. Alles, was in deinem Konto ist, ist \
                 wieder da, in allen Apps. Klappt das noch nicht, weil dein Konto älter ist, öffne dort einmal \
                 deinen Zugangslink, melde dich an und bestätige dein Passwort.",
            ),
            text(
                "Passkey",
                "In den Einstellungen fügst du einen Passkey hinzu. Damit meldest du dich mit Face ID, Fingerabdruck \
                 oder PIN an, ohne Benutzername und Passwort. Er liegt in deinem Passwortmanager, z. B. in Apple \
                 Passwörter oder im Google Passwortmanager, und ist auf allen Geräten da, auf denen du diesen \
                 benutzt. Nicht jeder Speicherort eignet sich, die App sagt es dir beim Erstellen. Hast \
                 du dich dreimal damit angemeldet, entfernt die App dein Passwort und zeigt dir den \
                 Wiederherstellungsschlüssel zum Aufschreiben.",
            ),
            text(
                "Passwort vergessen oder Passkey verloren",
                "Öffne deinen Zugangslink und wähle «Wiederherstellen»: Mit dem Wiederherstellungsschlüssel legst du einen \
                 neuen Passkey an. Hast du nichts davon mehr und bist nirgends mehr angemeldet, kommst du nicht mehr an deine Daten. Auch der Admin kann \
                 dann nicht helfen.",
            ),
            text(
                EXPIRY_HEADING,
                "Dein Zugang hat ein Ablaufdatum. Du siehst es in jeder App unter «Mehr», und die App erinnert dich 30 \
                 Tage vorher. Den neuen Link vom Admin fügst du auf der Startseite oder in den Einstellungen ein; im \
                 gleichen Konto geht es weiter.",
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
                "Ohne Konto arbeitet jede App mit einer Datei, die du selbst öffnest und speicherst. Dann wird nichts \
                 hochgeladen. Mit Konto stellst du eine App dafür in den Einstellungen (Zahnrad oben rechts) auf lokal.",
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
                "Verschlüsselt und entschlüsselt wird nur in deinem Browser. Bei GitHub liegen ausschliesslich \
                 verschlüsselte Dateien, in einem privaten Repository. Die Apps haben keinen eigenen Server, keine \
                 Werbung und kein Tracking, und sie laden keinen Code von fremden Seiten.",
            ),
            text(
                "Die Verfahren",
                "Alles ist mit AES-GCM und 256-Bit-Schlüsseln verschlüsselt, mit einem zufälligen Startwert für jede \
                 Verschlüsselung. AES-GCM bemerkt auch, wenn jemand die verschlüsselten Daten verändert. Aus Passwörtern \
                 entstehen Schlüssel mit PBKDF2-SHA-256 und 600 000 Durchgängen, damit Raten langsam und teuer ist. \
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
                "Dein Konto ist ein verschlüsselter Schlüsselbund mit den Schlüsseln all deiner Bereiche. Er ist mit \
                 einem zufälligen Kontoschlüssel verschlüsselt. Diesen Kontoschlüssel gibt es mehrfach verpackt: \
                 mit deinem Passwort, mit deinem Wiederherstellungsschlüssel (160 zufällige Bits) und mit jedem Passkey. \
                 Dein Passwort wird nirgends gespeichert und nie gesendet. Dein Gerät behält den Kontoschlüssel so, \
                 dass er sich benutzen, aber nicht auslesen lässt.",
            ),
            text(
                "Der Zugang",
                "Dein Zugangslink enthält einen persönlichen GitHub-Token, der nur das Daten-Repository öffnet und \
                 abläuft. Im Konto steht von ihm nur ein Fingerabdruck. Für die Anmeldung ohne Link liegt er \
                 zusätzlich mit deinem Passwort verschlüsselt auf der Website. Den Namen dieser Datei errechnet die \
                 App aus Benutzername und Passwort, und die Website zeigt keine Liste ihrer Dateien. Ohne dein \
                 Passwort findet sie also niemand, und jeder Rateversuch ist eine Anfrage an die Website.",
            ),
            text(
                "Passkeys",
                "Ein Passkey gibt nach Face ID, Fingerabdruck oder PIN ein Geheimnis aus 256 zufälligen Bits heraus, \
                 und nur auf dieser Website (WebAuthn mit der Erweiterung PRF). Daraus entsteht ein Schlüssel, der \
                 deinen Kontoschlüssel und deinen Token ein weiteres Mal verpackt. Zu erraten gibt es dabei nichts, \
                 und eine gefälschte Website bekommt das Geheimnis nicht. Neue Konten haben nur Passkeys. Hat deines noch ein Passwort, bleibt \
                 es daneben ein Weg hinein, bis die App es nach der dritten Anmeldung mit einem Passkey entfernt.",
            ),
            text(
                "Wo die Grenzen sind",
                "Wer einen Zugang hat, sieht Benutzernamen, die Namen der Bereiche und wer wann etwas geändert hat, und \
                 für wen eine Einladung bereitliegt, aber nicht wozu und von wem. Wer entfernt wurde, könnte ältere \
                 Versionen im Verlauf weiterhin lesen. \
                 Mit einem Zugang lassen sich Dateien auch löschen, ihr Verlauf bleibt aber bei GitHub. Und die \
                 Kontodateien lassen sich damit lesen, um darin Passwörter durchzuprobieren. Darum verlangt die App ein Passwort, das schwer zu erraten ist. Ist es entfernt, \
                 öffnet es ältere Versionen der Kontodatei im Verlauf weiterhin. Wer \
                 dein entsperrtes Gerät in der Hand hat, kommt an deine Daten: Abmelden löscht die Schlüssel vom \
                 Gerät. Und die Verschlüsselung schützt dich vor GitHub und vor anderen Nutzern, nicht vor dem Code \
                 selbst: Wer die Apps ändern kann, könnte eine Version ausliefern, die Schlüssel abgreift. Da \
                 vertraust du dem Admin.",
            ),
        ],
    },
    Topic {
        title: "Gemeinsam nutzen",
        hint: "Budget, Essensplan, Rezeptbuch oder Einkaufsliste teilen",
        blocks: &[
            text(
                "Einladen",
                "Unter «Mehr» in der App gibst du den Benutzernamen ein. Die andere Person sieht die Einladung auf \
                 der Startseite und in der App und nimmt sie an oder lehnt ab. Sie braucht einen eigenen Zugang und \
                 ein Konto. Bis sie angenommen hat, kannst du die Einladung zurückziehen.",
            ),
            text(
                "Gleichzeitig arbeiten",
                "Ihr könnt gleichzeitig ändern, die App führt alles zusammen. Ändert ihr genau dasselbe, gilt eine \
                 der beiden Änderungen.",
            ),
            text(
                "Jemanden ausschliessen",
                "Unter «Mehr» steht, wer dabei ist, mit «Entfernen» daneben. Alle anderen bleiben dabei und merken \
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
                "Etwas klappt nicht?",
                "Melde es unter «Feedback geben» auf der Startseite. Dort hinterlässt du auch Ideen und Wünsche.",
            ),
        ],
    },
];
