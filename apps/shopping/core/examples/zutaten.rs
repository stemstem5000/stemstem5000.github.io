//! Shows how ingredient lines are read: `cargo run -p einkaufen-core --example zutaten < rezept.txt`

use std::io::Read;

use einkaufen_core::ingredients::read_ingredients;
use einkaufen_core::quantity::format_quantity;
use recipes::recipe_text::{IngredientKind, ingredient_lines};

fn main() {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).expect("text on stdin");
    for line in ingredient_lines(&text) {
        if line.kind != IngredientKind::Item {
            println!("{:<62} –", line.text);
            continue;
        }
        let read: Vec<String> = read_ingredients(&line.text, 1.0)
            .iter()
            .map(|i| format!("[{}] {}", format_quantity(&i.quantity), i.name))
            .collect();
        println!("{:<62} {}", line.text, read.join("  |  "));
    }
}
