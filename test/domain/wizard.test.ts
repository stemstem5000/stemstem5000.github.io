import { describe, expect, it } from 'vitest';
import { defaultWizardAnswers, planFromWizard, validatePlan, type WizardAnswers } from '../../src/domain';

const answers = (changes: Partial<WizardAnswers> = {}): WizardAnswers => ({
  ...defaultWizardAnswers(),
  birthYear: 1995,
  monthlyNetSalary: 6000,
  ...changes,
});

describe('planFromWizard', () => {
  it('derives the years and takes over income and assumptions', () => {
    const plan = planFromWizard(answers({ salaryPaymentsPerYear: 13 }), 2026);
    expect(plan.assumptions).toEqual({
      currentYear: 2026,
      retirementYear: 2060,
      monthlyNetSalary: 6000,
      salaryPaymentsPerYear: 13,
      withdrawalRate: 0.04,
      inflation: 0.02,
      statePensionReplacementRate: 0.6,
      targetReplacementRate: 0.8,
    });
    expect(plan.history).toEqual([]);
    expect(validatePlan(plan).ok).toBe(true);
  });

  it('creates assets in the order 3a, investments, emergency fund', () => {
    const plan = planFromWizard(
      answers({
        pillar3a: { balance: 10000, monthlyContribution: 588, expectedReturn: 0.04 },
        investments: [
          { name: ' ETF ', balance: 5000, monthlyContribution: 300, expectedReturn: 0.06 },
          { name: 'Bitcoin', balance: 1000, monthlyContribution: 100, expectedReturn: 0.1 },
        ],
        emergencyFund: { balance: 12000, monthlyContribution: 0, expectedReturn: 0.005 },
      }),
      2026,
    );
    expect(plan.assets.map((a) => [a.id, a.name, a.category])).toEqual([
      ['3a', 'Säule 3a', 'pillar3a'],
      ['anlage-1', 'ETF', 'free'],
      ['anlage-2', 'Bitcoin', 'free'],
      ['notgroschen', 'Notgroschen', 'cash'],
    ]);
    expect(plan.assets[3]).toMatchObject({ balance: 12000, expectedReturn: 0.005 });
    expect(validatePlan(plan).ok).toBe(true);
  });

  it('leaves out an empty emergency fund and a missing pillar 3a', () => {
    expect(planFromWizard(answers(), 2026).assets).toEqual([]);
  });

  it('produces a plan the validator rejects when retirement is not in the future', () => {
    expect(validatePlan(planFromWizard(answers({ birthYear: 1950 }), 2026)).ok).toBe(false);
  });
});
