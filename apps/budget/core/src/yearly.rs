//! The budget of a whole year: every monthly amount times 12, and the income
//! that is set aside once a year (see [`ReservedIncome`]) on both sides, as
//! income and in a category of its own. Derived, never stored.

use crate::budget::{Budget, Category, ExpenseItem, Income, ReservedIncome};
use crate::math::round_cents;
use spaces_core::lang::tr;

pub const MONTHS: f64 = 12.0;

const RESERVED_ID: &str = "yearly-reserved";

/// The category of the reserved income, one item per purpose; None without any.
fn reserved_category(reserved: &[&ReservedIncome]) -> Option<Category> {
    let mut items: Vec<ExpenseItem> = Vec::new();
    for r in reserved {
        let name = if r.purpose.is_empty() { &r.name } else { &r.purpose };
        match items.iter_mut().find(|item| item.name == *name) {
            Some(item) => item.amount = round_cents(item.amount + r.amount),
            None => {
                items.push(ExpenseItem { id: format!("{RESERVED_ID}-{}", r.id), name: name.clone(), amount: r.amount })
            }
        }
    }
    (!items.is_empty()).then(|| Category {
        id: RESERVED_ID.to_owned(),
        name: tr("Reserviert", "Reserved").to_owned(),
        amount: 0.0,
        items,
    })
}

/// The same budget with amounts per year. The category of the reserved income
/// comes last, so the others keep their colours.
pub fn yearly_budget(budget: &Budget) -> Budget {
    let year = |amount: f64| round_cents(amount * MONTHS);
    let mut result = budget.clone();
    for income in &mut result.incomes {
        income.amount = year(income.amount);
    }
    for category in &mut result.categories {
        category.amount = year(category.amount);
        for item in &mut category.items {
            item.amount = year(item.amount);
        }
    }
    result.reserved.clear();
    let reserved: Vec<&ReservedIncome> = budget.reserved.iter().filter(|r| r.amount > 0.0).collect();
    result.incomes.extend(reserved.iter().map(|r| Income { id: r.id.clone(), name: r.name.clone(), amount: r.amount }));
    result.categories.extend(reserved_category(&reserved));
    result
}
