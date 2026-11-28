import type { Budget, Category } from './budget';
import { roundCents, sum } from './math';

/** Derived figures of a budget; nothing here is stored. */

export interface CategorySummary {
  id: string;
  name: string;
  total: number;
  /** Share of total income (0 if there is no income). */
  shareOfIncome: number;
  items: { id: string; name: string; amount: number; shareOfIncome: number }[];
}

export interface BudgetSummary {
  income: number;
  expenses: number;
  /** Income not assigned to any category; negative if over budget. */
  unassigned: number;
  /** Share of income that is assigned to categories. */
  assignedShare: number;
  categories: CategorySummary[];
}

export const categoryTotal = (category: Category): number =>
  category.items.length > 0 ? roundCents(sum(category.items.map((i) => i.amount))) : category.amount;

const share = (amount: number, income: number): number => (income > 0 ? amount / income : 0);

export const summarizeBudget = (budget: Budget): BudgetSummary => {
  const income = roundCents(sum(budget.incomes.map((i) => i.amount)));
  const categories = budget.categories.map((category): CategorySummary => {
    const total = categoryTotal(category);
    return {
      id: category.id,
      name: category.name,
      total,
      shareOfIncome: share(total, income),
      items: category.items.map((item) => ({ ...item, shareOfIncome: share(item.amount, income) })),
    };
  });
  const expenses = roundCents(sum(categories.map((c) => c.total)));
  return {
    income,
    expenses,
    unassigned: roundCents(income - expenses),
    assignedShare: share(expenses, income),
    categories,
  };
};
