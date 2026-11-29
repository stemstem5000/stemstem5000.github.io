import type { Asset, FinancialPlan } from './plan';
import { DEFAULT_PENSION_ASSUMPTIONS } from './planEdits';

/**
 * Answers of the guided setup for a new client, turned into a plan.
 * The current year comes from the clock; the retirement year from birth year and age.
 */

export interface SavingsAnswer {
  balance: number;
  monthlyContribution: number;
  /** Expected annual return (or interest) as a fraction. */
  expectedReturn: number;
}

export interface InvestmentAnswer extends SavingsAnswer {
  name: string;
}

export interface WizardAnswers {
  birthYear: number;
  retirementAge: number;
  monthlyNetSalary: number;
  salaryPaymentsPerYear: number;
  emergencyFund: SavingsAnswer;
  /** Undefined if there is no pillar 3a. */
  pillar3a: SavingsAnswer | undefined;
  investments: InvestmentAnswer[];
  withdrawalRate: number;
  inflation: number;
  statePensionReplacementRate: number;
  targetReplacementRate: number;
}

export const DEFAULT_RETIREMENT_AGE = 65;

export const defaultWizardAnswers = (): Pick<
  WizardAnswers,
  'retirementAge' | 'salaryPaymentsPerYear' | 'emergencyFund' | 'pillar3a' | 'investments' | keyof typeof DEFAULT_PENSION_ASSUMPTIONS
> => ({
  retirementAge: DEFAULT_RETIREMENT_AGE,
  salaryPaymentsPerYear: 12,
  emergencyFund: { balance: 0, monthlyContribution: 0, expectedReturn: 0 },
  pillar3a: undefined,
  investments: [],
  ...DEFAULT_PENSION_ASSUMPTIONS,
});

export const retirementYearOf = (answers: Pick<WizardAnswers, 'birthYear' | 'retirementAge'>): number =>
  answers.birthYear + answers.retirementAge;

const hasMoney = (savings: SavingsAnswer): boolean => savings.balance > 0 || savings.monthlyContribution > 0;

export const planFromWizard = (answers: WizardAnswers, currentYear: number): FinancialPlan => {
  const assets: Asset[] = [];
  if (answers.pillar3a) {
    assets.push({ id: '3a', name: 'Säule 3a', category: 'pillar3a', ...answers.pillar3a });
  }
  answers.investments.forEach((investment, index) => {
    assets.push({ id: `anlage-${index + 1}`, category: 'free', ...investment, name: investment.name.trim() });
  });
  if (hasMoney(answers.emergencyFund)) {
    assets.push({ id: 'notgroschen', name: 'Notgroschen', category: 'cash', ...answers.emergencyFund });
  }

  return {
    assumptions: {
      currentYear,
      retirementYear: retirementYearOf(answers),
      monthlyNetSalary: answers.monthlyNetSalary,
      salaryPaymentsPerYear: answers.salaryPaymentsPerYear,
      withdrawalRate: answers.withdrawalRate,
      inflation: answers.inflation,
      statePensionReplacementRate: answers.statePensionReplacementRate,
      targetReplacementRate: answers.targetReplacementRate,
    },
    assets,
    history: [],
  };
};
