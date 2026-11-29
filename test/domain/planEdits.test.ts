import { describe, expect, it } from 'vitest';
import { addAsset, addPastYear, closeYear, removeAsset, updateAsset, validatePlan } from '../../src/domain';
import { testPlan } from '../fixtures';

describe('plan edits', () => {
  it('never mutate the original plan', () => {
    const before = structuredClone(testPlan);
    closeYear(removeAsset(addAsset(testPlan), 'krypto'));
    expect(testPlan).toEqual(before);
  });

  it('addAsset creates a unique id and keeps the plan valid', () => {
    const plan = addAsset(addAsset(testPlan));
    const ids = plan.assets.map((a) => a.id);
    expect(new Set(ids).size).toBe(ids.length);
    expect(validatePlan(plan).ok).toBe(true);
  });

  it('removeAsset also removes it from all snapshots', () => {
    const plan = removeAsset(testPlan, 'krypto');
    expect(plan.assets.map((a) => a.id)).toEqual(['3a', 'etf', 'notgroschen']);
    expect(plan.history[1]!.balances).toEqual({ '3a': 14000, etf: 9000 });
    expect(plan.history[1]!.contributions).toEqual({ '3a': 7000, etf: 5500 });
    expect(validatePlan(plan).ok).toBe(true);
  });

  it('updateAsset changes only the targeted asset', () => {
    const plan = updateAsset(testPlan, 'etf', { balance: 1000 });
    expect(plan.assets.find((a) => a.id === 'etf')!.balance).toBe(1000);
    expect(plan.assets.find((a) => a.id === '3a')).toBe(testPlan.assets[0]);
  });

  it('addPastYear adds the year before the oldest snapshot with zero values', () => {
    const plan = addPastYear(testPlan);
    expect(plan.history.map((s) => s.year)).toEqual([2023, 2024, 2025]);
    expect(plan.history[0]).toEqual({
      year: 2023,
      balances: { '3a': 0, etf: 0, krypto: 0, notgroschen: 0 },
      contributions: { '3a': 0, etf: 0, krypto: 0, notgroschen: 0 },
    });
    expect(addPastYear(plan).history.map((s) => s.year)).toEqual([2022, 2023, 2024, 2025]);
    expect(validatePlan(plan).ok).toBe(true);
  });

  it('addPastYear starts with the previous year when there is no history', () => {
    expect(addPastYear({ ...testPlan, history: [] }).history.map((s) => s.year)).toEqual([2025]);
  });

  it('closeYear records balances and planned contributions as actuals and advances the year', () => {
    const plan = closeYear(testPlan);
    expect(plan.assumptions.currentYear).toBe(2027);
    expect(plan.history.map((s) => s.year)).toEqual([2024, 2025, 2026]);
    expect(plan.history[2]!.balances).toEqual({ '3a': 20000, etf: 15000, krypto: 3000, notgroschen: 15000 });
    expect(plan.history[2]!.contributions).toEqual({ '3a': 6960, etf: 6000, krypto: 1200, notgroschen: 0 });
    expect(validatePlan(plan).ok).toBe(true);
  });
});
