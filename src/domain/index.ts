import type { FinancialPlan } from './plan';
import { projectWealth, type Projection } from './projection';
import { summarizePlan, type PlanSummary } from './summary';
import { runChecks, type CheckResult } from './checks';
import { computePerformance, type Performance } from './returns';

export * from './plan';
export * from './projection';
export * from './summary';
export * from './checks';
export * from './validation';
export * from './planEdits';
export * from './returns';
export * from './wizard';

export interface PlanEvaluation {
  projection: Projection;
  summary: PlanSummary;
  checks: CheckResult[];
  /** Actual returns from the recorded history. */
  performance: Performance;
}

/** Computes all derived figures for a (validated) plan as of the given date. */
export const evaluatePlan = (plan: FinancialPlan, asOf: Date): PlanEvaluation => {
  const projection = projectWealth(plan, asOf);
  const summary = summarizePlan(plan, projection);
  return {
    projection,
    summary,
    checks: runChecks(plan, projection, summary, asOf),
    performance: computePerformance(plan),
  };
};
