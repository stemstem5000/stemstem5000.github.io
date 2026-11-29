import { describe, expect, it } from 'vitest';
import { createEmptyPlan, evaluatePlan, remainingContributionMonths, type FinancialPlan } from '../../src/domain';

const simplePlan: FinancialPlan = {
  assumptions: {
    currentYear: 2026,
    retirementYear: 2029,
    monthlyNetSalary: 5000,
    salaryPaymentsPerYear: 12,
    withdrawalRate: 0.04,
    inflation: 0,
    statePensionReplacementRate: 0.5,
    targetReplacementRate: 0.8,
  },
  assets: [
    { id: 'a', name: 'A', category: 'free', balance: 1000, monthlyContribution: 100, expectedReturn: 0.1 },
    { id: 'cash', name: 'Notgroschen', category: 'cash', balance: 1000, monthlyContribution: 0, expectedReturn: 0 },
  ],
  history: [],
};

describe('remainingContributionMonths', () => {
  it('counts the running month', () => {
    expect(remainingContributionMonths(new Date(2026, 0, 15), 2026)).toBe(12);
    expect(remainingContributionMonths(new Date(2026, 10, 27), 2026)).toBe(2);
    expect(remainingContributionMonths(new Date(2026, 11, 31), 2026)).toBe(1);
  });

  it('handles dates outside the current year', () => {
    expect(remainingContributionMonths(new Date(2025, 5, 1), 2026)).toBe(12);
    expect(remainingContributionMonths(new Date(2027, 5, 1), 2026)).toBe(0);
  });
});

describe('projectWealth', () => {
  const asOf = new Date(2026, 11, 1); // one contribution month left
  const { projection, checks } = evaluatePlan(simplePlan, asOf);

  it('starts at the current year without history and ends before retirement', () => {
    expect(projection.rows.map((r) => [r.year, r.kind])).toEqual([
      [2026, 'estimate'],
      [2027, 'forecast'],
      [2028, 'forecast'],
    ]);
  });

  it('compounds and adds annual contributions', () => {
    const balances = projection.rows.map((r) => r.balances.a!);
    expect(balances[0]).toBe(1100);
    expect(balances[1]).toBeCloseTo(1100 * 1.1 + 1200, 10);
    expect(balances[2]).toBeCloseTo((1100 * 1.1 + 1200) * 1.1 + 1200, 10);
    expect(projection.targetWealth).toBeCloseTo(balances[2]! + 1000, 10);
  });

  it('passes all integrity checks', () => {
    expect(checks.filter((c) => c.kind === 'integrity' && !c.passed)).toEqual([]);
  });

  it('treats assets missing in a snapshot as zero', () => {
    const plan = { ...simplePlan, history: [{ year: 2025, balances: {}, contributions: {} }] };
    expect(evaluatePlan(plan, asOf).projection.rows[0]!.balances).toEqual({ a: 0, cash: 0 });
  });

  it('reports an unmet pension goal', () => {
    const plan = { ...simplePlan, assumptions: { ...simplePlan.assumptions, statePensionReplacementRate: 0 } };
    const gap = evaluatePlan(plan, asOf).checks.find((c) => c.id === 'pension-gap-closed')!;
    expect(gap.passed).toBe(false);
  });
});

describe('empty plan', () => {
  it('evaluates to zero and passes all checks', () => {
    const { projection, summary, checks } = evaluatePlan(createEmptyPlan(2026), new Date(2026, 10, 28));
    expect(projection.rows).toHaveLength(30);
    expect(projection.targetWealth).toBe(0);
    expect(summary.wealth.current).toBe(0);
    expect(summary.savings.rate).toBe(0);
    expect(checks.filter((c) => !c.passed)).toEqual([]);
  });
});

describe('wealth summary', () => {
  it('separates invested assets from the cash reserve', () => {
    const plan: FinancialPlan = {
      ...simplePlan,
      assets: [
        ...simplePlan.assets,
        { id: 'p', name: '3a', category: 'pillar3a', balance: 500, monthlyContribution: 0, expectedReturn: 0 },
      ],
    };
    const { wealth } = evaluatePlan(plan, new Date(2026, 11, 1)).summary;
    expect(wealth).toMatchObject({
      current: 2500, // 1'000 + 500 + cash 1'000
      currentInvested: 1500,
      currentExcludingPillar3a: 2000,
      currentFreeInvested: 1000,
    });
  });
});

describe('pension gap', () => {
  const asOf = new Date(2026, 11, 1);
  const withState = (rate: number) => ({ ...simplePlan, assumptions: { ...simplePlan.assumptions, statePensionReplacementRate: rate } });

  it('reports the missing capital that would close the gap', () => {
    const { pension } = evaluatePlan(withState(0), asOf).summary;
    expect(pension.gapClosed).toBe(false);
    // the monthly gap, as a yearly amount, divided by the withdrawal rate
    expect(pension.missingCapitalReal).toBeCloseTo((-pension.surplusMonthly * 12) / 0.04, 6);
  });

  it('has no missing capital when the gap is closed', () => {
    const { pension } = evaluatePlan(withState(1), asOf).summary;
    expect(pension.gapClosed).toBe(true);
    expect(pension.missingCapitalReal).toBe(0);
  });
});
