import { describe, expect, it } from 'vitest';
import { averageRate, computePerformance, type FinancialPlan } from '../../src/domain';
import { testPlan } from '../fixtures';

const withHistory = (history: FinancialPlan['history']): FinancialPlan => ({ ...testPlan, history });

describe('computePerformance', () => {
  it('computes the Modified Dietz return per asset and year', () => {
    // fixture: 3a 6'000 → 14'000 with 7'000 paid in: (14000 − 6000 − 7000) / (6000 + 3500)
    const { evaluatedYears, assets } = computePerformance(testPlan);
    expect(evaluatedYears).toEqual([2025]);
    const pillar = assets.find((a) => a.assetId === '3a')!;
    expect(pillar.years).toEqual([{ year: 2025, start: 6000, end: 14000, contributions: 7000, gain: 1000, rate: 1000 / 9500 }]);
    expect(pillar.expectedReturn).toBe(0.05);
  });

  it('adds up all assets for the total', () => {
    const { total } = computePerformance(testPlan);
    // start 9'500, end 24'500, contributions 13'700 → gain 1'300
    expect(total.years[0]).toMatchObject({ start: 9500, end: 24500, contributions: 13700, gain: 1300 });
    expect(total.years[0]!.rate).toBeCloseTo(1300 / (9500 + 6850), 12);
    expect(total.totalGain).toBe(1300);
  });

  it('handles withdrawals and losses', () => {
    const plan = withHistory([
      { year: 2024, balances: { etf: 10000 }, contributions: {} },
      { year: 2025, balances: { etf: 8000 }, contributions: { etf: -1000 } },
    ]);
    const etf = computePerformance(plan).assets.find((a) => a.assetId === 'etf')!;
    expect(etf.years[0]).toMatchObject({ gain: -1000, rate: -1000 / 9500 });
  });

  it('skips years whose previous year is not recorded', () => {
    const plan = withHistory([
      { year: 2021, balances: { etf: 1 }, contributions: {} },
      { year: 2023, balances: { etf: 2 }, contributions: {} },
      { year: 2024, balances: { etf: 3 }, contributions: {} },
    ]);
    expect(computePerformance(plan).evaluatedYears).toEqual([2024]);
  });

  it('has no rate without invested capital', () => {
    const plan = withHistory([
      { year: 2024, balances: {}, contributions: {} },
      { year: 2025, balances: {}, contributions: {} },
    ]);
    const etf = computePerformance(plan).assets.find((a) => a.assetId === 'etf')!;
    expect(etf.years[0]!.rate).toBeUndefined();
    expect(etf.averageRate).toBeUndefined();
  });

  it('evaluates nothing with fewer than two recorded years', () => {
    const performance = computePerformance(withHistory([testPlan.history[1]!]));
    expect(performance.evaluatedYears).toEqual([]);
    expect(performance.total).toEqual({ years: [], totalContributions: 0, totalGain: 0, averageRate: undefined });
  });
});

describe('averageRate', () => {
  it('links yearly rates geometrically', () => {
    expect(averageRate([0.1, -0.1])).toBeCloseTo(Math.sqrt(1.1 * 0.9) - 1, 12);
    expect(averageRate([0.05, undefined, 0.05])).toBeCloseTo(0.05, 12);
    expect(averageRate([])).toBeUndefined();
  });
});
