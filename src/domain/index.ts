import type { Budget } from './budget';
import { buildFlow, type Flow } from './flow';
import { runChecks, type CheckResult } from './checks';
import { summarizeBudget, type BudgetSummary } from './summary';

export * from './budget';
export * from './budgetEdits';
export * from './checks';
export * from './finanzflussImport';
export * from './flow';
export * from './summary';
export * from './validation';

export interface BudgetEvaluation {
  summary: BudgetSummary;
  flow: Flow;
  checks: CheckResult[];
}

/** Computes all derived figures for a (validated) budget. */
export const evaluateBudget = (budget: Budget): BudgetEvaluation => {
  const summary = summarizeBudget(budget);
  return { summary, flow: buildFlow(budget, summary), checks: runChecks(summary) };
};
