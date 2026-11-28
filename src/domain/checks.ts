import type { FinancialPlan } from './plan';
import type { Projection } from './projection';
import type { PlanSummary } from './summary';
import { approximatelyEqual, sum } from './math';

/**
 * Consistency checks on computed results (replaces the "Kontrolle" cells B3:D3).
 * `integrity` checks guard the calculation itself; `goal` checks evaluate the plan.
 */
export type CheckKind = 'integrity' | 'goal';

export interface CheckResult {
  id: string;
  kind: CheckKind;
  label: string;
  passed: boolean;
  detail: string;
}

const formatPercent = (value: number): string => `${(value * 100).toFixed(2)} %`;
const formatChf = (value: number): string => `CHF ${Math.round(value).toLocaleString('de-CH')}`;

export const runChecks = (
  plan: FinancialPlan,
  projection: Projection,
  summary: PlanSummary,
  asOf: Date,
): CheckResult[] => {
  const { rows, targetWealth } = projection;
  const finalRow = rows[rows.length - 1]!;
  const cash = plan.assumptions.emergencyFund;

  const goalShareSum = sum(rows.map((row) => row.goalShare));
  const retirementValueSum = sum(rows.map((row) => row.retirementValueChange)) + cash;
  const { totalMonthly, requiredMonthly } = summary.pension;

  return [
    {
      id: 'goal-shares-sum-to-one',
      kind: 'integrity',
      label: 'Kontrolle Ziel: Zielanteile ergeben 100 %',
      // Without any target wealth there is nothing to distribute.
      passed: targetWealth === 0 || Math.round(goalShareSum * 100) / 100 === 1,
      detail: `Summe der Zielanteile: ${formatPercent(goalShareSum)}`,
    },
    {
      id: 'retirement-changes-match-target',
      kind: 'integrity',
      label: 'Kontrolle Vermögen: Zuwächse ergeben Zielvermögen',
      passed: approximatelyEqual(retirementValueSum, targetWealth),
      detail: `${formatChf(retirementValueSum)} vs. ${formatChf(targetWealth)}`,
    },
    {
      id: 'final-year-has-no-remaining-growth',
      kind: 'integrity',
      label: 'Letztes Jahr: Projektion entspricht Endbestand',
      passed: approximatelyEqual(finalRow.valueAtRetirementNominal + cash, targetWealth),
      detail: `${formatChf(finalRow.valueAtRetirementNominal + cash)} vs. ${formatChf(targetWealth)}`,
    },
    {
      id: 'current-year-matches-date',
      kind: 'integrity',
      label: 'Aktuelles Jahr entspricht heutigem Datum',
      passed: plan.assumptions.currentYear === asOf.getFullYear(),
      detail: `Plan: ${plan.assumptions.currentYear}, heute: ${asOf.getFullYear()}`,
    },
    {
      id: 'pension-gap-closed',
      kind: 'goal',
      label: 'Lücke geschlossen: Rente deckt Bedarf',
      passed: totalMonthly >= requiredMonthly,
      detail: `${formatChf(totalMonthly)} / Monat vs. Bedarf ${formatChf(requiredMonthly)}`,
    },
  ];
};
