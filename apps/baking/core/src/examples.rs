//! A few example recipes, offered for a new book in a file.

use crate::model::{Category, Recipe, RecipeBook};

#[allow(clippy::too_many_arguments)]
fn example(
    id: usize,
    name: &str,
    category: Category,
    tags: &[&str],
    yields: &str,
    oven: &str,
    ingredients: &str,
    recipe: &str,
) -> Recipe {
    Recipe {
        id: format!("recipe-{id}"),
        name: name.into(),
        category,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        yields: yields.into(),
        oven: oven.into(),
        ingredients: ingredients.into(),
        recipe: recipe.into(),
        note: String::new(),
        photo_id: None,
        ingredient_photos: vec![],
        recipe_photos: vec![],
        favorite: false,
        dropped: false,
        last_baked: None,
        source: None,
        published: None,
    }
}

pub fn create_example_book() -> RecipeBook {
    RecipeBook {
        recipes: vec![
            example(
                1,
                "Butterzopf",
                Category::Bread,
                &["Sonntag"],
                "1 Zopf",
                "200 °C Ober-/Unterhitze, 35–40 Min.",
                "500 g Zopfmehl\n1½ TL Salz\n1 TL Zucker\n60 g Butter, weich\n20 g Hefe\n3 dl Milch, lauwarm\n1 Ei zum Bestreichen",
                "1. Mehl, Salz und Zucker mischen, Butter dazugeben.\n2. Hefe in der Milch auflösen, dazugiessen und \
                 etwa 10 Minuten zu einem glatten Teig kneten.\n3. Zugedeckt bei Raumtemperatur ums Doppelte \
                 aufgehen lassen (ca. 1½ Std.).\n4. In zwei Stränge teilen, flechten, mit Ei bestreichen.\n5. \
                 Nochmals 30 Minuten ruhen lassen, mit Ei bestreichen und backen.",
            ),
            example(
                2,
                "Rüeblitorte",
                Category::Torte,
                &["Geburtstag"],
                "Springform Ø 24 cm",
                "180 °C Umluft, 45–50 Min.",
                "5 Eier\n250 g Zucker\n1 Zitrone, abgeriebene Schale\n300 g Rüebli, fein gerieben\n300 g gemahlene \
                 Mandeln\n80 g Mehl\n1 TL Backpulver\n\nGlasur:\n200 g Puderzucker\n2–3 EL Zitronensaft",
                "1. Eigelb, Zucker und Zitronenschale schaumig rühren.\n2. Rüebli, Mandeln, Mehl und Backpulver \
                 daruntermischen.\n3. Eiweiss steif schlagen und sorgfältig unterziehen.\n4. In die vorbereitete \
                 Form füllen und backen. Auskühlen lassen.\n5. Puderzucker mit Zitronensaft verrühren und die Torte \
                 glasieren.",
            ),
            example(
                3,
                "Mailänderli",
                Category::Cookies,
                &["Weihnachten"],
                "ca. 60 Stück",
                "200 °C Ober-/Unterhitze, 8–10 Min.",
                "250 g Butter, weich\n225 g Zucker\n1 Prise Salz\n3 Eier\n1 Zitrone, abgeriebene Schale\n500 g Mehl\n1 \
                 Eigelb zum Bestreichen",
                "1. Butter, Zucker und Salz rühren, bis die Masse hell ist.\n2. Eier und Zitronenschale \
                 dazugeben, Mehl daruntermischen.\n3. Teig mindestens 2 Stunden kühl stellen.\n4. 7 mm dick \
                 auswallen, ausstechen, mit Eigelb bestreichen und backen.",
            ),
            example(
                4,
                "Apfelwähe",
                Category::Cake,
                &["Herbst"],
                "Wähenblech Ø 28 cm",
                "220 °C Ober-/Unterhitze, 30–35 Min.",
                "1 Kuchenteig, rund ausgewallt\n2 EL gemahlene Haselnüsse\n4 Äpfel\n\nGuss:\n2 Eier\n1 dl Rahm\n1 dl \
                 Milch\n3 EL Zucker\n1 TL Vanillezucker",
                "1. Blech mit dem Teig auslegen, Boden mit einer Gabel einstechen, Nüsse darauf streuen.\n2. Äpfel \
                 in Schnitze schneiden und dicht darauf legen.\n3. Zutaten für den Guss verrühren.\n4. 10 Minuten \
                 backen, dann den Guss darüber giessen und fertig backen.",
            ),
        ],
    }
}
