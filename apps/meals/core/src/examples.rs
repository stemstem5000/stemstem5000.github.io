//! A starter repertoire to try the app with; everything can be changed or removed.

use spaces_core::lang::tr;

use crate::edits::create_empty_plan;
use crate::model::{Effort, Frequency, Meal, MealPlan};
use crate::recipe_text::split_recipe;

/// The German and the English name, and the tags in German.
const EXAMPLES: [(&str, &str, Frequency, Effort, &[&str]); 12] = [
    ("Spaghetti Bolognese", "Spaghetti bolognese", Frequency::Often, Effort::Normal, &["Pasta"]),
    ("Gemüsecurry mit Reis", "Vegetable curry with rice", Frequency::Often, Effort::Quick, &["vegetarisch"]),
    ("Omelette mit Salat", "Omelette with salad", Frequency::Often, Effort::Quick, &["vegetarisch"]),
    (
        "Älplermagronen",
        "Älplermagronen (macaroni with potatoes and cheese)",
        Frequency::Regular,
        Effort::Normal,
        &["Pasta", "vegetarisch"],
    ),
    ("Lachs mit Ofengemüse", "Salmon with roast vegetables", Frequency::Regular, Effort::Normal, &["Fisch"]),
    ("Pizza selbstgemacht", "Homemade pizza", Frequency::Regular, Effort::Elaborate, &["vegetarisch"]),
    ("Risotto", "Risotto", Frequency::Regular, Effort::Normal, &["vegetarisch"]),
    ("Tacos", "Tacos", Frequency::Regular, Effort::Quick, &[]),
    ("Raclette", "Raclette", Frequency::Occasional, Effort::Quick, &["vegetarisch"]),
    ("Lasagne", "Lasagne", Frequency::Occasional, Effort::Elaborate, &["Pasta"]),
    (
        "Zürcher Geschnetzeltes mit Rösti",
        "Zürcher Geschnetzeltes (veal in cream sauce) with rösti",
        Frequency::Occasional,
        Effort::Elaborate,
        &[],
    ),
    ("Fondue chinoise", "Fondue chinoise", Frequency::Rare, Effort::Elaborate, &[]),
];

fn tag(german: &'static str) -> &'static str {
    match german {
        "vegetarisch" => tr("vegetarisch", "vegetarian"),
        "Fisch" => tr("Fisch", "fish"),
        "Pasta" => tr("Pasta", "pasta"),
        other => other,
    }
}

/// Two example recipes, so the meal list shows what a recipe looks like.
fn example_recipe(name: &str) -> &'static str {
    match name {
        "Gemüsecurry mit Reis" => tr(
            "Für 4 Personen

Zutaten
- 1 Zwiebel, 2 Knoblauchzehen, 1 Stück Ingwer
- 2 EL rote Currypaste
- 400 ml Kokosmilch
- 600 g Gemüse (z. B. Peperoni, Zucchetti, Blumenkohl)
- 1 Handvoll Spinat, Limette, Koriander
- 300 g Basmatireis

Zubereitung
1. Reis nach Packungsangabe kochen.
2. Zwiebel, Knoblauch und Ingwer fein hacken und in Öl andünsten.
3. Currypaste kurz mitrösten, mit Kokosmilch ablöschen.
4. Gemüse dazugeben und 10–12 Minuten köcheln lassen.
5. Spinat unterrühren, mit Limettensaft und Salz abschmecken, mit Koriander servieren.",
            "For 4 people

Ingredients
- 1 onion, 2 cloves of garlic, 1 piece of ginger
- 2 tbsp red curry paste
- 400 ml coconut milk
- 600 g vegetables (e.g. peppers, courgettes, cauliflower)
- 1 handful of spinach, lime, coriander
- 300 g basmati rice

Preparation
1. Cook the rice as described on the packet.
2. Finely chop the onion, garlic and ginger and fry them gently in oil.
3. Briefly fry the curry paste with them, add the coconut milk.
4. Add the vegetables and simmer for 10–12 minutes.
5. Stir in the spinach, season with lime juice and salt, serve with coriander.",
        ),
        "Älplermagronen" => tr(
            "Für 4 Personen

Zutaten
- 400 g Kartoffeln, in Würfeln
- 300 g Hörnli
- 2 Zwiebeln in Ringen
- 2 dl Rahm, 1 dl Milch
- 150 g Bergkäse, gerieben
- Apfelmus dazu

Zubereitung
1. Kartoffeln in Salzwasser 5 Minuten kochen, Hörnli dazugeben und fertig kochen.
2. Zwiebeln in Butter goldbraun braten.
3. Rahm und Milch aufkochen, Käse darin schmelzen.
4. Abgetropfte Hörnli und Kartoffeln untermischen, mit Zwiebeln belegen.
5. Mit Apfelmus servieren.",
            "For 4 people

Ingredients
- 400 g potatoes, cut into cubes
- 300 g macaroni
- 2 onions, cut into rings
- 2 dl cream, 1 dl milk
- 150 g mountain cheese, grated
- apple sauce to serve

Preparation
1. Boil the potatoes in salted water for 5 minutes, add the macaroni and cook until done.
2. Fry the onions in butter until golden.
3. Bring the cream and milk to the boil, melt the cheese in it.
4. Mix in the drained macaroni and potatoes, put the onions on top.
5. Serve with apple sauce.",
        ),
        _ => "",
    }
}

pub fn create_example_plan() -> MealPlan {
    let mut plan = create_empty_plan();
    plan.meals = EXAMPLES
        .iter()
        .enumerate()
        .map(|(i, (name, english, frequency, effort, tags))| {
            let (ingredients, recipe) = split_recipe(example_recipe(name));
            Meal {
                id: format!("meal-{}", i + 1),
                name: tr(*name, *english).to_owned(),
                frequency: *frequency,
                effort: *effort,
                category: None,
                tags: tags.iter().map(|t| tag(t).to_owned()).collect(),
                slot_ids: vec![],
                active: true,
                last_cooked: None,
                note: String::new(),
                ingredients,
                recipe,
                photo_id: None,
                ingredient_photos: vec![],
                recipe_photos: vec![],
                favorite: false,
                dropped: false,
                source: None,
                published: None,
            }
        })
        .collect();
    plan
}
