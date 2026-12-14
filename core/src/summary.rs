//! Derived figures of a budget; nothing here is stored.

use crate::budget::{Budget, Category};
use crate::math::{round_cents, share, sum};

#[derive(Clone, Debug, PartialEq)]
pub struct ItemSummary {
    pub id: String,
    pub name: String,
    pub amount: f64,
    pub share_of_income: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CategorySummary {
    pub id: String,
    pub name: String,
    pub total: f64,
    /// Share of total income (0 if there is no income).
    pub share_of_income: f64,
    pub items: Vec<ItemSummary>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BudgetSummary {
    pub income: f64,
    pub expenses: f64,
    /// Income not assigned to any category; negative if over budget.
    pub unassigned: f64,
    /// Share of income that is assigned to categories.
    pub assigned_share: f64,
    pub categories: Vec<CategorySummary>,
}

pub fn category_total(category: &Category) -> f64 {
    if category.items.is_empty() { category.amount } else { round_cents(sum(category.items.iter().map(|i| i.amount))) }
}

pub fn summarize_budget(budget: &Budget) -> BudgetSummary {
    let income = round_cents(sum(budget.incomes.iter().map(|i| i.amount)));
    let categories: Vec<CategorySummary> = budget
        .categories
        .iter()
        .map(|category| {
            let total = category_total(category);
            CategorySummary {
                id: category.id.clone(),
                name: category.name.clone(),
                total,
                share_of_income: share(total, income),
                items: category
                    .items
                    .iter()
                    .map(|item| ItemSummary {
                        id: item.id.clone(),
                        name: item.name.clone(),
                        amount: item.amount,
                        share_of_income: share(item.amount, income),
                    })
                    .collect(),
            }
        })
        .collect();
    let expenses = round_cents(sum(categories.iter().map(|c| c.total)));
    BudgetSummary {
        income,
        expenses,
        unassigned: round_cents(income - expenses),
        assigned_share: share(expenses, income),
        categories,
    }
}
