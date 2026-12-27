//! A few example recipes, offered for a new book in a file.

use spaces_core::lang::tr;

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
                tr("Butterzopf", "Butter plait (Zopf)"),
                Category::Bread,
                &[tr("Sonntag", "Sunday")],
                tr("1 Zopf", "1 loaf"),
                tr("200 °C Ober-/Unterhitze, 35–40 Min.", "200 °C top and bottom heat, 35–40 min"),
                tr(
                    "500 g Zopfmehl\n1½ TL Salz\n1 TL Zucker\n60 g Butter, weich\n20 g Hefe\n3 dl Milch, lauwarm\n1 Ei zum Bestreichen",
                    "500 g white flour (Zopfmehl)\n1½ tsp salt\n1 tsp sugar\n60 g butter, soft\n20 g yeast\n3 dl milk, lukewarm\n1 egg for brushing",
                ),
                tr(
                    "1. Mehl, Salz und Zucker mischen, Butter dazugeben.\n2. Hefe in der Milch auflösen, dazugiessen und \
                 etwa 10 Minuten zu einem glatten Teig kneten.\n3. Zugedeckt bei Raumtemperatur ums Doppelte \
                 aufgehen lassen (ca. 1½ Std.).\n4. In zwei Stränge teilen, flechten, mit Ei bestreichen.\n5. \
                 Nochmals 30 Minuten ruhen lassen, mit Ei bestreichen und backen.",
                    "1. Mix the flour, salt and sugar, add the butter.\n2. Dissolve the yeast in the milk, pour it in and knead for about 10 minutes to a smooth dough.\n3. Cover and let it rise at room temperature until doubled (about 1½ hours).\n4. Divide into two strands, plait them, brush with egg.\n5. Let it rest for another 30 minutes, brush with egg again and bake.",
                ),
            ),
            example(
                2,
                tr("Rüeblitorte", "Carrot cake (Rüeblitorte)"),
                Category::Torte,
                &[tr("Geburtstag", "birthday")],
                tr("Springform Ø 24 cm", "Springform tin Ø 24 cm"),
                tr("180 °C Umluft, 45–50 Min.", "180 °C fan, 45–50 min"),
                tr(
                    "5 Eier\n250 g Zucker\n1 Zitrone, abgeriebene Schale\n300 g Rüebli, fein gerieben\n300 g gemahlene \
                 Mandeln\n80 g Mehl\n1 TL Backpulver\n\nGlasur:\n200 g Puderzucker\n2–3 EL Zitronensaft",
                    "5 eggs\n250 g sugar\n1 lemon, grated zest\n300 g carrots, finely grated\n300 g ground almonds\n80 g flour\n1 tsp baking powder\n\nIcing:\n200 g icing sugar\n2–3 tbsp lemon juice",
                ),
                tr(
                    "1. Eigelb, Zucker und Zitronenschale schaumig rühren.\n2. Rüebli, Mandeln, Mehl und Backpulver \
                 daruntermischen.\n3. Eiweiss steif schlagen und sorgfältig unterziehen.\n4. In die vorbereitete \
                 Form füllen und backen. Auskühlen lassen.\n5. Puderzucker mit Zitronensaft verrühren und die Torte \
                 glasieren.",
                    "1. Beat the egg yolks, sugar and lemon zest until foamy.\n2. Mix in the carrots, almonds, flour and baking powder.\n3. Beat the egg whites until stiff and fold them in carefully.\n4. Fill into the prepared tin and bake. Let it cool.\n5. Stir the icing sugar with the lemon juice and ice the cake.",
                ),
            ),
            example(
                3,
                tr("Mailänderli", "Mailänderli (butter biscuits)"),
                Category::Cookies,
                &[tr("Weihnachten", "Christmas")],
                tr("ca. 60 Stück", "about 60 pieces"),
                tr("200 °C Ober-/Unterhitze, 8–10 Min.", "200 °C top and bottom heat, 8–10 min"),
                tr(
                    "250 g Butter, weich\n225 g Zucker\n1 Prise Salz\n3 Eier\n1 Zitrone, abgeriebene Schale\n500 g Mehl\n1 \
                 Eigelb zum Bestreichen",
                    "250 g butter, soft\n225 g sugar\n1 pinch of salt\n3 eggs\n1 lemon, grated zest\n500 g flour\n1 egg yolk for brushing",
                ),
                tr(
                    "1. Butter, Zucker und Salz rühren, bis die Masse hell ist.\n2. Eier und Zitronenschale \
                 dazugeben, Mehl daruntermischen.\n3. Teig mindestens 2 Stunden kühl stellen.\n4. 7 mm dick \
                 auswallen, ausstechen, mit Eigelb bestreichen und backen.",
                    "1. Beat the butter, sugar and salt until pale.\n2. Add the eggs and lemon zest, mix in the flour.\n3. Chill the dough for at least 2 hours.\n4. Roll out 7 mm thick, cut out shapes, brush with egg yolk and bake.",
                ),
            ),
            example(
                4,
                tr("Apfelwähe", "Apple tart (Apfelwähe)"),
                Category::Cake,
                &[tr("Herbst", "autumn")],
                tr("Wähenblech Ø 28 cm", "Tart tin Ø 28 cm"),
                tr("220 °C Ober-/Unterhitze, 30–35 Min.", "220 °C top and bottom heat, 30–35 min"),
                tr(
                    "1 Kuchenteig, rund ausgewallt\n2 EL gemahlene Haselnüsse\n4 Äpfel\n\nGuss:\n2 Eier\n1 dl Rahm\n1 dl \
                 Milch\n3 EL Zucker\n1 TL Vanillezucker",
                    "1 shortcrust pastry, rolled out round\n2 tbsp ground hazelnuts\n4 apples\n\nTopping:\n2 eggs\n1 dl cream\n1 dl milk\n3 tbsp sugar\n1 tsp vanilla sugar",
                ),
                tr(
                    "1. Blech mit dem Teig auslegen, Boden mit einer Gabel einstechen, Nüsse darauf streuen.\n2. Äpfel \
                 in Schnitze schneiden und dicht darauf legen.\n3. Zutaten für den Guss verrühren.\n4. 10 Minuten \
                 backen, dann den Guss darüber giessen und fertig backen.",
                    "1. Line the tin with the pastry, prick the base with a fork, sprinkle the nuts on it.\n2. Cut the apples into wedges and place them close together on top.\n3. Stir the ingredients for the topping.\n4. Bake for 10 minutes, then pour the topping over and finish baking.",
                ),
            ),
        ],
    }
}
