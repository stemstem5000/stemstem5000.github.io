import { describe, expect, it } from 'vitest';
import { buildFlow, evaluateBudget, summarizeBudget, withoutItems } from '../../src/domain';
import { testBudget } from '../fixtures';

describe('summarizeBudget', () => {
  it('sums incomes, categories and items', () => {
    const s = summarizeBudget(testBudget);
    expect(s.income).toBe(5000);
    expect(s.categories.map((c) => c.total)).toEqual([1800, 50.5, 1000]);
    expect(s.expenses).toBe(2850.5);
    expect(s.unassigned).toBe(2149.5);
    expect(s.categories[0]!.shareOfIncome).toBeCloseTo(0.36);
  });

  it('ignores the category amount once it has items', () => {
    const budget = { ...testBudget, categories: [{ id: 'c', name: 'X', amount: 999, items: [{ id: 'i', name: 'Y', amount: 1 }] }] };
    expect(summarizeBudget(budget).expenses).toBe(1);
  });

  it('reports a deficit and passes all reconciliation checks', () => {
    const budget = { ...testBudget, incomes: [{ id: 'income-1', name: 'Lohn', amount: 2000 }] };
    const { summary, checks } = evaluateBudget(budget);
    expect(summary.unassigned).toBe(-850.5);
    expect(checks.find((c) => c.id === 'within-budget')!.passed).toBe(false);
    expect(checks.find((c) => c.id === 'reconciled')!.passed).toBe(true);
  });
});

describe('buildFlow', () => {
  it('flows from the single income directly into categories, items and the rest', () => {
    const flow = buildFlow(testBudget, summarizeBudget(testBudget));
    const names = flow.nodes.map((n) => n.name);
    expect(names[0]).toBe('Lohn');
    expect(names).toContain('Nicht verteilt');
    expect(names).not.toContain('Budget');
    // Outflow of the income equals the income.
    const out = flow.links.filter((l) => l.source === 0).reduce((t, l) => t + l.value, 0);
    expect(out).toBeCloseTo(5000);
    // Every link points to an existing node.
    for (const l of flow.links) expect(flow.nodes[l.target]).toBeDefined();
  });

  it('adds a hub and a deficit source when over budget', () => {
    const budget = { ...testBudget, incomes: [{ id: 'income-1', name: 'Lohn', amount: 2000 }] };
    const flow = buildFlow(budget, summarizeBudget(budget));
    const hub = flow.nodes.findIndex((n) => n.kind === 'hub');
    const deficit = flow.nodes.findIndex((n) => n.kind === 'deficit');
    expect(hub).toBeGreaterThan(-1);
    expect(flow.links).toContainEqual({ source: deficit, target: hub, value: 850.5 });
  });

  it('is empty for an empty budget', () => {
    const empty = { incomes: [], categories: [] };
    expect(buildFlow(empty, summarizeBudget(empty))).toEqual({ nodes: [], links: [] });
  });

  it('can drop the item level for narrow screens', () => {
    const flow = withoutItems(buildFlow(testBudget, summarizeBudget(testBudget)));
    expect(flow.nodes.map((n) => n.name)).toEqual(['Lohn', 'Wohnen', 'Abos', 'Sparen', 'Nicht verteilt']);
    expect(flow.links.every((l) => l.source === 0)).toBe(true);
  });
});
