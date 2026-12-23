#![allow(dead_code)]

use budget_core::{Budget, Category, ExpenseItem, Income, ReservedIncome};

pub fn income(id: &str, name: &str, amount: f64) -> Income {
    Income { id: id.to_owned(), name: name.to_owned(), amount }
}

pub fn reserved(id: &str, name: &str, amount: f64, purpose: &str) -> ReservedIncome {
    ReservedIncome { id: id.to_owned(), name: name.to_owned(), amount, purpose: purpose.to_owned() }
}

pub fn item(id: &str, name: &str, amount: f64) -> ExpenseItem {
    ExpenseItem { id: id.to_owned(), name: name.to_owned(), amount }
}

pub fn category(id: &str, name: &str, amount: f64, items: Vec<ExpenseItem>) -> Category {
    Category { id: id.to_owned(), name: name.to_owned(), amount, items }
}

/// Fixed, fictional budget for deterministic tests (same as the Vitest fixture).
pub fn test_budget() -> Budget {
    Budget {
        incomes: vec![income("income-1", "Lohn", 5000.0)],
        categories: vec![
            category("category-1", "Wohnen", 1800.0, vec![]),
            category("category-2", "Abos", 0.0, vec![item("item-1", "Handy", 30.0), item("item-2", "Streaming", 20.5)]),
            category("category-3", "Sparen", 0.0, vec![item("item-3", "ETF", 1000.0)]),
        ],
        reserved: vec![],
    }
}

/// The test budget with a lower income, so it runs a deficit of 850.50.
pub fn deficit_budget() -> Budget {
    Budget { incomes: vec![income("income-1", "Lohn", 2000.0)], ..test_budget() }
}

pub fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} is not close to {expected}");
}
