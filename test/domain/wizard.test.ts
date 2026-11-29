import { describe, expect, it } from 'vitest';
import {
  budgetFromWizard,
  comparePots,
  modelById,
  monthlyIncome,
  recommendModel,
  SPLIT_MODELS,
  suggestLifestyle,
  suggestSavings,
  summarizeBudget,
  total,
  validateBudget,
  type WizardAnswers,
} from '../../src/domain';

const answers: WizardAnswers = {
  monthlySalary: 6000,
  salaryPaymentsPerYear: 13,
  otherIncome: 0,
  fixed: { housing: 1600, healthInsurance: 350, taxes: 500, groceries: 500, mobility: 90, communication: 60, insurance: 30 },
  modelId: 'classic',
  savings: { emergencyFund: 0, pillar3a: 600, investing: 700 },
  lifestyle: { holidays: 400, clothes: 150, gifts: 80, unexpected: 200, leisure: 300, eatingOut: 300 },
};

describe('split models', () => {
  it('have shares that add up to 100 %', () => {
    for (const m of SPLIT_MODELS) expect(m.shares.needs + m.shares.wants + m.shares.savings).toBeCloseTo(1);
  });

  it('recommends the high-fixed-costs model above 55 % fixed costs', () => {
    expect(recommendModel(0.5)).toBe('classic');
    expect(recommendModel(0.6)).toBe('highFixed');
  });
});

describe('suggestions', () => {
  it('spreads a 13th salary over 12 months', () => {
    expect(monthlyIncome(answers)).toBe(6500);
  });

  it('suggests savings matching the model share, emergency fund first', () => {
    const s = suggestSavings(modelById('classic'), 6500, false);
    expect(total(s)).toBe(1300);
    expect(s.emergencyFund).toBe(650);
    expect(s.pillar3a).toBeLessThanOrEqual(600);
    expect(suggestSavings(modelById('classic'), 6500, true).emergencyFund).toBe(0);
  });

  it('splits the remaining amount completely', () => {
    expect(total(suggestLifestyle(1234))).toBe(1234);
    expect(total(suggestLifestyle(-50))).toBe(0);
  });
});

describe('budgetFromWizard', () => {
  it('builds a valid budget with the entered amounts', () => {
    const budget = budgetFromWizard(answers);
    expect(validateBudget(budget).ok).toBe(true);
    expect(budget.categories.map((c) => c.name)).toEqual(['Fixkosten', 'Sparen & Vorsorge', 'Rückstellungen', 'Freizeit & Lebensstil']);
    // Zero amounts are left out.
    expect(budget.categories[1]!.items.map((i) => i.name)).toEqual(['Säule 3a', 'Anlegen']);
    const summary = summarizeBudget(budget);
    expect(summary.income).toBe(6500);
    expect(summary.expenses).toBe(total(answers.fixed) + total(answers.savings) + total(answers.lifestyle));
  });

  it('compares the pots with the model', () => {
    const [needs, wants, savings] = comparePots(answers);
    expect(needs!.actual).toBe(3130);
    expect(needs!.target).toBe(3250);
    expect(wants!.targetShare).toBe(0.3);
    expect(savings!.actualShare).toBeCloseTo(0.2);
  });
});
