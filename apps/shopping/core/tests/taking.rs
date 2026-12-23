//! Taking ingredients over from Kochen and Backen.

use einkaufen_core::ingredients::read_ingredients;
use einkaufen_core::quantity::format_quantity;
use einkaufen_core::*;
use mahlzeiten_core::{EntryKind, MealPlan, PlanEntry, create_example_plan};
use recipes::shopping_link::ToShopping;

const TODAY: &str = "2026-12-23";

fn read(line: &str, factor: f64) -> Vec<String> {
    read_ingredients(line, factor)
        .iter()
        .map(|i| format!("{} {}", format_quantity(&i.quantity), i.name).trim().to_owned())
        .collect()
}

#[test]
fn lines_of_real_recipes() {
    for (line, expected) in [
        ("200 g gemahlene geschälte Mandeln", "200 g gemahlene geschälte Mandeln"),
        ("600 g Mehl (Roggen-, Weizen- und Pizzamehl)", "600 g Mehl"),
        ("1-2 x Zwiebeln", "2 Zwiebeln"),
        ("1-2 x Knoblauchzehen", "2 Zehen Knoblauch"),
        ("Eine Prise Senf", "1 Prise Senf"),
        ("Einen Schuss Balsamico", "1 Schuss Balsamico"),
        ("Etwas Senf", "Senf"),
        ("(Rauch-)Paprikapulver", "Paprikapulver"),
        ("2.5 dl Milch", "2.5 dl Milch"),
        ("4 Stk Zwiebeln", "4 Stück Zwiebeln"),
        ("1 grosse Zwiebel, fein gehackt", "1 Zwiebel"),
        ("400 g Kartoffeln, in Würfeln", "400 g Kartoffeln"),
        ("2 Zwiebeln in Ringen", "2 Zwiebeln"),
        ("1 Dose Thon in Öl", "1 Dose Thon in Öl"),
        ("1 kleine Dose Mais", "1 Dose Mais"),
        ("2–3 EL Olivenöl", "3 EL Olivenöl"),
        ("eine halbe Zitrone", "0.5 Zitrone"),
        ("ca. 500 g Mehl Typ 550", "500 g Mehl Typ 550"),
        ("Butter für die Form", "Butter"),
    ] {
        assert_eq!(read(line, 1.0), [expected], "{line}");
    }
}

#[test]
fn several_articles_in_a_line() {
    assert_eq!(
        read("1 Zwiebel, 2 Knoblauchzehen, 1 Stück Ingwer", 1.0),
        ["1 Zwiebel", "2 Zehen Knoblauch", "1 Stück Ingwer"]
    );
    assert_eq!(read("1 Handvoll Spinat, Limette, Koriander", 1.0), ["1 Handvoll Spinat", "Limette", "Koriander"]);
    assert_eq!(read("Salz und Pfeffer nach Geschmack", 1.0), ["Salz", "Pfeffer"]);
    assert_eq!(read("1,5 dl Milch und 2 Eier", 2.0), ["3 dl Milch", "4 Eier"]);
}

#[test]
fn what_is_unclear_stays_as_written_and_still_counts() {
    for line in [
        "500 g Rindshack / Vegi: 1 Stk Räuchertofu + 250 g Champignons",
        "2 Dosen à 400 g Pelati",
        "3 x 200 g Lachs",
        "1 dl Weisswein oder 2 dl Bouillon",
        "Saft von 1 Zitrone",
    ] {
        assert_eq!(read(line, 1.0), [line]);
        assert_eq!(read(line, 2.0), [format!("2 {line}")]);
    }
    assert!(read("---", 1.0).is_empty());
}

fn dish(id: &str, name: &str, ingredients: &str) -> Dish {
    Dish { id: id.into(), name: name.into(), ingredients: ingredients.into(), has_photos: false, planned: None }
}

fn need<'a>(needs: &'a [Need], name: &str) -> &'a Need {
    needs.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("{name}"))
}

fn ids(prefix: &str) -> impl FnMut() -> String {
    let (mut n, prefix) = (0, prefix.to_owned());
    move || {
        n += 1;
        format!("{prefix}{n}")
    }
}

#[test]
fn the_same_article_of_several_dishes_is_one_need() {
    let mut list = create_empty_list();
    add_entries(&mut list, "Milch", ids("x"));
    let dishes = [
        (dish("a", "Lasagne", "Für 4 Personen\n2 Stück Zwiebeln\n5 dl Milch\nBéchamel:\nSalz"), 1.0),
        (dish("b", "Suppe", "1 Zwiebel, gehackt\n400 ml Wasser\n5 dl Milch"), 2.0),
    ];
    let needs = needs(&list, &dishes);
    let names: Vec<&str> = needs.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["Zwiebeln", "Milch", "Salz", "Wasser"]);
    assert_eq!(need(&needs, "Zwiebeln").quantity, "4");
    assert_eq!(need(&needs, "Milch").quantity, "15 dl");
    assert!(need(&needs, "Milch").on_list && !need(&needs, "Zwiebeln").on_list);
    assert!(need(&needs, "Salz").staple && need(&needs, "Wasser").staple && !need(&needs, "Milch").staple);

    let chosen: Vec<Need> = needs.into_iter().filter(|n| !n.staple).collect();
    take_over(&mut list, &chosen, &dishes, TODAY, ids("t"));
    assert_eq!(validate_list(&list).unwrap(), list);
    let groups = groups(&list, false);
    let milk = groups.iter().find(|g| g.name == "Milch").unwrap();
    assert_eq!(milk.quantity, "15 dl");
    let origins: Vec<String> = milk.origins.iter().map(|o| format!("{}: {}", o.label(), o.line)).collect();
    assert_eq!(origins, ["Lasagne: 5 dl Milch", "Suppe: 5 dl Milch (2×)"]);
    assert!(list.taken.is_empty(), "nothing was planned");
}

#[test]
fn a_new_quantity_for_several_dishes_belongs_to_none() {
    let mut list = create_empty_list();
    let one = [(dish("a", "Lasagne", "2 Eier"), 1.0)];
    let first = needs(&list, &one);
    take_over(&mut list, &first, &one, TODAY, ids("a"));
    edit_group(&mut list, "eier", false, "Eier", Some("6"));
    assert_eq!(list.items[0].origin.as_ref().unwrap().dish, "Lasagne");
    take_over(&mut list, &first, &one, TODAY, ids("b"));
    edit_group(&mut list, "eier", false, "Eier", Some("10"));
    assert_eq!((list.items.len(), &list.items[0].origin), (1, &None));
}

fn plan_with(entries: &[(&str, EntryKind, Option<&str>)]) -> MealPlan {
    let mut plan = create_example_plan();
    let slot = plan.settings.slots.last().unwrap().id.clone();
    plan.entries = entries
        .iter()
        .map(|(date, kind, meal)| PlanEntry {
            date: (*date).into(),
            slot_id: slot.clone(),
            kind: *kind,
            meal_id: meal.map(Into::into),
            pinned: false,
        })
        .collect();
    plan
}

#[test]
fn everything_planned_is_taken_over_once() {
    let mut plan = plan_with(&[
        ("2026-12-26", EntryKind::Meal, Some("meal-4")),
        ("2026-12-22", EntryKind::Meal, Some("meal-2")),
        ("2026-12-23", EntryKind::Meal, Some("meal-2")),
        ("2026-12-24", EntryKind::Out, None),
        ("2026-12-25", EntryKind::Leftovers, None),
    ]);
    let planned = planned_dishes(&plan, "aa", TODAY);
    let days: Vec<&str> = planned.iter().map(|d| d.planned.as_ref().unwrap().entry.date.as_str()).collect();
    assert_eq!(days, ["2026-12-23", "2026-12-26"]);
    assert_eq!(short_day("2026-12-26"), "Sa 26.12.");

    let mut list = create_empty_list();
    let chosen: Vec<(Dish, f64)> = planned.iter().cloned().map(|d| (d, 1.0)).collect();
    let all = needs(&list, &chosen);
    take_over(&mut list, &all, &chosen, TODAY, ids("t"));
    assert!(planned.iter().all(|d| list.is_taken(d)));
    // The same day of another household, and another dish on that day, are not.
    assert!(!list.is_taken(&planned_dishes(&plan, "bb", TODAY)[0]));
    plan.entries[2].meal_id = Some("meal-4".into());
    assert!(!list.is_taken(&planned_dishes(&plan, "aa", TODAY)[0]));

    // Survives finishing the shopping, but not the day itself.
    finish_shopping(&mut list, "2026-12-23");
    assert_eq!(list.taken.len(), 2);
    take_over(&mut list, &[], &[], "2026-12-24", ids("u"));
    assert_eq!(list.taken.len(), 1);
}

#[test]
fn dishes_without_text_say_so() {
    let photo = Dish { has_photos: true, ..dish("a", "Raclette", "") };
    assert_eq!((photo.has_ingredients(), photo.hint()), (false, Some("Zutaten nur als Foto")));
    assert_eq!(dish("a", "Raclette", "Für 4 Personen").hint(), Some("Ohne Zutaten"));
}

#[test]
fn staples_can_be_chosen() {
    let mut list = create_empty_list();
    assert!(list.is_staple("frisch gemahlener Pfeffer") && !list.is_staple("Thon in Öl") && !list.is_staple("Zucker"));
    set_staple(&mut list, "Zucker", true);
    set_staple(&mut list, "Salz", false);
    assert!(list.is_staple("zucker") && !list.is_staple("Salz"));
    assert_eq!(list.staples(), ["Olivenöl", "Pfeffer", "Rapsöl", "Wasser", "Zucker", "Öl"]);
    // Kept although it was never bought.
    remove_department(&mut list, "bread");
    assert!(list.is_staple("Zucker"));
}

#[test]
fn both_take_over_and_both_stay() {
    let base = create_empty_list();
    let plan = plan_with(&[("2026-12-23", EntryKind::Meal, Some("meal-2"))]);
    let dishes: Vec<(Dish, f64)> = planned_dishes(&plan, "aa", TODAY).into_iter().map(|d| (d, 1.0)).collect();
    let mut mine = base.clone();
    let all = needs(&mine, &dishes);
    take_over(&mut mine, &all, &dishes, TODAY, ids("m"));
    let mut theirs = base.clone();
    set_staple(&mut theirs, "Reis", true);
    let merged = merge_lists(&base, &mine, &theirs);
    assert_eq!((merged.items.len(), merged.taken.len()), (mine.items.len(), 1));
    assert!(merged.is_staple("Reis"));
}

#[test]
fn lists_from_before_still_open() {
    let old = serde_json::json!({
        "items": [{ "id": "a", "name": "Milch", "amount": 2.0, "unit": "l" }],
        "articles": [{ "name": "Milch", "bought": 3 }],
        "departments": [{ "id": "other", "name": "Sonstiges" }],
    });
    let list = validate_list_value(old.clone()).unwrap();
    assert_eq!(serde_json::to_value(&list).unwrap(), old);
}

#[test]
fn links_name_only_where_it_is() {
    let recipe = ToShopping::Recipe { app: "baking".into(), space: "00ff".into(), id: "recipe-3".into() };
    assert_eq!(recipe.href(), "/shopping/#rezept=baking/00ff/recipe-3");
    let planned = ToShopping::Planned { space: "00ff".into() };
    let published = ToShopping::Published { app: "meals".into(), space: "00ff".into(), id: "11aa".into() };
    assert_eq!(published.href(), "/shopping/#veroeffentlicht=meals/00ff/11aa");
    for link in [recipe, planned, published] {
        let href = link.href();
        assert_eq!(ToShopping::from_hash(&href[href.find('#').unwrap()..]), Some(link));
    }
    for bad in [
        "",
        "#admin",
        "#geplant=",
        "#geplant=../x",
        "#rezept=budget/00ff/a",
        "#rezept=meals/00ff",
        "#veroeffentlicht=meals/../11aa",
    ] {
        assert_eq!(ToShopping::from_hash(bad), None, "{bad}");
    }
}
