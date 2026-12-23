//! Common articles and the department they are in. Only a start: what somebody
//! moves to another department is remembered in the list and counts first.

use std::collections::HashMap;
use std::sync::OnceLock;

/// Per department the articles, separated by commas; other spellings of the
/// same article (mostly singular and plural) after a `|`.
const ARTICLES: &[(&str, &str)] = &[
    (
        "produce",
        "Äpfel|Apfel, Ananas, Aprikosen|Aprikose, Auberginen|Aubergine, Avocados|Avocado, Bananen|Banane, Basilikum, \
         Beeren, Birnen|Birne, Blumenkohl, Bohnen, Brokkoli|Broccoli, Champignons|Champignon, Chicorée, Chili, \
         Clementinen|Clementine, Datteln, Dill, Erdbeeren|Erdbeere, Fenchel, Frühlingszwiebeln|Frühlingszwiebel, \
         Granatapfel, Grapefruit, Gurken|Gurke, Heidelbeeren, Himbeeren, Ingwer, Kabis, Karotten|Karotte, \
         Kartoffeln|Kartoffel, Kirschen, Kiwis|Kiwi, Knoblauch, Kohlrabi, Koriander, Kräuter, Kürbis, Lauch, Limetten|Limette, \
         Mandarinen|Mandarine, Mango|Mangos, Melone|Melonen, Minze, Nektarinen, Nüsslisalat, Orangen|Orange, Pastinaken, Peperoni|Peperonis, \
         Petersilie, Pfirsiche|Pfirsich, Pflaumen, Pilze, Radieschen, Randen, Rhabarber, Rosenkohl, Rosmarin, Rotkohl, Rucola, Rüebli, \
         Salat|Salate, Salbei, Schalotten|Schalotte, Schnittlauch, Sellerie, Spargeln|Spargel, Spinat, Süsskartoffeln|Süsskartoffel, \
         Thymian, Tofu, Tomaten|Tomate, Trauben, Wirz, Zitronen|Zitrone, Zucchetti|Zucchini, Zwetschgen, Zwiebeln|Zwiebel",
    ),
    (
        "bread",
        "Baguette|Baguettes, Brezeln, Brot|Brote, Brötli|Brötchen, Croissants|Croissant, Fladenbrot, Gipfeli, Knäckebrot, Pitabrot, Semmeli, Toastbrot|Toast, \
         Tortillas|Tortilla, Weggli, Wraps, Zopf",
    ),
    (
        "dairy",
        "Appenzeller, Blätterteig, Butter, Camembert, Cottage Cheese, Crème fraîche, Eier|Ei, Emmentaler, Feta, Frischkäse, Gruyère, \
         Hafermilch, Halbrahm, Joghurt|Joghurts|Jogurt, Käse, Kefir, Kuchenteig, Margarine, Mascarpone, Milch, Mozzarella, Parmesan, Pizzateig, Quark, Raclettekäse, Rahm|Sahne, \
         Reibkäse, Ricotta, Sauerrahm, Schmand, Skyr, Sojamilch",
    ),
    (
        "meat",
        "Aufschnitt, Bratwurst|Bratwürste, Cervelat|Cervelats, Crevetten, Fisch, Fleisch, Forelle, Hackfleisch, Lachs, Lammfleisch, Pouletbrust, Poulet, Rindfleisch, \
         Salami, Schinken, Schweinefleisch, Speck, Trutenfleisch, Wienerli, Wurst|Würste",
    ),
    (
        "pantry",
        "Apfelmus, Backpulver, Bouillon, Chips, Cornflakes, Couscous, Currypulver|Curry, Essig, Gehackte Tomaten|Tomaten gehackt, Gewürze, \
         Griess, Guetzli, Haferflocken, Hefe, Honig, Kaffeebohnen|Kaffee, Kakao, Kapern, Ketchup, Kichererbsen, Kokosmilch, Konfitüre, Kräutertee, \
         Lasagneblätter, Linsen, Mais, Maizena, Mandeln, Mayonnaise|Mayo, Mehl, Müesli|Müsli, Nudeln, Nüsse, Oliven, Olivenöl, Öl, Paniermehl, Paprikapulver, Pasta|Teigwaren, \
         Pastasauce, Pelati, Penne, Pesto, Pfeffer, Pinienkerne, Polenta, Popcorn, Puderzucker, Quinoa, Rapsöl, Reis, Risottoreis, Rosinen, Salz, Salzstängeli, Sardellen, Schokolade|Schoggi, \
         Senf, Sojasauce, Sonnenblumenöl, Spaghetti, Tee, Thon|Thunfisch, Tomatenpüree|Tomatenmark, Tomatensauce, Vanillezucker, Walnüsse, Zimt, Zucker, Zwieback",
    ),
    (
        "frozen",
        "Eis|Glace, Fischstäbli|Fischstäbchen, Pommes frites|Pommes, Tiefkühlgemüse, Tiefkühlpizza, Tiefkühlspinat, Tiefkühlbeeren, Tiefkühlerbsen|Erbsen",
    ),
    (
        "drinks",
        "Apfelsaft, Bier, Cola, Eistee, Energydrink, Limonade, Mineralwasser|Mineral, Orangensaft, Prosecco, Rotwein, Rivella, Saft, Sirup, Süssmost, Wasser, Wein, Weisswein",
    ),
    (
        "household",
        "Abfallsäcke|Abfallsack, Abwaschmittel, Alufolie, Backpapier, Batterien, Deo, Duschgel, Entkalker, Frischhaltefolie, Geschirrspültabs|Spülmaschinentabs, Glühbirne|Glühbirnen, Handseife, \
         Haushaltspapier, Katzenfutter, Katzenstreu, Hundefutter, Kerzen, Putzmittel, Rasierklingen, Seife, Servietten, Shampoo, Schwämme, Taschentücher, Tampons, Binden, WC-Papier|Toilettenpapier, WC-Reiniger, \
         Waschmittel, Weichspüler, Windeln, Zahnbürste|Zahnbürsten, Zahnpasta, Zahnseide",
    ),
];

/// In every kitchen, unless somebody says otherwise. Water comes from the tap.
pub const STAPLES: [&str; 6] = ["Salz", "Pfeffer", "Öl", "Olivenöl", "Rapsöl", "Wasser"];

struct Entry {
    name: &'static str,
    department: &'static str,
}

struct Catalog {
    entries: Vec<Entry>,
    /// Every spelling in lower case, with its position in `entries`.
    spellings: HashMap<String, usize>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut catalog = Catalog { entries: vec![], spellings: HashMap::new() };
        for (department, articles) in ARTICLES {
            for article in articles.split(',') {
                let index = catalog.entries.len();
                let mut spellings = article.trim().split('|');
                let name = spellings.next().unwrap_or_default();
                for spelling in std::iter::once(name).chain(spellings) {
                    catalog.spellings.insert(spelling.to_lowercase(), index);
                }
                catalog.entries.push(Entry { name, department });
            }
        }
        catalog
    })
}

fn clean(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// What makes two names the same article: case and white space do not matter,
/// and neither do the spellings of the catalog («Zwiebel», «Zwiebeln»).
pub fn article_key(name: &str) -> String {
    let name = clean(name);
    match catalog().spellings.get(&name) {
        Some(index) => catalog().entries[*index].name.to_lowercase(),
        None => name,
    }
}

/// Whether the catalog has exactly this name, in any of its spellings.
pub fn is_known(name: &str) -> bool {
    catalog().spellings.contains_key(&clean(name))
}

/// The names of all known articles.
pub fn names() -> impl Iterator<Item = &'static str> {
    catalog().entries.iter().map(|e| e.name)
}

/// The department of an article: known as such, by one of its words («Bio Milch»),
/// or by the end of a compound («Vollkornbrot», «Himbeerjoghurt»).
pub fn department_of(name: &str) -> Option<&'static str> {
    let catalog = catalog();
    let by_spelling = |text: &str| catalog.spellings.get(text).map(|i| catalog.entries[*i].department);
    let name = clean(name);
    if let Some(department) = by_spelling(&name) {
        return Some(department);
    }
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
    if let Some(department) = words.iter().rev().find_map(|w| by_spelling(w)) {
        return Some(department);
    }
    words.iter().rev().find_map(|word| {
        catalog
            .spellings
            .iter()
            // Shorter ends say little: «Reis» is in «Preis».
            .filter(|(spelling, _)| spelling.chars().count() >= 4 || matches!(spelling.as_str(), "öl" | "tee"))
            .filter(|(spelling, _)| word.ends_with(spelling.as_str()))
            .max_by_key(|(spelling, _)| spelling.len())
            .map(|(_, index)| catalog.entries[*index].department)
    })
}
