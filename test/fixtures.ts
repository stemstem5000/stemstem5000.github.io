import type { FinancialPlan } from '../src/domain';

/** Fixed, fictional plan for deterministic tests. */
export const testPlan: FinancialPlan = {
  assumptions: {
    currentYear: 2026,
    retirementYear: 2056,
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
    { id: 'notgroschen', name: 'Notgroschen', category: 'cash', balance: 15_000, monthlyContribution: 0, expectedReturn: 0 },
  ],
  history: [
    { year: 2024, balances: { '3a': 6_000, etf: 3_000, krypto: 500 }, contributions: { '3a': 6_000, etf: 3_000, krypto: 500 } },
    { year: 2025, balances: { '3a': 14_000, etf: 9_000, krypto: 1_500 }, contributions: { '3a': 7_000, etf: 5_500, krypto: 1_200 } },
  ],
};
