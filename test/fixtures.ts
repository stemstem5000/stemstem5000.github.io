import type { Budget } from '../src/domain';

/** Fixed, fictional budget for deterministic tests. */
export const testBudget: Budget = {
  incomes: [{ id: 'income-1', name: 'Lohn', amount: 5000 }],
  categories: [
    { id: 'category-1', name: 'Wohnen', amount: 1800, items: [] },
    {
      id: 'category-2',
      name: 'Abos',
      amount: 0,
      items: [
        { id: 'item-1', name: 'Handy', amount: 30 },
        { id: 'item-2', name: 'Streaming', amount: 20.5 },
      ],
    },
    { id: 'category-3', name: 'Sparen', amount: 0, items: [{ id: 'item-3', name: 'ETF', amount: 1000 }] },
  ],
};
