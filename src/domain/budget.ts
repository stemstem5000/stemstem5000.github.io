/**
 * Core data model: everything the user enters. Totals, shares and the flow
 * diagram are derived from a Budget and never stored (single source of truth).
 * All amounts are CHF per month.
 */

export interface Income {
  id: string;
  name: string;
  amount: number;
}

/** A single expense line inside a category, e.g. «Netflix» in «Abos». */
export interface ExpenseItem {
  id: string;
  name: string;
  amount: number;
}

/**
 * A spending category. With items, its total is the sum of the items;
 * without items, `amount` is the total (e.g. a single «Miete»).
 */
export interface Category {
  id: string;
  name: string;
  amount: number;
  items: ExpenseItem[];
}

export interface Budget {
  incomes: Income[];
  categories: Category[];
}
