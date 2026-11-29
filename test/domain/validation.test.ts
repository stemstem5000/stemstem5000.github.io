import { describe, expect, it } from 'vitest';
import { createEmptyPlan, validatePlan, type FinancialPlan } from '../../src/domain';
import { testPlan } from '../fixtures';

const withChanges = (change: (plan: FinancialPlan) => void): FinancialPlan => {
  const plan = structuredClone(testPlan);
  change(plan);
  return plan;
};

const issuePaths = (input: unknown) => {
  const result = validatePlan(input);
  return result.ok ? [] : result.issues.map((i) => i.path);
};

describe('validatePlan', () => {
  it('accepts the seed plan', () => {
    expect(validatePlan(testPlan).ok).toBe(true);
  });

  it('rejects non-objects', () => {
    expect(validatePlan(null).ok).toBe(false);
    expect(validatePlan('plan').ok).toBe(false);
  });

  it('requires retirement after the current year', () => {
    const plan = withChanges((p) => (p.assumptions.retirementYear = p.assumptions.currentYear));
    expect(issuePaths(plan)).toContain('assumptions.retirementYear');
  });

  it('rejects negative balances and contributions', () => {
    const plan = withChanges((p) => {
      p.assets[0]!.balance = -1;
      p.assets[1]!.monthlyContribution = -5;
    });
    expect(issuePaths(plan)).toEqual(['assets.0.balance', 'assets.1.monthlyContribution']);
  });

  it('rejects duplicate asset ids', () => {
    const plan = withChanges((p) => (p.assets[1]!.id = p.assets[0]!.id));
    expect(issuePaths(plan)).toContain('assets.1.id');
  });

  it('accepts an empty plan without assets and salary', () => {
    expect(validatePlan(createEmptyPlan(2026)).ok).toBe(true);
  });

  it('rejects history in the current year or later and duplicate years', () => {
    const plan = withChanges((p) => {
      p.history.push({ year: 2026, balances: {}, contributions: {} }, { year: 2025, balances: {}, contributions: {} });
    });
    expect(issuePaths(plan)).toEqual(['history.2.year', 'history.3.year']);
  });

  it('accepts snapshots without contributions from older files', () => {
    const plan = withChanges((p) => {
      p.history = [{ year: 2025, balances: { '3a': 1 } } as never];
    });
    const result = validatePlan(plan);
    expect(result.ok && result.plan.history[0]!.contributions).toEqual({});
  });

  it('accepts withdrawals as negative contributions', () => {
    expect(validatePlan(withChanges((p) => (p.history[0]!.contributions.etf = -500))).ok).toBe(true);
  });

  it('rejects contributions for unknown assets', () => {
    expect(issuePaths(withChanges((p) => (p.history[0]!.contributions.gold = 1)))).toContain('history.0.contributions.gold');
  });

  it('rejects history referencing unknown assets', () => {
    const plan = withChanges((p) => (p.history[0]!.balances.gold = 100));
    expect(issuePaths(plan)).toContain('history.0.balances.gold');
  });

  it('rejects non-finite numbers', () => {
    const plan = withChanges((p) => (p.assets[0]!.expectedReturn = Number.NaN));
    expect(issuePaths(plan)).toContain('assets.0.expectedReturn');
  });
});
