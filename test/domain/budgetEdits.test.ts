import { describe, expect, it } from 'vitest';
import { addCategory, addItem, addIncome, createEmptyBudget, moveCategory, removeItem, summarizeBudget, validateBudget } from '../../src/domain';
import { testBudget } from '../fixtures';

describe('budget edits', () => {
  it('creates unique ids', () => {
    let b = addIncome(addCategory(addCategory(createEmptyBudget())));
    b = addItem(b, b.categories[0]!.id);
    expect(validateBudget(b).ok).toBe(true);
  });

  it('keeps the total when a category is split into items and merged back', () => {
    const split = addItem(testBudget, 'category-1');
    expect(split.categories[0]!.items).toHaveLength(1);
    expect(summarizeBudget(split).expenses).toBe(summarizeBudget(testBudget).expenses);
    const merged = removeItem(split, 'category-1', split.categories[0]!.items[0]!.id);
    expect(merged.categories[0]).toMatchObject({ amount: 1800, items: [] });
  });

  it('moves categories within bounds', () => {
    expect(moveCategory(testBudget, 'category-1', 1).categories.map((c) => c.id)).toEqual(['category-2', 'category-1', 'category-3']);
    expect(moveCategory(testBudget, 'category-1', -1)).toEqual(testBudget);
  });
});

describe('validateBudget', () => {
  it('rejects negative amounts, empty names and duplicate ids', () => {
    const bad = {
      incomes: [{ id: 'a', name: '', amount: -1 }],
      categories: [{ id: 'a', name: 'X', amount: 0, items: [] }],
    };
    const result = validateBudget(bad);
    expect(result.ok).toBe(false);
    if (!result.ok) expect(result.issues.map((i) => i.path)).toEqual(expect.arrayContaining(['incomes.0.name', 'incomes.0.amount', 'categories.0.id']));
  });
});
