//! The meal plan in English. In a file of its own, because the language is one for the whole process.

use mahlzeiten_core::category::{Category, guess_category};
use mahlzeiten_core::examples::create_example_plan;
use spaces_core::lang::{Lang, set_lang};

#[test]
fn guesses_categories_of_english_names() {
    for (name, category) in [
        ("Beef stew", Category::Meat),
        ("Vegetable soup", Category::Soup),
        ("Greek salad", Category::Salad),
        ("Salmon with rice", Category::Fish),
        ("Macaroni and cheese", Category::Pasta),
        ("Eggplant parmigiana", Category::Veggie),
        ("Cheesecake", Category::Sweet),
        ("Fried rice", Category::Rice),
        ("Lentils", Category::Veggie),
    ] {
        assert_eq!(guess_category(name, &[]), category, "{name}");
    }
}

#[test]
fn example_plan_is_english() {
    set_lang(Lang::English);
    let plan = create_example_plan();
    assert_eq!(plan.settings.slots[0].name, "Mittag");
    assert_eq!(plan.settings.slots[0].shown_name(), "Lunch");
    let curry = plan.meals.iter().find(|m| m.name == "Vegetable curry with rice").expect("the curry");
    assert!(curry.ingredients.contains("coconut milk") && curry.recipe.contains("Cook the rice"));
}
