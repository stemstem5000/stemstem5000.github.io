//! What is new in the apps, for the people who use them (`#neuigkeiten` in
//! the hub). Each release with something to notice adds entries at the top.

use spaces_core::app::ALL_APPS;
use spaces_core::lang::{Lang, lang, tr};

/// One change, in plain words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct News {
    /// The day it was published, `YYYY-MM-DD`.
    pub date: &'static str,
    /// The app or apps it is about, as they are called on the home screen.
    pub app: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}

/// Newest first, in the current language. New entries go to the top, in both languages; in
/// English the list ends where the apps were only in German.
pub fn news() -> Vec<News> {
    let mut news = vec![
        News {
            date: "2027-01-01",
            app: "Finanzen",
            title: tr("«Risiko» einfacher", "“Risk” is simpler"),
            text: tr(
                "Die Kurve zeigt neu, wo Sparen, Bear, Base und Bull liegen und wie viele Börsenverläufe mindestens so gut sind. Auch die Tabelle pro Anlage zeigt diese vier Fälle, und die Seite ist kürzer.",
                "The curve now shows where saving, bear, base and bull are and how many market courses are at least that good. The table by investment shows these four cases too, and the page is shorter.",
            ),
        },
        News {
            date: "2027-01-01",
            app: "Finanzen",
            title: tr("Übersicht neu geordnet", "A tidier overview"),
            text: tr(
                "«Nur sparen», Bear, Base und Bull Case stehen jetzt ganz oben. Tippst du einen Fall an, zeigen die Karte und dein Vermögen seine Zahlen. Darunter siehst du auf einen Blick, wie sicher welcher Betrag pro Monat ist.",
                "“Saving only”, bear, base and bull case are now at the very top. Tap a case, and the card and your wealth show its figures. Below it you see at a glance how certain which amount per month is.",
            ),
        },
        News {
            date: "2027-01-01",
            app: "Finanzen",
            title: tr("Vermögenssteuer pro Jahr", "Wealth tax per year"),
            text: tr(
                "Unter «Projektion» zeigt eine neue Grafik, wie viel Vermögenssteuer du jedes Jahr bis zur Pensionierung zahlst. Den Kanton wählst du unter «Plan».",
                "Under “Projection”, a new chart shows how much wealth tax you pay every year until you retire. You choose the canton under “Plan”.",
            ),
        },
        News {
            date: "2027-01-01",
            app: "Finanzen",
            title: tr("Anlagen aus der Liste wählen", "Choose investments from a list"),
            text: tr(
                "Fügst du unter «Plan» eine Anlage hinzu, wählst du neu aus verbreiteten ETFs, Kryptowährungen und den Plänen der 3a-Anbieter. Name und Kosten sind dann ausgefüllt, und bei Krypto holt die App den Kurs selbst. Was nicht dabei ist, erfasst du wie bisher selbst.",
                "When you add an investment under “Plan”, you now choose from common ETFs, cryptocurrencies and the plans of the pillar 3a providers. Name and costs are then filled in, and for crypto the app gets the price itself. You still enter yourself what is not there.",
            ),
        },
        News {
            date: "2027-01-01",
            app: "Finanzen",
            title: tr("Vermögenssteuer abziehen", "Deduct the wealth tax"),
            text: tr(
                "Zahlst du die Vermögenssteuer aus dem Vermögen statt aus dem Lohn? Dann hake es unter «Plan» bei den Annahmen an. Die App zieht sie jedes Jahr bis zur Pensionierung ab, mit den Steuern deines Kantons.",
                "Do you pay the wealth tax out of your wealth instead of your salary? Then tick it under “Plan” in the assumptions. The app deducts it every year until you retire, with the taxes of your canton.",
            ),
        },
        News {
            date: "2027-01-01",
            app: "Finanzen",
            title: tr("Kosten pro Anlage", "Costs of each investment"),
            text: tr(
                "Unter «Plan» kannst du bei jeder Anlage angeben, was sie pro Jahr kostet, zum Beispiel die TER eines ETF. Die App zieht es überall von der Rendite ab. Das «i» beim Renditefeld erklärt neu, worauf du bei Prognosen achten musst.",
                "Under “Plan” you can enter what each investment costs per year, for example the TER of an ETF. The app deducts it from the return everywhere. The “i” at the return now explains what to look out for with forecasts.",
            ),
        },
        News {
            date: "2026-12-29",
            app: "Finanzen",
            title: tr("Wie oft dein Vermögen die Lücke deckt", "How many times your wealth covers the gap"),
            text: tr(
                "Die Übersicht zeigt neu, welche Lücke AHV und PK lassen, wie oft dein Vermögen sie deckt und in wie vielen Börsenverläufen das klappt. «150% gedeckt» kann nämlich heissen, dass dein Vermögen doppelt so viel bringt wie nötig.",
                "The overview now shows the gap that AHV and PK leave, how many times your wealth covers it, and in how many market courses that works out. “150% covered” can mean that your wealth brings twice what is necessary.",
            ),
        },
        News {
            date: "2026-12-29",
            app: "Finanzen",
            title: tr("Alle Börsenverläufe als Kurve", "All courses of the markets as a curve"),
            text: tr(
                "«Risiko» zeigt jetzt als Glockenkurve, von wie viel du in jedem durchgespielten Verlauf leben könntest und wo dein Plan liegt. Darunter steht, wie viel von deinem Bedarf fast sicher ist. Du kannst auf das Vermögen bei der Pensionierung wechseln. Eine zweite Karte zeigt pro Anlage neben dem Base Case einen schlechten und einen guten Verlauf. Deine erwartete Rendite gilt jetzt auch bei Krypto und einzelnen Aktien als Mitte; vorher rechnete die App dort strenger.",
                "“Risk” now shows as a bell curve how much you could live on in every course run through, and where your plan is. Below it says how much of what you need is nearly certain. You can switch to the wealth at retirement. A second card shows for each investment a bad and a good course next to the base case. Your expected return is now the middle for crypto and single stocks, too; before, the app was stricter there.",
            ),
        },
        News {
            date: "2026-12-29",
            app: "Finanzen",
            title: tr("Umschichten ist zurück", "Moving into bonds is back"),
            text: tr(
                "Die Übersicht zeigt wieder für alle, was es bringt und kostet, vor oder nach der Pensionierung einen Teil in Anleihen zu halten. Der Vergleich von Krypto mit einem Welt-ETF ist jetzt unter «Risiko», neu auch für einzelne Aktien.",
                "The overview again shows everyone what it brings and costs to keep part of the money in bonds before or after retirement. The comparison of crypto with a world ETF is now under “Risk”, and also there for single stocks.",
            ),
        },
        News {
            date: "2026-12-28",
            app: "Finanzen",
            title: tr("Krypto oder Welt-ETF", "Crypto or world ETF"),
            text: tr(
                "Hast du Krypto im Plan, vergleicht die Übersicht jetzt Rendite und Sicherheit: behalten, Gewinne mitnehmen, nur neues Geld in den ETF oder alles umschichten. Diese Karte ersetzt das Umschichten in Anleihen. Krypto schwankt in den Börsenverläufen neu nur noch teilweise mit den Aktien mit.",
                "If your plan contains crypto, the overview now compares return and safety: keep it, take gains, save only into the ETF or move everything. This card replaces moving into bonds. In the courses of the markets, crypto now follows stocks only in part.",
            ),
        },
        News {
            date: "2026-12-28",
            app: "Finanzen",
            title: tr("Was deinen Plan sicherer macht", "What makes your plan safer"),
            text: tr(
                "Wenn du noch arbeitest, zeigt «Risiko» jetzt, was du tun kannst, damit dein Geld öfter reicht: mehr sparen, anders anlegen, länger arbeiten oder im Alter weniger brauchen. Bei jedem Punkt steht, wie viel er bringt. Tippst du auf die Einstufung, zum Beispiel «Knapp», siehst du, was sie bedeutet.",
                "If you still work, “Risk” now shows what you can do so that your money lasts more often: save more, invest differently, work longer or need less in retirement. For each you see how much it helps. Tap the rating, for example “Tight”, to see what it means.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Finanzen",
            title: tr("Neuer Reiter «Risiko»", "New tab “Risk”"),
            text: tr(
                "Die App spielt 2000 Börsenverläufe mit guten und schlechten Jahren durch und zeigt, wie oft dein Geld reicht, welcher Betrag vorsichtig wäre und wie viel Vermögen du bei der Pensionierung haben könntest. Die Einzelereignisse sind von der Übersicht hierher gezogen.",
                "The app runs through 2000 courses of the markets with good and bad years and shows how often your money lasts, which amount would be careful and how much wealth you may have at retirement. The single events have moved here from the overview.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Finanzen",
            title: tr("Rendite als Diagramm", "Return as a chart"),
            text: tr(
                "Unter «Rendite» siehst du jetzt Balken für jedes Jahr, für alles zusammen oder eine einzelne Anlage. Darunter steht pro Anlage, was sie im Schnitt gebracht hat und was dein Plan annimmt.",
                "Under “Return” you now see bars for every year, for everything together or a single investment. Below, you see for each investment what it brought on average and what your plan assumes.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Finanzen",
            title: tr("Säule 3a: heute und bei der Pensionierung", "Pillar 3a: today and at retirement"),
            text: tr(
                "In der Übersicht steht beim Bezug der Säule 3a jetzt, wie viel der Betrag heute wert ist und wie viele Franken es im Jahr der Pensionierung sind.",
                "For drawing the pillar 3a, the overview now shows what the amount is worth today and how many francs it is in the year you retire.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Kochen und Backen und Einkaufen",
            title: tr("Alle Apps auf Englisch", "All apps in English"),
            text: tr(
                "Kochen, Backen und Einkaufen gibt es jetzt auch auf Englisch. Einkaufen versteht Zutaten in beiden Sprachen: «Zwiebeln» und «onions» sind derselbe Artikel.",
                "Cooking, Baking and Shopping are now available in English, too. Shopping understands ingredients in both languages: “Zwiebeln” and “onions” are the same item.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Finanzen",
            title: tr("Finanzen auf Englisch", "Finances in English"),
            text: tr(
                "Auch Finanzen gibt es jetzt auf Deutsch und Englisch. Begriffe wie AHV und PK bleiben und sind kurz erklärt.",
                "Finances is now available in German and English, too. Terms such as AHV and PK stay and are briefly explained.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Home und Budget",
            title: tr("Jetzt auch auf Englisch", "Now also in English"),
            text: tr(
                "Unter «Konto» (ohne Konto «Einstellungen») wählst du die Sprache. Home und Budget gibt es auf Deutsch und Englisch, die anderen Apps folgen.",
                "Choose the language under “Account” (without an account “Settings”). Home and Budget are available in German and English; the other apps will follow.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Budget und Finanzen",
            title: tr("Diagramme: Zahlen wieder ausblenden", "Charts: hiding the numbers again"),
            text: tr(
                "Tippst du am Telefon in ein Diagramm, zeigt es die Zahlen dazu. Tippst du daneben, verschwinden sie jetzt \
               wieder.",
                "If you tap a chart on your phone, it shows the numbers. If you tap next to it, they now disappear again.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Alle Apps",
            title: tr("Neues Aussehen im Stil von iOS", "New look in the style of iOS"),
            text: tr(
                "Reiter, Schalter, Knöpfe, Felder, Fenster und Menüs sehen jetzt aus wie auf dem iPhone. Die Markierung der \
               Reiter kannst du auch mit dem Finger ziehen.",
                "Tabs, switches, buttons, fields, windows and menus now look like on the iPhone. You can also drag the marker of the tabs with your finger.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Alle Apps",
            title: tr("Weniger falsche Meldungen", "Fewer false notices"),
            text: tr(
                "«Auf einem anderen Gerät wurde etwas geändert» erscheint nicht mehr, wenn du die Änderung selbst auf \
               diesem Gerät gemacht hast.",
                "“Something was changed on another device” no longer appears if you made the change yourself on this device.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Home",
            title: tr("Die Startseite geht auch ohne Internet", "The home screen also works without internet"),
            text: tr(
                "Einmal geöffnet, startet auch die Startseite ohne Verbindung, und du kommst von dort in deine Apps. Mit \
               Verbindung ist sie schneller da.",
                "Once opened, the home screen also starts without a connection, and you get to your apps from there. With a connection it appears faster.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Alle Apps",
            title: tr("Namen sind jetzt verschlüsselt", "Names are now encrypted"),
            text: tr(
                "Wie dein Budget, dein Plan, dein Rezeptbuch oder deine Liste heisst, sehen nur noch du und die Leute, mit \
               denen du teilst, auch der Admin nicht mehr. Benutzernamen sind weiterhin nicht verschlüsselt.",
                "Only you and the people you share with see the name of your budget, plan, recipe book or list, and no longer the admin. Usernames are still not encrypted.",
            ),
        },
        News {
            date: "2026-12-27",
            app: "Alle Apps",
            title: tr("Versionsnummer in den Einstellungen", "Version number in the settings"),
            text: tr(
                "Ganz unten in den Einstellungen steht klein, welche Version du hast. Die Startseite und jede App haben \
               ihre eigene Nummer. So siehst du, ob eine App auf zwei Geräten gleich aktuell ist.",
                "At the very bottom of the settings you see in small print which version you have. The home screen and every app have their own number. This tells you whether an app is equally up to date on two devices.",
            ),
        },
    ];
    if lang() == Lang::German {
        news.extend(GERMAN_ONLY);
    }
    news
}

/// How many entries there are in German, which has all of them: what a device has seen is
/// counted with it, whichever language it shows.
pub fn count_with_older(shown: usize) -> usize {
    if lang() == Lang::German { shown } else { shown + GERMAN_ONLY.len() }
}

/// The apps an entry is about, in the current language.
pub fn app_names(news: &News) -> String {
    let name = |name: &'static str| match name {
        "Alle Apps" => tr(name, "All apps"),
        _ => ALL_APPS.iter().find(|a| a.title == name).map_or(name, |a| a.title()),
    };
    news.app.split(" und ").map(name).collect::<Vec<_>>().join(tr(" und ", " and "))
}

/// From before the apps were translated.
const GERMAN_ONLY: &[News] = &[
    News {
        date: "2026-12-26",
        app: "Kochen und Backen und Budget und Finanzen",
        title: "Neues vermischt sich nicht mit Gelöschtem",
        text: "Hast du etwas gelöscht und gleich etwas Neues angelegt, während jemand das Gelöschte auf einem anderen Gerät \
               noch bearbeitete, konnten sich die beiden vermischen. Das passierte selten und ist jetzt behoben.",
    },
    News {
        date: "2026-12-26",
        app: "Alle Apps",
        title: "Viele Anfragen sind kein Problem mehr",
        text: "Nimmt GitHub für kurze Zeit keine Anfragen mehr an, sagt die App das jetzt so. Vorher hiess es, dein \
               Zugang sei ungültig. Und eine App, die lange offen bleibt, holt sich neue Versionen von selbst.",
    },
    News {
        date: "2026-12-26",
        app: "Budget und Finanzen",
        title: "Kleine Fehler behoben",
        text: "Der Vorschlag für Freizeit im neuen Budget geht auch mit Rappen genau auf. In Finanzen geht ein Entwurf auf \
               deinem Gerät nicht mehr verloren, wenn ein Feld gerade leer ist, und die App warnt auch online, bevor du \
               sie mit ungespeicherten Änderungen schliesst.",
    },
    News {
        date: "2026-12-26",
        app: "Alle Apps",
        title: "Speichern ist noch sicherer",
        text: "Wechselst du gleich nach einer Änderung zu etwas anderem, wird sie trotzdem gesendet. Ändern zwei Geräte \
               gleichzeitig etwas, passt das Ergebnis immer zusammen. Und vor dem Abmelden siehst du, ob noch etwas nicht \
               gesendet ist.",
    },
    News {
        date: "2026-12-26",
        app: "Finanzen",
        title: "Sparquote mit 13. Monatslohn",
        text: "Wie viel Prozent des Nettolohns du sparst, rechnet jetzt mit dem Lohn des ganzen Jahres. Mit 13 oder 14 \
               Monatslöhnen ist der Wert deshalb etwas tiefer als vorher.",
    },
    News {
        date: "2026-12-26",
        app: "Kochen und Backen",
        title: "Knöpfe über dem Rezept",
        text: "«Bearbeiten» und «Auf die Einkaufsliste» stehen jetzt über Zutaten und Zubereitung. So findest du sie auch \
               bei langen Rezepten sofort. Das ✕ zum Schliessen bleibt beim Scrollen sichtbar.",
    },
    News {
        date: "2026-12-26",
        app: "Alle Apps",
        title: "Alte Änderungen überschreiben keine neuen mehr",
        text: "Öffnest du eine App auf einem Gerät, das länger zu war, konnte eine alte Änderung von dort eine neuere von \
               einem anderen Gerät überschreiben. Jetzt zählt immer die neuere.",
    },
    News {
        date: "2026-12-26",
        app: "Finanzen",
        title: "Notgroschen wächst mit der Inflation",
        text: "Unter «Plan» bei «Rechnung» kannst du anhaken, dass du den Notgroschen jedes Jahr auffüllst, damit er gleich \
               viel wert bleibt. Was der Zins nicht bringt, zählt als zusätzliches Sparen.",
    },
    News {
        date: "2026-12-26",
        app: "Finanzen",
        title: "«Nur sparen» zeigt ein Konto",
        text: "Bei «Nur sparen» liegt jetzt alles, was du frei angelegt hast, auf einem Konto mit dem Zins deines \
               Notgroschens. Die Säule 3a bleibt, bringt aber nur denselben Zins. Vorher rechnete die App für Anlagen \
               mit 0 %.",
    },
    News {
        date: "2026-12-26",
        app: "Kochen und Backen und Einkaufen",
        title: "Mit Konto immer online",
        text: "Den Schalter zwischen online und lokal gibt es nur noch in Budget und Finanzen. Kochen, Backen und Einkaufen \
               arbeiten angemeldet immer online. Dateien und heruntergeladene Kopien öffnest du dort auf der Startseite.",
    },
    News {
        date: "2026-12-26",
        app: "Finanzen",
        title: "Steuer beim Bezug der Säule 3a",
        text: "Beim Auszahlen der Säule 3a werden Steuern fällig. Die App zieht sie jetzt ab, dein Ergebnis kann deshalb etwas \
               tiefer sein. Unter «Plan» wählst du deinen Kanton und siehst, wie viel du sparst, wenn du über mehrere Jahre \
               beziehst.",
    },
    News {
        date: "2026-12-26",
        app: "Finanzen",
        title: "Früher in Pension, richtig gerechnet",
        text: "Hörst du vor 65 auf, zählt die AHV jetzt erst ab 65, und die geschätzte PK-Rente ist tiefer. Die Übersicht zeigt, \
               wie viel Vermögen du für die Jahre bis dahin brauchst. Dein Ergebnis kann deshalb tiefer sein als vorher.",
    },
    News {
        date: "2026-12-26",
        app: "Finanzen",
        title: "Deine Anlagen in jedem Szenario",
        text: "Die Anlagen stehen jetzt unter «Projektion» statt in der Übersicht. Dort siehst du auch für «Nur sparen», Bear \
               und Bull Case, wie viel jede Anlage bei der Pensionierung wert ist.",
    },
    News {
        date: "2026-12-26",
        app: "Finanzen",
        title: "Szenarien im Vergleich und Umschichten vor der Pensionierung",
        text: "In der Übersicht zeigen Balken, wie weit jedes Szenario deinen Bedarf deckt. Einzelereignisse wie einen \
               Börsencrash rechnest du jetzt auch im Bear und im Bull Case. Neu siehst du, was es kostet und bringt, vor der \
               Pensionierung einen Teil deiner Anlagen sicher anzulegen. Neue Pläne rechnen mit 1.5 % Inflation statt 2 %, \
               bestehende bleiben, wie sie sind.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Reihenfolge bleibt, kein Fehlalarm",
        text: "Verschiebst du Einträge, während ein anderes Gerät speichert, bleibt deine Reihenfolge jetzt erhalten. Und beim \
               Öffnen warnt die App nicht mehr zu Unrecht vor einer älteren Version.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Grössere Reiter, wischbare Diagramme, grosse Rezeptkarten",
        text: "Die Reiter unten sind grösser und haben Symbole. Im Budget wischst du zwischen Fluss und Torte. In Kochen und \
               Backen wechselst du neben der Suche zwischen kleinen und grossen Karten. App-Symbole und dein Profilbild sind beim Öffnen sofort da.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Die Reiter sind jetzt immer unten",
        text: "Auch am Computer wechselst du die Ansicht jetzt unten in der Mitte, wie am Telefon. Die Leiste ist nur so breit, \
               wie sie sein muss.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Oben rechts siehst du, wer angemeldet ist",
        text: "Dort steht dein Profilbild oder dein Anfangsbuchstabe. Tippst du darauf, kommst du zu deinem Konto. Im Menü \
               links führt das Home-Logo neben den anderen Apps zur Startseite aller Apps.",
    },
    News {
        date: "2026-12-25",
        app: "Budget und Einkaufen",
        title: "Einträge ziehen statt Pfeile tippen",
        text: "Kategorien und Positionen im Budget und die Abteilungen in Einkaufen verschiebst du jetzt, indem du sie an den \
               sechs Punkten ziehst, mit dem Finger oder der Maus. Mit der Tastatur gehen dort die Pfeiltasten.",
    },
    News {
        date: "2026-12-25",
        app: "Finanzen",
        title: "Jahr abschliessen ab dem 31. Dezember",
        text: "Am letzten Tag des Jahres schlägt dir Finanzen vor, das Jahr abzuschliessen: Du trägst die Stände vom 31.12. \
               ein, danach rechnet der Plan mit dem neuen Jahr weiter. Der Vorschlag bleibt stehen, bis du Zeit dafür hast.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Dein Profilbild",
        text: "Unter «Konto» kannst du ein Bild von dir wählen. Es steht dann neben deinem Namen in der \
               Liste, wer dabei ist. Sehen können es nur Leute, mit denen du etwas teilst. Ohne Bild steht dort dein \
               Anfangsbuchstabe.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "«Mehr» ist jetzt in den Einstellungen",
        text: "Leute einladen, umbenennen, Kopie herunterladen oder löschen findest du jetzt beim Zahnrad oben neben dem \
               Namen, zum Beispiel neben deinem Budget. Unten bleiben nur noch die Reiter mit deinem Inhalt.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Neue Zugänge laufen nicht mehr ab",
        text: "Wer neu einen Zugangslink bekommt, muss ihn nicht mehr erneuern. Hat dein Zugang noch ein Ablaufdatum, erinnert \
               dich die App wie bisher rechtzeitig.",
    },
    News {
        date: "2026-12-25",
        app: "Budget und Finanzen",
        title: "Kopieren",
        text: "Tippst du oben auf den Namen und dann auf «Hinzufügen …», kannst du dort ein Budget oder \
               einen Finanzplan kopieren, zum Beispiel fürs nächste Jahr oder um etwas auszuprobieren. Die Kopie gehört nur dir, auch wenn du das Original mit anderen teilst.",
    },
    News {
        date: "2026-12-25",
        app: "Finanzen",
        title: "Rendite: Jahre erst nach «Bearbeiten» ändern",
        text: "Die vergangenen Jahre unter «Rendite» stehen jetzt als Text da. Willst du eines ändern oder entfernen, tippst \
               du bei diesem Jahr auf «Bearbeiten». So verstellst du nichts aus Versehen.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Überall gleich gespeichert",
        text: "Mit Konto speichern jetzt alle Apps nach derselben Regel: 5 Sekunden nach einer Änderung. Solange du tippst, \
               warten sie, bis du das Feld verlässt. Wechselst du den Reiter, speichern sie sofort. Neu ist das vor allem \
               in Finanzen, wo es bisher 30 Sekunden dauerte.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Ruhige Titelleiste am Computer",
        text: "Hast du eine App auf dem Mac oder PC installiert, hat ihre Titelleiste jetzt die Farbe der Seite statt \
               einer kräftigen, die nicht dazu passte.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Nichts mehr zum Aufklappen",
        text: "Unter «Mehr» siehst du alles auf einen Blick, Erklärungen stehen hinter dem kleinen «i». In Kochen sind beim \
               Bearbeiten alle Felder direkt da, und zwischen kommenden und früheren Tagen wechselst du im Plan oben. In \
               Einkaufen stehen «Regelmässig» und «Immer im Haus» offen bei den Läden. In Finanzen öffnet ein Knopf unter \
               «Projektion» alle Zahlen in einem Fenster.",
    },
    News {
        date: "2026-12-25",
        app: "Finanzen",
        title: "Crash: Du wählst das Jahr",
        text: "Bei den Belastungsproben auf der Übersicht tippst du jetzt das Jahr an, in dem es passiert, und siehst sofort, \
               was es ausmacht. Fällt Krypto auf null, rechnet die App danach mit einem Welt-ETF weiter statt ohne Rendite.",
    },
    News {
        date: "2026-12-25",
        app: "Finanzen",
        title: "«Plan» ist übersichtlicher",
        text: "Unter «Plan» stehen die Anlagen jetzt zuoberst, und nur ihr Stand lässt sich direkt ändern. Alles andere, \
               auch deine Annahmen, siehst du als Text und änderst es mit «Bearbeiten».",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Ganz ohne Passwort",
        text: "Zum Anmelden genügt jetzt ein Tipp auf «Anmelden» und dein Passkey. Hast du dich dreimal damit angemeldet, \
               entfernt die App dein Passwort und zeigt dir deinen Wiederherstellungsschlüssel: Schreib ihn auf. Änderungen \
               am Konto bestätigst du auch mit dem Passkey, und neue Konten haben von Anfang an nur noch Passkeys.",
    },
    News {
        date: "2026-12-25",
        app: "Alle Apps",
        title: "Anmelden mit Passkey",
        text: "In den Einstellungen (oben rechts) kannst du jetzt Passkeys hinzufügen. Danach meldest du dich auf \
               einem neuen Gerät mit Face ID, Fingerabdruck oder PIN an, ohne Benutzername und Passwort.",
    },
    News {
        date: "2026-12-25",
        app: "Finanzen",
        title: "Einzahlungstag pro Anlage",
        text: "Unter «Plan» kannst du bei jeder Anlage, in die du sparst, den Tag im Monat eintragen, an dem deine Einzahlung \
               ankommt. Ab diesem Tag zählt sie im laufenden Monat als einbezahlt und nicht mehr als Gewinn.",
    },
    News {
        date: "2026-12-24",
        app: "Finanzen",
        title: "Crash früher oder später?",
        text: "Unter den Belastungsproben kannst du «Wenn es früher passiert» aufklappen: Du siehst, was ein Crash oder \
               wertloses Krypto in verschiedenen Jahren ausmacht, und wie es aussieht, wenn sich die Börse wieder erholt.",
    },
    News {
        date: "2026-12-24",
        app: "Finanzen",
        title: "Pensioniert: Wächst oder schrumpft dein Vermögen?",
        text: "Im Ruhestand trägst du jetzt AHV, Pensionskasse und deine Entnahme aus dem Vermögen ein: Zusammen lebst du \
               davon. Die App zeigt, ob dein Vermögen dabei wächst, gleich bleibt oder schrumpft, und wenn es schrumpft, \
               bis wann es reicht. Du wählst, ob die Entnahme mit der Inflation steigt oder gleich bleibt. Bestehende \
               Pläne werden übernommen.",
    },
    News {
        date: "2026-12-24",
        app: "Finanzen",
        title: "Und wenn Krypto wertlos wird?",
        text: "Die Belastungsproben stehen auf der Übersicht wieder offen da. Neu dabei, wenn du \
               Krypto hast: Was passiert, wenn es auf null fällt? Bei jeder Anlage siehst du jetzt direkt ihre Einstufung. \
               Bitcoin, BTC oder ETH erkennt die App am Namen, dadurch können sich deine Szenarien etwas ändern.",
    },
    News {
        date: "2026-12-24",
        app: "Finanzen",
        title: "Rendite auch für das laufende Jahr",
        text: "Unter «Rendite» siehst du jetzt auch, wie das laufende Jahr bisher läuft. Dafür brauchst du den Stand vom Ende \
               des letzten Jahres und aktuelle Stände unter «Plan». Der Rahmen ist grün, wenn du insgesamt im Plus bist, sonst rot.",
    },
    News {
        date: "2026-12-23",
        app: "Finanzen",
        title: "Was bringt das Anlegen?",
        text: "Neben Bear, Base und Bull gibt es jetzt «Nur sparen»: So viel hättest du, wenn du nichts anlegst und alles auf \
               dem Konto lässt. Du findest es bei den Szenarien und in den Diagrammen unter «Projektion».",
    },
    News {
        date: "2026-12-23",
        app: "Finanzen und Budget und Kochen",
        title: "Klarere Namen für die Reiter",
        text: "In Finanzen und Budget heisst «Eingaben» jetzt «Plan», in Kochen heisst «Einstellungen» jetzt «Vorgaben». \
               Der Inhalt ist derselbe. Einstellungen gibt es damit nur noch an einem Ort: bei deinem Konto.",
    },
    News {
        date: "2026-12-23",
        app: "Alle Apps",
        title: "Ein Menü oben links",
        text: "Das Symbol der App oben links öffnet jetzt ein Menü: Dort wechselst du zwischen deinen Listen und Plänen und \
               kommst zu deinem Konto und den Einstellungen. Auch die anderen Apps sind dort. Hast du eine App einzeln \
               installiert, bleibt sie für sich und zeigt nur, was zu ihr gehört.",
    },
    News {
        date: "2026-12-23",
        app: "Kochen und Backen",
        title: "Auf die Einkaufsliste, ohne die App zu wechseln",
        text: "«Auf die Einkaufsliste» trägt die Zutaten jetzt direkt ein. Du wählst in Kochen oder Backen, was fehlt und \
               auf welche Liste es soll, und kochst weiter.",
    },
    News {
        date: "2026-12-23",
        app: "Einkaufen",
        title: "Apotheke, Bäckerei, Migros: Läden auf der Liste",
        text: "Unter «Läden» legst du an, wo ihr einkauft. Beim Artikel wählst du unter «⋯» den Laden, und die Liste merkt ihn \
               sich: Pflaster stehen dann bei der Apotheke. Tippst du auf der Liste einen Laden an, siehst du nur, was es dort \
               zu holen gibt. Jeder Supermarkt hat seine eigene Reihenfolge der Abteilungen.",
    },
    News {
        date: "2026-12-23",
        app: "Einkaufen",
        title: "Die Liste denkt mit",
        text: "Was ihr regelmässig kauft, schlägt die Liste vor, wenn es wohl bald leer ist. Sie merkt es nach drei Einkäufen \
               selbst, oder du stellst beim Artikel unter «⋯» ein, wie oft.",
    },
    News {
        date: "2026-12-23",
        app: "Einkaufen",
        title: "Den Haushalt mit einem Tipp einladen",
        text: "Bist du in einer Liste noch allein, schlägt die App die Leute aus deinem Haushalt in Kochen vor.",
    },
    News {
        date: "2026-12-23",
        app: "Kochen und Backen",
        title: "Auch veröffentlichte Rezepte auf die Einkaufsliste",
        text: "«Auf die Einkaufsliste» steht jetzt auch bei den Rezepten, die andere veröffentlicht haben. Du musst sie \
               dafür nicht zuerst zu den Favoriten nehmen.",
    },
    News {
        date: "2026-12-23",
        app: "Kochen und Backen und Einkaufen",
        title: "Zutaten direkt auf die Einkaufsliste",
        text: "In Kochen schickst du mit einem Knopf alles Geplante auf die Einkaufsliste, in Kochen und Backen auch einzelne \
               Rezepte. Oder du holst dir in Einkaufen, was du brauchst. Vorher siehst du alle Zutaten zusammengezählt und \
               nimmst weg, was noch da ist.",
    },
    News {
        date: "2026-12-23",
        app: "Einkaufen",
        title: "Kommentare auf der Einkaufsliste",
        text: "Zu jedem Artikel kannst du etwas dazuschreiben, zum Beispiel «die grosse Packung». Tippe dafür auf «⋯» beim \
               Artikel.",
    },
    News {
        date: "2026-12-23",
        app: "Einkaufen",
        title: "Neue App: Einkaufen",
        text: "Schreib auf, was fehlt, zum Beispiel «2 l Milch, Brot». Die Liste ordnet alles nach Abteilung und zählt \
               gleiche Artikel zusammen. Im Laden hakst du ab, auch ohne Empfang. Unter «Mehr» lädst du die anderen ein.",
    },
    News {
        date: "2026-12-23",
        app: "Alle Apps",
        title: "Aufgeräumte Startseite",
        text: "Das Feld für einen neuen Zugangslink steht nicht mehr bei «Eingeladen werden». Es erscheint nur noch, wenn \
               du es wirklich brauchst. Und ein neues Budget heisst von selbst «Budget 2027», ein neuer Finanzplan wie \
               du; beides kannst du ändern.",
    },
    News {
        date: "2026-12-23",
        app: "Alle Apps",
        title: "Anmelden mit Passwort für alle",
        text: "Angemeldet wird jetzt überall mit Benutzername und Passwort. Ist dein Konto noch nicht umgestellt, fragt \
               dich die App beim Öffnen einmal nach deinem Passwort. Ist es zu leicht zu erraten, wählst du dort gleich \
               ein neues.",
    },
    News {
        date: "2026-12-23",
        app: "Alle Apps",
        title: "Ohne Konto einfach lokal",
        text: "Bist du nicht angemeldet, arbeitet jede App mit einer Datei auf deinem Gerät, ohne dass du etwas \
               umstellst. Oben steht, wie du dich anmeldest oder einen Zugang anfragst. Mit Konto schaltest du in den \
               neu geordneten Einstellungen jede App mit einem Schalter zwischen online und lokal um.",
    },
    News {
        date: "2026-12-23",
        app: "Kochen und Backen",
        title: "Übersichtliche Zubereitung",
        text: "Die Zubereitung zeigt jetzt Zwischentitel und Schritte. Schreib dafür «Teig:» auf eine eigene Zeile und \
               beginne Schritte mit «1.» und «2.». Bestehende Rezepte sehen von selbst so aus.",
    },
    News {
        date: "2026-12-23",
        app: "Alle Apps",
        title: "Einladen mit dem Benutzernamen",
        text: "Unter «Mehr» lädst du jemanden mit dem Benutzernamen ein, ohne Link. Die Einladung erscheint auf der \
               Startseite und in der App, und nur diese Person kann sie öffnen. Wer sichergehen will, vergleicht zwölf Emojis. Einladungslinks von früher gelten \
               nicht mehr; wer schon dabei ist, bleibt es.",
    },
    News {
        date: "2026-12-23",
        app: "Alle Apps",
        title: "Einzelne Leute entfernen",
        text: "Soll jemand nicht mehr dabei sein, entfernst du nur diese Person. Alle anderen bekommen den neuen \
               Schlüssel von selbst und müssen nichts tun.",
    },
    News {
        date: "2026-12-23",
        app: "Alle Apps",
        title: "Online oder lokal",
        text: "In den Einstellungen wählst du pro App, ob sie online arbeitet oder lokal mit einer Datei auf deinem \
               Gerät. Der Start der App zeigt nur noch das Gewählte. Ohne eigene Wahl ist es online; arbeitest du mit \
               einer Datei, stell die App auf «Lokal».",
    },
    News {
        date: "2026-12-23",
        app: "Alle Apps",
        title: "Nichts bleibt verwaist zurück",
        text: "Bist du allein in einem Haushalt, Budget, Plan oder Rezeptbuch, lässt es sich unter «Mehr» nur noch \
               löschen, nicht mehr verlassen. Sind andere dabei, trägt dich «Verlassen» aus der Liste aus, und sie \
               sehen, wer noch dabei ist.",
    },
    News {
        date: "2026-12-23",
        app: "Kochen und Backen",
        title: "Rezepte sind schneller da",
        text: "Die Apps zeigen sofort, was schon auf dem Gerät ist, und holen nur noch neue und geänderte Rezepte. \
               Fotos kommen schneller, auch bei den Favoriten. Ohne Verbindung bleibt die letzte Liste stehen.",
    },
    News {
        date: "2026-12-23",
        app: "Finanzen",
        title: "Projektion aufgeräumt",
        text: "Bear, Base und Bull wählst du unter «Projektion» jetzt einmal oben für alle Diagramme. «Weg zum Ziel» \
               beschriftet auch auf dem Handy ein Viertel, die Hälfte und drei Viertel der Zeit; die Liste darunter \
               erscheint nur noch, wenn im Diagramm der Platz fehlt.",
    },
    News {
        date: "2026-12-23",
        app: "Budget",
        title: "Budget pro Monat oder pro Jahr",
        text: "In der Übersicht wechselst du jetzt zwischen «Pro Monat» und «Pro Jahr». Das Jahr zeigt auch Löhne, \
               die du schon reserviert hast, zum Beispiel den 13. für die Steuern.",
    },
    News {
        date: "2026-12-23",
        app: "Budget",
        title: "13. oder 14. Monatslohn schon reserviert?",
        text: "Der Assistent für neue Budgets fragt jetzt für den 13. und den 14. Monatslohn einzeln, ob er schon für \
               etwas reserviert ist. Dann zählt er nicht zu deinem monatlichen Einkommen. In einem bestehenden \
               Budget trägst du ihn unter «Plan» bei «Reservierte Löhne» ein.",
    },
    News {
        date: "2026-12-23",
        app: "Budget",
        title: "Umschalter beim Diagramm",
        text: "«Fluss» und «Torte» wechseln jetzt so fliessend wie die Reiter oben. Und in den Einstellungen ist \
               «Auf diesem Gerät abmelden» wieder als Knopf zu erkennen.",
    },
    News {
        date: "2026-12-22",
        app: "Finanzen",
        title: "Weg zum Ziel in Vierteln",
        text: "Unter «Projektion» zeigt «Weg zum Ziel» jetzt neben der Halbzeit auch, wie viel vom Ziel du nach \
               einem Viertel und nach drei Vierteln der Zeit bis zur Pensionierung erreichst, wenn du dann mit \
               Einzahlen aufhörst. Die Zeile «80 % geschafft» gibt es nicht mehr.",
    },
    News {
        date: "2026-12-22",
        app: "Alle Apps",
        title: "Anmelden ohne Link, besser geschützt",
        text: "Die Datei für die Anmeldung ohne Link hat jetzt einen Namen, den die App aus Benutzername und Passwort \
               errechnet. Ohne dein Passwort findet sie niemand, und Raten geht nur noch Versuch für Versuch über \
               die Website. Hast du «Anmelden ohne Link» schon gestern eingerichtet, fragt dich \
               die App einmal nach deinem Passwort. Wie die Apps deine Daten schützen, steht neu unter «Über die Apps» bei \
               «Sicherheit im Detail».",
    },
    News {
        date: "2026-12-22",
        app: "Alle Apps",
        title: "Anmelden ohne Link",
        text: "Auf einem neuen Gerät genügen jetzt Benutzername und Passwort: Tippe oben rechts auf «Anmelden», \
               einen Zugangslink brauchst du dafür nicht mehr. Weil das mit dem Passwort allein geht, muss es \
               schwer zu erraten sein. Ist deines zu schwach, \
               wähl in den Einstellungen zuerst ein neues. Am einfachsten lässt du deinen Passwortmanager eines \
               erzeugen. Den Zugangslink brauchst du nur noch beim ersten Mal und wenn er abgelaufen ist.",
    },
    News {
        date: "2026-12-21",
        app: "Alle Apps",
        title: "Sanfte Übergänge",
        text: "Wechselst du den Reiter, gleitet die Markierung zum neuen, und der Inhalt blendet sanft ein. Zugeklappte \
               Bereiche wie «Erweitert» gleiten auf und zu, im Assistenten kommt jeder Schritt von der Seite, und der \
               Favoriten-Stern ploppt beim Antippen kurz auf. Hast du in den Einstellungen deines Geräts «Bewegung \
               reduzieren» eingeschaltet, bleibt alles ruhig. Oben steht der Name deines Bereichs jetzt ganz, der \
               Pfeil direkt daneben.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Renten vorsichtiger geschätzt",
        text: "Hast du AHV- oder PK-Rente nicht eingetragen, rechnet die App jetzt standardmässig mit Lücken: Die \
               Schätzung ist 15 % tiefer als eine volle Rente. Deine Vorsorgelücke kann darum etwas grösser ausfallen. \
               Die Renten-Felder und das Kästchen für Lücken stehen unter «Plan» bei «Erweitert». Entnahmerate, Inflation und nötige Rente darfst du leer \
               lassen, dann gilt der übliche Wert. Der Assistent fragt nach alldem nicht mehr.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Szenarien in allen Diagrammen",
        text: "Unter «Projektion» zeigen jetzt auch «Zuwachs pro Jahr» und «Weg zum Ziel» Bear, Base und Bull. \
               Wische zur Seite oder tippe auf ein Szenario: Alle Diagramme zeigen dann dasselbe. Im «Weg zum \
               Ziel» sind die Halbzeit und die Hälfte des Ziels markiert.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Rendite ohne Wischen",
        text: "Auf dem Handy hat unter «Rendite» jetzt jedes Jahr einen eigenen Block: zuoberst das Total, darunter \
               jede Anlage mit Rendite und Gewinn. Das neuste Jahr steht oben.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Wann hast du die erste Million?",
        text: "Die Vermögensentwicklung steht jetzt unter «Projektion». Sie markiert, in welchem Jahr du nach Plan \
               100'000, 250'000, 500'000, eine Million und mehr erreichst, und zeigt beim Antippen das Total in \
               heutiger Kaufkraft.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Anlagen auf einen Blick",
        text: "In der Übersicht zeigen farbige Balken, wie sich dein Vermögen auf die Anlagen verteilt, heute und bei \
               der Pensionierung. Darunter hat jede Anlage eine Zeile, die auf dem Handy ohne Wischen Platz hat.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Notgroschen bleibt auch im Alter",
        text: "Notgroschen und andere Liquidität zählen nicht mehr zum Vermögen, das deine Rente zahlt: Ein Polster \
               brauchst du auch dann. Hattest du sie eingerechnet, fällt die geschätzte Rente jetzt etwas tiefer aus.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Projektion mit Diagrammen",
        text: "Unter «Projektion» siehst du, wie viel vom Zuwachs du selbst sparst und wie viel die Rendite bringt. Eine \
               Kurve zeigt, wie viel vom Ziel du jedes Jahr erreicht hast, wie viel es nach der Hälfte der \
               Zeit ist und ab wann 80 %. Ganz unten öffnest du mit «Alle Zahlen» die Tabelle: Sparen und Rendite \
               stehen dort in Franken, ein Verlust in Rot.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Notgroschen fest dabei",
        text: "Der Notgroschen gehört jetzt zu jedem Plan und steht bei den Anlagen zuoberst. Hast du keinen, lass den \
               Stand auf 0. Führst du ihn schon unter einem anderen Namen, trag den Betrag hier ein und entferne die \
               andere Anlage, sonst zählt er doppelt.",
    },
    News {
        date: "2026-12-21",
        app: "Alle Apps",
        title: "«Mehr» aufgeräumt",
        text: "In allen Apps steht unter «Mehr» zuoberst, wer dabei ist, mit dem Einladungslink. Was du selten \
               brauchst, ist zugeklappt: Tippe auf eine Zeile, zum Beispiel «Name» oder «Entfernen oder löschen».",
    },
    News {
        date: "2026-12-21",
        app: "Budget",
        title: "Weniger Text, klarere Beträge",
        text: "Erklärungen öffnest du mit dem kleinen «i». Beträge darfst du auch mit Trennzeichen eintippen, zum \
               Beispiel 6'500. Stimmt eine Eingabe nicht, steht in Worten, wo. Der Assistent nennt das Maximum für die \
               Säule 3a.",
    },
    News {
        date: "2026-12-21",
        app: "Kochen und Backen",
        title: "Weniger Text",
        text: "Auch hier öffnest du Erklärungen mit dem kleinen «i». Beim Bearbeiten eines Gerichts steht in Kochen \
               unter «Erweitert», was du selten brauchst: Kategorie, zuletzt gekocht und zu welcher Mahlzeit es passt.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Heute und Pensionierung nebeneinander",
        text: "In der Übersicht siehst du dein Vermögen heute neben dem bei der Pensionierung und deinen Lohn neben der \
               Rente. Beim Lohn steht, ob du 12, 13 oder 14 Monatslöhne hast. Die Sparrate steht pro Monat \
               und pro Jahr.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Weniger Text, weniger Felder",
        text: "Erklärungen öffnest du jetzt mit dem kleinen «i», und was du selten brauchst, steht unter «Erweitert». \
               Das 3a-Maximum kennt die App selbst: 7'258 für 2026 und 7'373 für 2027. Ab 2027 schätzt sie auch die \
               AHV mit den neuen Renten.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Selbständig ohne Pensionskasse",
        text: "Kreuz es beim Einkommen an: Dann gilt für die Säule 3a das höhere Maximum, 20 % deines Einkommens bis \
               36'288 für 2026 und 36'864 für 2027. Eine PK-Rente schätzt die App dann nicht mehr.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Pensionierung mit 65 angenommen",
        text: "Das Geburtsjahr genügt: Die App nimmt an, dass du mit 65 in Pension gehst. Ein anderes Jahr trägst du \
               unter «Plan» bei «Erweitert» ein. Dein bisheriges Pensionierungsjahr bleibt, wie es ist.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Historie bei der Rendite",
        text: "Die Werte vergangener Jahre und «Jahr abschliessen» findest du jetzt unter «Rendite». Das aktuelle Jahr \
               musst du nicht mehr eingeben, und die Speicherleiste braucht auf dem Handy weniger Platz.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Renten vorsichtiger schätzen",
        text: "Hast du ein paar Beitragslücken oder bis vor Kurzem deutlich weniger verdient? Kreuz es bei den Renten \
               an, dann schätzt die App AHV und Pensionskasse tiefer.",
    },
    News {
        date: "2026-12-21",
        app: "Home",
        title: "Zugang anfragen",
        text: "Wer noch keinen Zugang hat, fragt ihn jetzt auf der Startseite unter «Anmelden» an. Zeig die Apps also \
               ruhig weiter.",
    },
    News {
        date: "2026-12-21",
        app: "Home",
        title: "Alles über die Apps auf einer Seite",
        text: "Unter «Über die Apps» auf der Startseite steht jetzt ausführlich, was die Apps können, wie du sie \
               installierst, wo deine Daten liegen und wie du mit anderen teilst.",
    },
    News {
        date: "2026-12-21",
        app: "Home",
        title: "Neuigkeiten zum Nachlesen",
        text: "Hier steht ab jetzt, was in den Apps neu ist. Auf der Startseite siehst du, wenn etwas dazugekommen ist.",
    },
    News {
        date: "2026-12-21",
        app: "Home",
        title: "Feedback geben",
        text: "Unter «Feedback» auf der Startseite meldest du Fehler, gibst Anregungen oder wünschst dir neue \
               Funktionen und Apps. Alle mit einem Konto sehen die Tickets und können kommentieren. Meldest du etwas \
               privat, sehen es nur die Admins und du.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Szenarien: Bear, Base und Bull Case",
        text: "Neben deinem Plan siehst du, was bei tieferen und bei höheren Renditen herauskommt; die \
               Vermögensentwicklung wischst du von Fall zu Fall. Darunter zeigen Belastungsproben, was eine höhere \
               Inflation oder ein Börsencrash ausmachen würde.",
    },
    News {
        date: "2026-12-21",
        app: "Finanzen",
        title: "Für Pensionierte",
        text: "Der Finanzplan gilt jetzt auch im Ruhestand: Er zeigt, bis wann das Geld reicht und wie viel du pro \
               Monat höchstens ausgeben kannst. Ist dein Pensionierungsjahr erreicht, bietet die App das Umstellen an.",
    },
    News {
        date: "2026-12-21",
        app: "Kochen und Backen",
        title: "Favoriten mit eigenem Reiter",
        text: "Mit dem Stern kommt ein Rezept zu deinen Favoriten, auch ein veröffentlichtes von anderen. Es bleibt \
               mit dem Original verbunden, Verbesserungen kommen also bei dir an. Kochen plant Favoriten wie deine \
               eigenen Gerichte ein.",
    },
    News {
        date: "2026-12-21",
        app: "Kochen und Backen",
        title: "Fotos statt Abtippen",
        text: "Zutaten und Zubereitung kannst du auch fotografieren, zum Beispiel eine Buchseite: je bis zu 10 Fotos, \
               die sich im Vollbild vergrössern lassen.",
    },
    News {
        date: "2026-12-21",
        app: "Kochen und Backen",
        title: "Kategorien überall",
        text: "Kochen ordnet Gerichte jetzt automatisch nach Name und Stichworten in Kategorien ein. In Backen haben \
               auch veröffentlichte Rezepte ihre Kategorie. Eigene und veröffentlichte Rezepte filterst du gleich.",
    },
    News {
        date: "2026-12-21",
        app: "Alle Apps",
        title: "Neue Versionen kommen von selbst",
        text: "Beim Öffnen laden die Apps eine neue Version selbst. Bist du schon am Arbeiten, fragt ein Hinweis zuerst.",
    },
    News {
        date: "2026-12-20",
        app: "Alle Apps",
        title: "Rückgängig und Wiederholen",
        text: "Zwei Pfeile oben neben der Speicher-Anzeige nehmen Änderungen zurück oder stellen sie wieder her. Am \
               Computer geht es auch mit Cmd+Z oder Ctrl+Z.",
    },
    News {
        date: "2026-12-20",
        app: "Finanzen",
        title: "PK-Rente in heutiger Kaufkraft",
        text: "Der Betrag vom PK-Ausweis gilt für das Jahr deiner Pensionierung. Die App rechnet ihn jetzt mit der \
               Inflation auf heute um. Die Vorsorgelücke kann dadurch grösser ausfallen als vorher, stimmt aber besser.",
    },
    News {
        date: "2026-12-19",
        app: "Backen",
        title: "Neue App: Backen",
        text: "Eine Sammlung für Backrezepte mit Foto, Kategorien und Notizen, für dich allein oder als gemeinsames \
               Rezeptbuch. Rezepte kannst du veröffentlichen und die der anderen nutzen.",
    },
    News {
        date: "2026-12-19",
        app: "Finanzen",
        title: "AHV und Pensionskasse getrennt",
        text: "AHV und PK sind zwei eigene Beträge, die 13. AHV-Rente ist eingerechnet. Kennst du sie nicht, schätzt \
               die App sie aus deinem Lohn.",
    },
    News {
        date: "2026-12-19",
        app: "Finanzen",
        title: "Jahr abschliessen",
        text: "Zum Jahreswechsel fragt die App pro Anlage nach Stand und Einzahlungen und führt den Plan damit ins \
               neue Jahr.",
    },
    News {
        date: "2026-12-19",
        app: "Finanzen",
        title: "Zuoberst, ob die Vorsorge reicht",
        text: "Die Übersicht beginnt mit der Vorsorgelücke: wie viel im Alter pro Monat fehlt oder übrig bleibt und was du \
               tun kannst, um eine Lücke zu schliessen.",
    },
    News {
        date: "2026-12-19",
        app: "Budget",
        title: "Zuoberst, ob dein Budget aufgeht",
        text: "Die Übersicht beginnt damit, wie viel noch frei ist oder wie viel fehlt, und zeigt die grössten \
               Kategorien.",
    },
    News {
        date: "2026-12-19",
        app: "Alle Apps",
        title: "Teilen ohne Passphrase",
        text: "Neue Bereiche brauchen keine Passphrase mehr: Du teilst sie mit einem Einladungslink. Schick ihn nur \
               über einen verschlüsselten Messenger, denn er enthält den Schlüssel.",
    },
    News {
        date: "2026-12-19",
        app: "Alle Apps",
        title: "Jemanden wieder ausschliessen",
        text: "Soll jemand nicht mehr dabei sein, erneuerst du unter «Mehr» den Schlüssel. Danach kommen alle anderen erst \
               mit einem neuen Einladungslink von dir wieder hinein.",
    },
    News {
        date: "2026-12-19",
        app: "Home",
        title: "Passwort vergessen? Kein Problem mehr",
        text: "Dein Konto hat einen Wiederherstellungsschlüssel. Zeig ihn in den Einstellungen (oben rechts) \
               an und schreib ihn auf. Dort änderst du auch Passwort und Benutzernamen.",
    },
    News {
        date: "2026-12-18",
        app: "Alle Apps",
        title: "Auch ohne Internet",
        text: "Einmal geöffnete Apps starten auch ohne Verbindung. Änderungen werden gesendet, sobald du wieder online \
               bist.",
    },
    News {
        date: "2026-12-18",
        app: "Alle Apps",
        title: "Ein Konto für alles",
        text: "Mit Benutzername und Passwort hast du auf jedem Gerät alle deine Bereiche in allen Apps.",
    },
    News {
        date: "2026-12-18",
        app: "Alle Apps",
        title: "Gleichzeitig bearbeiten",
        text: "Ändert ihr gleichzeitig etwas, führt die App es zusammen, statt dass jemand den anderen überschreibt.",
    },
    News {
        date: "2026-12-17",
        app: "Kochen",
        title: "Rezepte veröffentlichen",
        text: "Mit «Veröffentlichen» teilst du ein Rezept mit allen, die Kochen benutzen. Ändern kann es nur \
               dein Haushalt.",
    },
];
