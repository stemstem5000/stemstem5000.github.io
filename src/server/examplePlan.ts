import type { FinancialPlan } from '../domain';

/** Fictional example plan, used when no personal seed file exists. */
export const examplePlan: FinancialPlan = {
  assumptions: {
    currentYear: new Date().getFullYear(),
    retirementYear: new Date().getFullYear() + 30,
    emergencyFund: 15_000,
    monthlyNetSalary: 6_000,
    salaryPaymentsPerYear: 13,
    withdrawalRate: 0.04,
    inflation: 0.02,
    statePensionReplacementRate: 0.6,
    targetReplacementRate: 0.8,
  },
  assets: [
    { id: '3a', name: 'Säule 3a', category: 'pillar3a', balance: 20_000, monthlyContribution: 580, expectedReturn: 0.05 },
    { id: 'etf', name: 'ETF', category: 'free', balance: 15_000, monthlyContribution: 500, expectedReturn: 0.06 },
    { id: 'krypto', name: 'Krypto', category: 'free', balance: 3_000, monthlyContribution: 100, expectedReturn: 0.1, unitPrice: 80_000 },
  ],
  history: [],
};
