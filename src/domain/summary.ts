import type { Asset, FinancialPlan } from './plan';
import type { Projection } from './projection';
import { annualContribution, totalAnnualContribution } from './projection';
import { growthFactor, safeDivide, sum } from './math';

/** Key figures of a plan: wealth, pension, savings and per-asset shares. */
export interface AssetSummary {
  assetId: string;
  name: string;
  currentBalance: number;
  yearEndEstimate: number;
  valueAtRetirement: number;
  annualContribution: number;
  shareOfContributions: number;
  shareOfCurrentWealth: number;
  shareAtRetirement: number;
  /** Projected unit price at retirement, if the asset has a unit price. */
  unitPriceAtRetirement?: number;
}

export interface WealthSummary {
  /** Everything including cash. */
  current: number;
  /** All invested assets (pillar 3a and free), without cash. */
  currentInvested: number;
  currentExcludingPillar3a: number;
  currentFreeInvested: number;
  /** Share of current wealth that is freely available (not in pillar 3a). */
  availableShare: number;
  atRetirementNominal: number;
  atRetirementReal: number;
}

export interface PensionSummary {
  /** Monthly income from own wealth (real), based on the withdrawal rate. */
  ownMonthly: number;
  /** Monthly AHV + Pensionskasse. */
  stateMonthly: number;
  totalMonthly: number;
  requiredMonthly: number;
  /** Positive: more than required; negative: pension gap per month. */
  surplusMonthly: number;
  totalAnnual: number;
  /** Whether the total pension covers the required income. */
  gapClosed: boolean;
  /**
   * Additional wealth at retirement (in today's money) that would close the gap
   * at the given withdrawal rate; 0 if there is no gap.
   */
  missingCapitalReal: number;
}

export interface SavingsSummary {
  annual: number;
  monthly: number;
  /** Monthly savings relative to the monthly net salary. */
  rate: number;
  annualNetSalary: number;
}

export interface PlanSummary {
  wealth: WealthSummary;
  pension: PensionSummary;
  savings: SavingsSummary;
  assets: AssetSummary[];
}

export const summarizePlan = (plan: FinancialPlan, projection: Projection): PlanSummary => {
  const { assets, assumptions: a } = plan;
  const yearsUntilRetirement = a.retirementYear - a.currentYear;
  const estimateRow = projection.rows.find((row) => row.kind === 'estimate')!;
  const finalRow = projection.rows[projection.rows.length - 1]!;

  const balanceOf = (category: Asset['category']) =>
    sum(assets.filter((x) => x.category === category).map((x) => x.balance));
  const current = sum(assets.map((asset) => asset.balance));
  const pillar3a = balanceOf('pillar3a');
  const invested = current - balanceOf('cash');
  const atRetirementNominal = projection.targetWealth;
  const atRetirementReal = atRetirementNominal / growthFactor(a.inflation, yearsUntilRetirement);

  const savingsAnnual = totalAnnualContribution(assets);
  const ownMonthly = (atRetirementReal * a.withdrawalRate) / 12;
  const stateMonthly = a.monthlyNetSalary * a.statePensionReplacementRate;
  const requiredMonthly = a.monthlyNetSalary * a.targetReplacementRate;

  return {
    wealth: {
      current,
      currentInvested: invested,
      currentExcludingPillar3a: current - pillar3a,
      currentFreeInvested: invested - pillar3a,
      availableShare: safeDivide(current - pillar3a, current),
      atRetirementNominal,
      atRetirementReal,
    },
    pension: {
      ownMonthly,
      stateMonthly,
      totalMonthly: ownMonthly + stateMonthly,
      requiredMonthly,
      surplusMonthly: ownMonthly + stateMonthly - requiredMonthly,
      totalAnnual: ownMonthly * 12 + stateMonthly * a.salaryPaymentsPerYear,
      gapClosed: ownMonthly + stateMonthly >= requiredMonthly,
      missingCapitalReal: safeDivide(Math.max(0, requiredMonthly - ownMonthly - stateMonthly) * 12, a.withdrawalRate),
    },
    savings: {
      annual: savingsAnnual,
      monthly: savingsAnnual / 12,
      rate: safeDivide(savingsAnnual / 12, a.monthlyNetSalary),
      annualNetSalary: a.monthlyNetSalary * a.salaryPaymentsPerYear,
    },
    assets: assets.map((asset) => ({
      assetId: asset.id,
      name: asset.name,
      currentBalance: asset.balance,
      yearEndEstimate: estimateRow.balances[asset.id]!,
      valueAtRetirement: finalRow.balances[asset.id]!,
      annualContribution: annualContribution(asset),
      shareOfContributions: safeDivide(annualContribution(asset), savingsAnnual),
      shareOfCurrentWealth: safeDivide(asset.balance, current),
      shareAtRetirement: safeDivide(finalRow.balances[asset.id]!, atRetirementNominal),
      ...(asset.unitPrice !== undefined && {
        unitPriceAtRetirement:
          asset.unitPrice * growthFactor(asset.expectedReturn, yearsUntilRetirement),
      }),
    })),
  };
};
