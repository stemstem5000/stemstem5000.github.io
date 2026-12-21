//! A starter repertoire to try the app with; everything can be changed or removed.

use crate::edits::create_empty_plan;
use crate::model::{Effort, Frequency, Meal, MealPlan};
use crate::recipe_text::split_recipe;

const EXAMPLES: [(&str, Frequency, Effort, &[&str]); 12] = [
    ("Spaghetti Bolognese", Frequency::Often, Effort::Normal, &["Pasta"]),
    ("Gemüsecurry mit Reis", Frequency::Often, Effort::Quick, &["vegetarisch"]),
    ("Omelette mit Salat", Frequency::Often, Effort::Quick, &["vegetarisch"]),
    ("Älplermagronen", Frequency::Regular, Effort::Normal, &["Pasta", "vegetarisch"]),
    ("Lachs mit Ofengemüse", Frequency::Regular, Effort::Normal, &["Fisch"]),
    ("Pizza selbstgemacht", Frequency::Regular, Effort::Elaborate, &["vegetarisch"]),
    ("Risotto", Frequency::Regular, Effort::Normal, &["vegetarisch"]),
    ("Tacos", Frequency::Regular, Effort::Quick, &[]),
    ("Raclette", Frequency::Occasional, Effort::Quick, &["vegetarisch"]),
    ("Lasagne", Frequency::Occasional, Effort::Elaborate, &["Pasta"]),
    ("Zürcher Geschnetzeltes mit Rösti", Frequency::Occasional, Effort::Elaborate, &[]),
    ("Fondue chinoise", Frequency::Rare, Effort::Elaborate, &[]),
];

/// Two example recipes, so the meal list shows what a recipe looks like.
fn example_recipe(name: &str) -> &'static str {
    match name {
        "Gemüsecurry mit Reis" => {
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
5. Spinat unterrühren, mit Limettensaft und Salz abschmecken, mit Koriander servieren."
        }
        "Älplermagronen" => {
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
5. Mit Apfelmus servieren."
        }
        _ => "",
    }
}

pub fn create_example_plan() -> MealPlan {
    let mut plan = create_empty_plan();
    plan.meals = EXAMPLES
        .iter()
        .enumerate()
        .map(|(i, (name, frequency, effort, tags))| {
            let (ingredients, recipe) = split_recipe(example_recipe(name));
            Meal {
                id: format!("meal-{}", i + 1),
                name: (*name).to_owned(),
                frequency: *frequency,
                effort: *effort,
                category: None,
                tags: tags.iter().map(|t| (*t).to_owned()).collect(),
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
