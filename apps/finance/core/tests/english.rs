//! The texts in English (a process of its own, see `spaces_core::lang`).

use finanzapp_core::capital_tax::{CANTONS, Canton};
use finanzapp_core::emergency_fund::EMERGENCY_FUND_NAME;
use finanzapp_core::{create_empty_plan, shown_name, with_emergency_fund};
use spaces_core::lang::{Lang, set_lang};

#[test]
fn the_emergency_fund_is_shown_in_english_but_stored_the_same() {
    set_lang(Lang::English);
    assert_eq!(shown_name(EMERGENCY_FUND_NAME), "Emergency fund");
    assert_eq!(shown_name("Meine Aktien"), "Meine Aktien");
    let plan = with_emergency_fund(create_empty_plan(2026));
    assert_eq!(plan.assets.iter().filter(|a| a.name == EMERGENCY_FUND_NAME).count(), 1);

    assert_eq!(Canton::from_key("GE").unwrap().name(), "Geneva");
    assert_eq!(Canton::from_key("ZH").unwrap().name(), "Zürich");
    assert_eq!(CANTONS.len(), 26);
}
