import type { Budget, Category, ExpenseItem, Income } from './budget';

/** Immutable edit operations on a budget. */

export const createEmptyBudget = (): Budget => ({ incomes: [], categories: [] });

const allIds = (budget: Budget): Set<string> =>
  new Set([
    ...budget.incomes.map((i) => i.id),
    ...budget.categories.flatMap((c) => [c.id, ...c.items.map((i) => i.id)]),
  ]);

/** A fresh id with the given prefix that is not used anywhere in the budget. */
export const nextId = (budget: Budget, prefix: string): string => {
  const ids = allIds(budget);
  let n = 1;
  while (ids.has(`${prefix}-${n}`)) n++;
  return `${prefix}-${n}`;
};

const move = <T>(list: T[], index: number, delta: number): T[] => {
  const target = index + delta;
  if (index < 0 || target < 0 || target >= list.length) return list;
  const copy = [...list];
  [copy[index], copy[target]] = [copy[target]!, copy[index]!];
  return copy;
};

// Incomes

export const addIncome = (budget: Budget): Budget => ({
  ...budget,
  incomes: [...budget.incomes, { id: nextId(budget, 'income'), name: budget.incomes.length ? 'Weiteres Einkommen' : 'Lohn', amount: 0 }],
});

export const updateIncome = (budget: Budget, id: string, changes: Partial<Omit<Income, 'id'>>): Budget => ({
  ...budget,
  incomes: budget.incomes.map((income) => (income.id === id ? { ...income, ...changes } : income)),
});

export const removeIncome = (budget: Budget, id: string): Budget => ({
  ...budget,
  incomes: budget.incomes.filter((income) => income.id !== id),
});

// Categories

export const addCategory = (budget: Budget): Budget => ({
  ...budget,
  categories: [...budget.categories, { id: nextId(budget, 'category'), name: 'Neue Kategorie', amount: 0, items: [] }],
});

export const updateCategory = (budget: Budget, id: string, changes: Partial<Pick<Category, 'name' | 'amount'>>): Budget => ({
  ...budget,
  categories: budget.categories.map((category) => (category.id === id ? { ...category, ...changes } : category)),
});

export const removeCategory = (budget: Budget, id: string): Budget => ({
  ...budget,
  categories: budget.categories.filter((category) => category.id !== id),
});

export const moveCategory = (budget: Budget, id: string, delta: number): Budget => ({
  ...budget,
  categories: move(budget.categories, budget.categories.findIndex((c) => c.id === id), delta),
});

// Items

const mapCategory = (budget: Budget, categoryId: string, change: (category: Category) => Category): Budget => ({
  ...budget,
  categories: budget.categories.map((category) => (category.id === categoryId ? change(category) : category)),
});

/**
 * Adds an item. The first item of a category takes over the category's own
 * amount, so splitting a category into items does not change its total.
 */
export const addItem = (budget: Budget, categoryId: string): Budget => {
  const id = nextId(budget, 'item');
  return mapCategory(budget, categoryId, (category) => {
    const isFirst = category.items.length === 0;
    const item: ExpenseItem = { id, name: isFirst ? category.name : 'Neue Position', amount: isFirst ? category.amount : 0 };
    return { ...category, amount: 0, items: [...category.items, item] };
  });
};

export const updateItem = (budget: Budget, categoryId: string, itemId: string, changes: Partial<Omit<ExpenseItem, 'id'>>): Budget =>
  mapCategory(budget, categoryId, (category) => ({
    ...category,
    items: category.items.map((item) => (item.id === itemId ? { ...item, ...changes } : item)),
  }));

/** Removes an item. Removing the last one keeps its amount as the category's own amount. */
export const removeItem = (budget: Budget, categoryId: string, itemId: string): Budget =>
  mapCategory(budget, categoryId, (category) => {
    const items = category.items.filter((item) => item.id !== itemId);
    const removed = category.items.find((item) => item.id === itemId);
    return { ...category, items, amount: items.length === 0 ? (removed?.amount ?? 0) : 0 };
  });

export const moveItem = (budget: Budget, categoryId: string, itemId: string, delta: number): Budget =>
  mapCategory(budget, categoryId, (category) => ({
    ...category,
    items: move(category.items, category.items.findIndex((i) => i.id === itemId), delta),
  }));
