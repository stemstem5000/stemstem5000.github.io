//! The page about the apps (`#info` in the hub): what someone new wants to
//! know, by topic. The apps themselves are in [`crate::APPS`].
use spaces_core::lang::tr;

/// A topic that opens in a window.
pub struct Topic {
    pub title: &'static str,
    /// What is in it, shown before it is opened.
    pub hint: &'static str,
    pub blocks: Vec<Block>,
}

/// A short heading, then a text or numbered steps (or both).
pub struct Block {
    pub heading: &'static str,
    pub text: &'static str,
    pub steps: Vec<&'static str>,
}

fn text(heading: &'static str, text: &'static str) -> Block {
    Block { heading, text, steps: vec![] }
}

fn steps(heading: &'static str, steps: Vec<&'static str>) -> Block {
    Block { heading, text: "", steps }
}

/// Only for those whose access has an end.
pub fn expiry_heading() -> &'static str {
    tr("Zugang läuft ab", "Access expires")
}

pub fn topics() -> Vec<Topic> {
    vec![
        Topic {
            title: tr("Als App installieren", "Install as an app"),
            hint: tr(
                "Auf iPhone, Android und Computer, ohne App Store",
                "On iPhone, Android and computer, without an app store",
            ),
            blocks: vec![
                text(
                    tr("Wie das geht", "How it works"),
                    tr(
                        "Die Apps sind Web-Apps: Du installierst sie direkt aus dem Browser. Danach öffnest du sie wie jede \
                 andere App über ein Symbol, im Vollbild ohne Adressleiste.",
                        "The apps are web apps: you install them directly from the browser. After that you open them with an icon like any other app, full screen and without an address bar.",
                    ),
                ),
                steps(
                    tr("iPhone und iPad (Safari)", "iPhone and iPad (Safari)"),
                    vec![
                        tr("Die Startseite in Safari öffnen.", "Open the home screen of the apps in Safari."),
                        tr(
                            "Unten (iPad: oben) auf «Teilen» tippen, das Quadrat mit dem Pfeil nach oben.",
                            "Tap “Share” at the bottom (iPad: at the top), the square with the arrow pointing up.",
                        ),
                        tr(
                            "«Zum Home-Bildschirm» wählen; falls es fehlt, in der Liste nach unten scrollen.",
                            "Choose “Add to Home Screen”; if it is missing, scroll down in the list.",
                        ),
                        tr(
                            "Falls angezeigt, «Als Web-App öffnen» eingeschaltet lassen, dann auf «Hinzufügen» tippen.",
                            "If shown, leave “Open as Web App” switched on, then tap “Add”.",
                        ),
                    ],
                ),
                steps(
                    tr("Android (Chrome)", "Android (Chrome)"),
                    vec![
                        tr("Die Startseite in Chrome öffnen.", "Open the home screen of the apps in Chrome."),
                        tr("Oben rechts auf das Menü ⋮ tippen.", "Tap the menu ⋮ at the top right."),
                        tr(
                            "«App installieren» oder «Zum Startbildschirm hinzufügen» wählen.",
                            "Choose “Install app” or “Add to Home screen”.",
                        ),
                        tr("Mit «Installieren» bzw. «Hinzufügen» bestätigen.", "Confirm with “Install” or “Add”."),
                    ],
                ),
                steps(
                    tr("Computer", "Computer"),
                    vec![
                        tr(
                            "Chrome oder Edge: in der Adressleiste rechts auf das Symbol zum Installieren klicken.",
                            "Chrome or Edge: click the install icon on the right of the address bar.",
                        ),
                        tr(
                            "Safari auf dem Mac: im Menü «Ablage» die Option «Zum Dock hinzufügen» wählen.",
                            "Safari on the Mac: choose “Add to Dock” in the “File” menu.",
                        ),
                    ],
                ),
                text(
                    tr("Eine genügt", "One is enough"),
                    tr(
                        "Installiere nur die Startseite, von dort erreichst du alle Apps. Brauchst du eine App oft, kannst du \
                 sie auf dieselbe Weise mit eigenem Symbol installieren. Einzeln installiert bleibt sie für sich und \
                 führt nicht zu den anderen Apps.",
                        "Only install the home screen; you can reach all apps from there. If you often need one app, you can install it in the same way with its own icon. Installed on its own, it stays by itself and does not lead to the other apps.",
                    ),
                ),
                text(
                    tr("Nach dem Installieren abgemeldet?", "Signed out after installing?"),
                    tr(
                        "Das kann vorkommen, vor allem auf dem iPhone. Tippe oben rechts auf «Anmelden» und bestätige mit \
                 deinem Passkey.",
                        "That can happen, especially on the iPhone. Tap “Sign in” at the top right and confirm with your passkey.",
                    ),
                ),
            ],
        },
        Topic {
            title: tr("Zugang und Konto", "Access and account"),
            hint: tr("Anmelden, neues Gerät, Passkey verloren", "Signing in, new device, lost passkey"),
            blocks: vec![
                steps(
                    tr("So fängst du an", "How to start"),
                    vec![
                        tr(
                            "Tippe auf der Startseite auf «Anmelden» und dann auf «Zugang anfragen». Schick die Anfrage der \
                     Person, die dir die Apps gezeigt hat.",
                            "Tap “Sign in” on the home screen and then “Ask for access”. Send the request to the person who showed you the apps.",
                        ),
                        tr(
                            "Du bekommst deinen persönlichen Zugangslink zurück. Er gilt für alle Apps.",
                            "You get your personal access link back. It is valid for all apps.",
                        ),
                        tr(
                            "Öffne ihn, wähl einen Benutzernamen und leg einen Passkey an: Damit meldest du dich auf jedem Gerät \
                     an, mit Face ID, Fingerabdruck oder PIN. Du brauchst dafür einen aktuellen Browser.",
                            "Open it, choose a username and create a passkey: you use it to sign in on every device, with Face ID, fingerprint or PIN. You need a current browser for this.",
                        ),
                        tr(
                            "Schreib deinen Wiederherstellungsschlüssel auf und bewahre ihn sicher auf. Du findest ihn auch \
                     unter «Konto» (dein Bild oben rechts).",
                            "Write down your recovery key and keep it in a safe place. You can also find it under “Account” (your picture at the top right).",
                        ),
                    ],
                ),
                text(
                    tr("Neues Gerät", "New device"),
                    tr(
                        "Tippe auf «Anmelden» und bestätige mit deinem Passkey. Alles, was in deinem Konto ist, ist wieder \
                 da, in allen Apps.",
                        "Tap “Sign in” and confirm with your passkey. Everything in your account is back, in all apps.",
                    ),
                ),
                text(
                    tr("Passkey", "Passkey"),
                    tr(
                        "Mit einem Passkey meldest du dich mit Face ID, Fingerabdruck oder PIN an, ohne etwas einzutippen. \
                 Er liegt dort, wo dein Gerät Passkeys aufbewahrt, z. B. in Apple Passwörter oder im Google \
                 Passwortmanager, und ist auf allen Geräten da, die denselben Speicherort benutzen. Nicht jeder \
                 eignet sich, die App sagt es dir beim Erstellen. Weitere Passkeys fügst du unter «Konto» \
                 hinzu, z. B. für ein Gerät einer anderen Marke.",
                        "With a passkey you sign in with Face ID, fingerprint or PIN, without typing anything. It is kept where your device stores passkeys, e.g. in Apple Passwords or Google Password Manager, and is available on all devices that use the same place. Not every place is suitable; the app tells you when you create it. You can add more passkeys under “Account”, e.g. for a device of another brand.",
                    ),
                ),
                text(
                    tr("Passkey verloren", "Lost your passkey"),
                    tr(
                        "Öffne deinen Zugangslink und wähle «Wiederherstellen»: Mit dem Wiederherstellungsschlüssel legst \
                 du einen neuen Passkey an. Hast du auch ihn nicht mehr und bist nirgends mehr angemeldet, kommst \
                 du nicht mehr an deine Daten. Auch der Admin kann dann nicht helfen.",
                        "Open your access link and choose “Restore”: with the recovery key you create a new passkey. If you no longer have that either and are not signed in anywhere, you can no longer get to your data. Not even the admin can help then.",
                    ),
                ),
                text(
                    tr("Dein Konto hat noch ein Passwort?", "Does your account still have a password?"),
                    tr(
                        "Das ist nur bei älteren Konten so. Füg unter «Konto» einen Passkey hinzu. Nach der dritten \
                 Anmeldung damit entfernt die App das Passwort und zeigt dir den Wiederherstellungsschlüssel zum \
                 Aufschreiben. Bis dahin kannst du dich auch mit Benutzername und Passwort anmelden.",
                        "Only older accounts do. Add a passkey under “Account”. After you have signed in with it three times, the app removes the password and shows you the recovery key to write down. Until then you can also sign in with username and password.",
                    ),
                ),
                text(
                    expiry_heading(),
                    tr(
                        "Dein Zugang hat ein Ablaufdatum. Du siehst es unter «Konto», und die App erinnert dich 30 \
                 Tage vorher. Den neuen Link vom Admin fügst du auf der Startseite oder unter «Konto» ein; im \
                 gleichen Konto geht es weiter.",
                        "Your access has an expiry date. You can see it under “Account”, and the app reminds you 30 days before. Paste the new link from the admin on the home screen or under “Account”; you continue in the same account.",
                    ),
                ),
            ],
        },
        Topic {
            title: tr("Deine Daten", "Your data"),
            hint: tr("Wo sie liegen und wer sie lesen kann", "Where it is and who can read it"),
            blocks: vec![
                text(
                    tr("Online und Ende-zu-Ende verschlüsselt", "Online and end-to-end encrypted"),
                    tr(
                        "Deine Daten liegen online bei GitHub. Alles, was du in den Apps einträgst, ist verschlüsselt, ausser \
                 Rezepte, die du veröffentlichst. Lesen können es nur du und die Leute, mit denen du teilst, auch GitHub \
                 und der Admin nicht. Nicht verschlüsselt sind dein Benutzername, wann du etwas speicherst und Feedback, \
                 das du nicht privat meldest.",
                        "Your data is stored online on GitHub. Everything you enter in the apps is encrypted, except recipes you publish. Only you and the people you share with can read it, not GitHub and not the admin. Your username, the times when you save something and feedback you do not send privately are not encrypted.",
                    ),
                ),
                text(
                    tr(
                        "Budget und Finanzen: auch nur auf deinem Gerät",
                        "Budget and Finances: also only on your device",
                    ),
                    tr(
                        "Online sind deine Daten sehr gut geschützt, aber hundertprozentige Sicherheit kann niemand garantieren. \
                 Lohn, Ausgaben und Vermögen sind besonders heikel. Willst du sie darum lieber nicht online haben, stellst \
                 du Budget und Finanzen unter «Konto» (dein Bild oben rechts) auf lokal. Dann arbeitest du mit einer Datei, \
                 die du selbst öffnest und speicherst, und nichts davon wird hochgeladen. Um die Sicherung der Datei \
                 kümmerst du dich selbst.",
                        "Online, your data is very well protected, but nobody can guarantee one hundred per cent security. Salary, spending and wealth are especially sensitive. If you would rather not have them online, set Budget and Finances to local under “Account” (your picture at the top right). Then you work with a file that you open and save yourself, and nothing of it is uploaded. Backing up the file is up to you.",
                    ),
                ),
                text(
                    tr(
                        "Kochen, Backen und Einkaufen: mit Konto immer online",
                        "Cooking, Baking and Shopping: always online with an account",
                    ),
                    tr(
                        "Rezepte und Einkaufslisten sind nicht heikel, und ihr Nutzen liegt im Teilen und darin, dass sie auf allen \
                 Geräten da sind. Darum gibt es hier mit Konto keine Wahl. Verschlüsselt sind sie genauso.",
                        "Recipes and shopping lists are not sensitive, and their benefit lies in sharing them and having them on all devices. That is why there is no choice here with an account. They are encrypted in the same way.",
                    ),
                ),
                text(
                    tr("Ohne Konto", "Without an account"),
                    tr(
                        "Ohne Konto arbeitet jede App lokal mit einer Datei auf deinem Gerät. Teilen und Abgleichen gehen dann nicht.",
                        "Without an account every app works locally with a file on your device. Sharing and syncing are then not possible.",
                    ),
                ),
                text(
                    tr("Ohne Internet", "Without internet"),
                    tr(
                        "Einmal geöffnet, starten Home und die Apps auch ohne Verbindung. Deine Änderungen werden gesendet, sobald \
                 du wieder online bist.",
                        "Once opened, the home screen and the apps also start without a connection. Your changes are sent as soon as you are online again.",
                    ),
                ),
            ],
        },
        Topic {
            title: tr("Sicherheit im Detail", "Security in detail"),
            hint: tr(
                "Für alle, die genau wissen wollen, wie die Apps deine Daten schützen",
                "For everyone who wants to know exactly how the apps protect your data",
            ),
            blocks: vec![
                text(
                    tr("Der Grundsatz", "The principle"),
                    tr(
                        "Die Apps verschlüsseln Ende-zu-Ende: Verschlüsselt und entschlüsselt wird nur in den Browsern der Leute, \
                 die dabei sind, und nur sie haben die Schlüssel. Bei GitHub liegt der Inhalt verschlüsselt, in einem \
                 privaten Repository. Ausgenommen sind Rezepte, die du veröffentlichst, öffentliches Feedback und die \
                 Benutzernamen. Die Apps haben keinen eigenen Server, keine \
                 Werbung und kein Tracking, und sie laden keinen Code von fremden Seiten.",
                        "The apps encrypt end to end: encryption and decryption only happen in the browsers of the members, and only they have the keys. On GitHub the content is stored encrypted, in a private repository. Exceptions are recipes you publish, public feedback and the usernames. The apps have no server of their own, no advertising and no tracking, and they do not load code from other sites.",
                    ),
                ),
                text(
                    tr("Die Verfahren", "The methods"),
                    tr(
                        "Alles ist mit AES-GCM und 256-Bit-Schlüsseln verschlüsselt, mit einem zufälligen Startwert für \
                 jede Verschlüsselung. AES-GCM bemerkt auch, wenn jemand die verschlüsselten Daten verändert. \
                 Gerechnet wird mit der eingebauten Kryptografie des Browsers (Web Crypto).",
                        "Everything is encrypted with AES-GCM and 256-bit keys, with a random starting value for every encryption. AES-GCM also notices when someone changes the encrypted data. The calculations use the cryptography built into the browser (Web Crypto).",
                    ),
                ),
                text(
                    tr("Budgets, Pläne, Rezeptbücher, Einkaufslisten", "Budgets, plans, recipe books, shopping lists"),
                    tr(
                        "Jedes hat einen eigenen, zufälligen Schlüssel. Er liegt nur in den Konten derer, die dabei sind. \
                 Entfernt ihr jemanden, wird alles mit einem neuen Schlüssel verschlüsselt, den nur die \
                 Verbleibenden bekommen.",
                        "Each has its own random key. It is only in the accounts of the members. If you remove someone, everything is encrypted with a new key that only the remaining members receive.",
                    ),
                ),
                text(
                    tr("Einladungen", "Invitations"),
                    tr(
                        "Jedes Konto hat ein Schlüsselpaar: Der öffentliche Teil verschlüsselt, nur der private öffnet \
                 wieder. Eine Einladung enthält den Schlüssel des Budgets, Plans oder Rezeptbuchs und ist mit dem \
                 öffentlichen Schlüssel der eingeladenen Person verschlüsselt (ECDH mit P-256 und AES-GCM). Dein \
                 Konto merkt sich die öffentlichen Schlüssel der Leute, mit denen du zu tun hast, und warnt, wenn \
                 sich einer ändert. Wer ganz sicher sein will, vergleicht den Prüfcode: Beide sehen dieselben zwölf Emojis.",
                        "Every account has a key pair: the public part encrypts, and only the private part opens it again. An invitation contains the key of the budget, plan or recipe book and is encrypted with the public key of the invited person (ECDH with P-256 and AES-GCM). Your account remembers the public keys of the people you deal with and warns you if one changes. If you want to be completely sure, compare the check code: both of you see the same twelve emojis.",
                    ),
                ),
                text(
                    tr("Dein Konto", "Your account"),
                    tr(
                        "Dein Konto ist ein verschlüsselter Schlüsselbund mit den Schlüsseln all deiner Bereiche. Er ist \
                 mit einem zufälligen Kontoschlüssel verschlüsselt. Diesen Kontoschlüssel gibt es mehrfach \
                 verpackt: mit jedem deiner Passkeys und mit deinem Wiederherstellungsschlüssel (160 zufällige \
                 Bits). Dein Gerät behält den Kontoschlüssel so, dass er sich benutzen, aber nicht auslesen lässt.",
                        "Your account is an encrypted key ring with the keys of all your spaces. It is encrypted with a random account key. This account key is wrapped several times: with each of your passkeys and with your recovery key (160 random bits). Your device keeps the account key in such a way that it can be used but not read out.",
                    ),
                ),
                text(
                    tr("Der Zugang", "The access"),
                    tr(
                        "Dein Zugangslink enthält einen persönlichen GitHub-Token, der nur das Daten-Repository öffnet. Neue \
                 Tokens laufen nicht ab, der Admin kann sie aber jederzeit sperren. Im Konto steht von ihm nur ein Fingerabdruck. Für die Anmeldung ohne Link liegt er \
                 zusätzlich auf der Website, verschlüsselt mit deinem Passkey. Auch den Namen dieser Datei \
                 errechnet die App aus dem Passkey, und die Website zeigt keine Liste ihrer Dateien.",
                        "Your access link contains a personal GitHub token that only opens the data repository. New tokens do not expire, but the admin can block them at any time. The account only holds a fingerprint of it. For signing in without the link it is also on the website, encrypted with your passkey. The app calculates the name of this file from the passkey, too, and the website does not list its files.",
                    ),
                ),
                text(
                    tr("Passkeys", "Passkeys"),
                    tr(
                        "Ein Passkey gibt nach Face ID, Fingerabdruck oder PIN ein Geheimnis aus 256 zufälligen Bits \
                 heraus, und nur auf dieser Website (WebAuthn mit der Erweiterung PRF). Daraus entsteht ein \
                 Schlüssel, der deinen Kontoschlüssel und deinen Token verpackt. Zu erraten gibt es dabei nichts, \
                 und eine gefälschte Website bekommt das Geheimnis nicht.",
                        "After Face ID, fingerprint or PIN a passkey releases a secret of 256 random bits, and only on this website (WebAuthn with the extension PRF). It becomes a key that wraps your account key and your token. There is nothing to guess, and a fake website does not get the secret.",
                    ),
                ),
                text(
                    tr("Ältere Konten mit Passwort", "Older accounts with a password"),
                    tr(
                        "Hier verpackt auch das Passwort den Kontoschlüssel und den Token. Der Schlüssel dafür entsteht mit \
                 PBKDF2-SHA-256 und 600 000 Durchgängen, damit Raten langsam und teuer ist. Das Passwort wird \
                 nirgends gespeichert und nie gesendet. Wer einen Zugang hat, kann die Kontodatei aber lesen und \
                 darin Passwörter durchprobieren. Darum ist ein Passkey sicherer. Ist das Passwort entfernt, öffnet \
                 es ältere Versionen der Kontodatei im Verlauf weiterhin.",
                        "Here the password also wraps the account key and the token. Its key is made with PBKDF2-SHA-256 and 600 000 rounds, so that guessing is slow and expensive. The password is not stored anywhere and never sent. But whoever has access can read the account file and try passwords on it. That is why a passkey is safer. Once the password is removed, it still opens older versions of the account file in the history.",
                    ),
                ),
                text(
                    tr("Fremde Bausteine", "Third-party components"),
                    tr(
                        "Die Apps bestehen auch aus frei verfügbaren Programmbibliotheken. Vor jeder Veröffentlichung und einmal pro \
                 Woche wird automatisch geprüft, ob in einer davon eine Sicherheitslücke bekannt ist. Mit einer bekannten \
                 Lücke wird in der Regel nichts veröffentlicht.",
                        "The apps also consist of freely available software libraries. Before every release and once a week it is checked automatically whether a vulnerability is known in one of them. As a rule, nothing is released with a known vulnerability.",
                    ),
                ),
                text(
                    tr("Wo die Grenzen sind", "Where the limits are"),
                    tr(
                        "Wer mit seinem Zugang an den Apps vorbei direkt auf das Daten-Repository zugreift, sieht Benutzernamen, \
                 wer wann etwas geändert hat und für wen eine Einladung bereitliegt, aber nicht \
                 wozu und von wem. Wie ein Bereich heisst, steht höchstens noch in älteren Versionen im Verlauf. So lassen sich auch Dateien löschen, ihr Verlauf bleibt aber bei GitHub. Wer entfernt wurde, könnte ältere \
                 Versionen im Verlauf weiterhin lesen. Wer dein entsperrtes Gerät in der Hand hat, kommt an deine \
                 Daten: Abmelden löscht die Schlüssel vom Gerät. Und die Verschlüsselung schützt dich vor GitHub \
                 und vor anderen Nutzern, nicht vor dem Code selbst: Wer die Apps ändern kann, könnte eine Version \
                 ausliefern, die Schlüssel abgreift. Da vertraust du dem Admin.",
                        "Whoever uses their access to go directly to the data repository, past the apps, sees usernames, who changed something when and for whom an invitation is waiting, but not what for and from whom. The name of a space is at most still in older versions in the history. Files can be deleted this way, too, but their history stays on GitHub. Whoever was removed could still read older versions in the history. Whoever holds your unlocked device can get at your data: signing out deletes the keys from the device. And the encryption protects you from GitHub and from other users, not from the code itself: whoever can change the apps could deliver a version that steals keys. Here you trust the admin.",
                    ),
                ),
            ],
        },
        Topic {
            title: tr("Gemeinsam nutzen", "Using it together"),
            hint: tr(
                "Budget, Essensplan, Rezeptbuch oder Einkaufsliste teilen",
                "Share a budget, meal plan, recipe book or shopping list",
            ),
            blocks: vec![
                text(
                    tr("Einladen", "Inviting"),
                    tr(
                        "In den Einstellungen (Zahnrad oben neben dem Namen) gibst du den Benutzernamen ein. Die andere Person sieht die Einladung auf \
                 der Startseite und in der App und nimmt sie an oder lehnt ab. Sie braucht einen eigenen Zugang und \
                 ein Konto. Bis sie angenommen hat, kannst du die Einladung zurückziehen.",
                        "In the settings (gear at the top next to the name) you enter the username. The other person sees the invitation on the home screen and in the app and accepts or declines it. They need their own access and an account. You can withdraw the invitation until they have accepted it.",
                    ),
                ),
                text(
                    tr("Gleichzeitig arbeiten", "Working at the same time"),
                    tr(
                        "Ihr könnt gleichzeitig ändern, die App führt alles zusammen. Ändert ihr genau dasselbe, gilt die \
                 neuere Änderung.",
                        "You can all make changes at the same time, and the app merges everything. If you change exactly the same thing, the newer change counts.",
                    ),
                ),
                text(
                    tr("Jemanden ausschliessen", "Removing someone"),
                    tr(
                        "In den Einstellungen (Zahnrad oben) steht, wer dabei ist, mit «Entfernen» daneben. Alle anderen bleiben dabei und merken \
                 nichts. Entfernen können alle, die dabei sind.",
                        "The settings (gear at the top) show who the members are, with “Remove” next to them. Everyone else stays and notices nothing. All members can remove someone.",
                    ),
                ),
            ],
        },
        Topic {
            title: tr("Neue Versionen und Hilfe", "New versions and help"),
            hint: tr("Was sich ändert und wo du dich meldest", "What changes and where to get in touch"),
            blocks: vec![
                text(
                    tr("Aktualisieren", "Updating"),
                    tr(
                        "Neue Versionen kommen von selbst, ohne App Store. Bist du gerade am Arbeiten, fragt die App zuerst. \
                 Was neu ist, steht unter «Neuigkeiten».",
                        "New versions arrive by themselves, without an app store. If you are working at that moment, the app asks first. “News” tells you what is new.",
                    ),
                ),
                text(
                    tr("Welche Version habe ich?", "Which version do I have?"),
                    tr(
                        "Die Nummer steht ganz unten auf der Seite «Konto» (ohne Konto «Einstellungen»), zum Beispiel «Version 317 \
                 vom 27.12.2026». Die Startseite und jede App haben ihre eigene, die Nummern dürfen sich also unterscheiden. \
                 Ist dieselbe App auf einem Gerät älter, öffne sie dort mit Internet neu.",
                        "The number is at the very bottom of the page “Account” (without an account “Settings”), for example “Version 317 of 27.12.2026”. The home screen and every app have their own, so the numbers may differ. If the same app is older on one device, open it there again with an internet connection.",
                    ),
                ),
                text(
                    tr("Etwas klappt nicht?", "Something does not work?"),
                    tr(
                        "Melde es unter «Feedback geben» auf der Startseite. Dort hinterlässt du auch Ideen und Wünsche.",
                        "Report it under “Give feedback” on the home screen. You can leave ideas and wishes there, too.",
                    ),
                ),
            ],
        },
    ]
}
