import type { FinancialPlan, YearEndSnapshot } from './plan';
import { sum } from './math';

/**
 * Actual returns from the recorded history.
 *
 * A year's return uses the Modified Dietz method: contributions are assumed to
 * flow in evenly over the year and therefore count half towards the capital:
 *
 *   rate = (end − start − contributions) / (start + contributions / 2)
 *
 * The start balance is the previous year's end balance, so a year can only be
 * evaluated if the year before it is recorded as well.
 */

export interface YearResult {
  year: number;
  start: number;
  end: number;
  contributions: number;
  /** Investment gain in CHF: end − start − contributions. */
  gain: number;
  /** Undefined if no capital was invested during the year. */
  rate: number | undefined;
}

export interface PerformanceSummary {
  /** Evaluated years, oldest first. */
  years: YearResult[];
  totalContributions: number;
  totalGain: number;
  /** Geometric mean of the yearly rates; undefined without any rate. */
  averageRate: number | undefined;
}

export interface AssetPerformance extends PerformanceSummary {
  assetId: string;
  name: string;
  expectedReturn: number;
}

export interface Performance {
  /** Years that can be evaluated (previous year recorded), oldest first. */
  evaluatedYears: number[];
  assets: AssetPerformance[];
  /** All assets together. */
  total: PerformanceSummary;
}

interface Flows {
  start: number;
  end: number;
  contributions: number;
}

const yearResult = (year: number, { start, end, contributions }: Flows): YearResult => {
  const gain = end - start - contributions;
  const capital = start + contributions / 2;
  return { year, start, end, contributions, gain, rate: capital > 0 ? gain / capital : undefined };
};

/** Annualized rate from yearly rates (time-weighted, geometrically linked). */
export const averageRate = (rates: readonly (number | undefined)[]): number | undefined => {
  const known = rates.filter((r): r is number => r !== undefined);
  if (known.length === 0) return undefined;
  const growth = known.reduce((product, rate) => product * (1 + rate), 1);
  return growth ** (1 / known.length) - 1;
};

const summarize = (years: YearResult[]): PerformanceSummary => ({
  years,
  totalContributions: sum(years.map((y) => y.contributions)),
  totalGain: sum(years.map((y) => y.gain)),
  averageRate: averageRate(years.map((y) => y.rate)),
});

/** Pairs of consecutive recorded years: [previous year, year]. */
const consecutivePairs = (history: readonly YearEndSnapshot[]): [YearEndSnapshot, YearEndSnapshot][] => {
  const sorted = [...history].sort((a, b) => a.year - b.year);
  return sorted.slice(1).flatMap((current, i) => {
    const previous = sorted[i]!;
    return current.year === previous.year + 1 ? [[previous, current] as [YearEndSnapshot, YearEndSnapshot]] : [];
  });
};

const flowsOf = (assetId: string, previous: YearEndSnapshot, current: YearEndSnapshot): Flows => ({
  start: previous.balances[assetId] ?? 0,
  end: current.balances[assetId] ?? 0,
  contributions: current.contributions[assetId] ?? 0,
});

export const computePerformance = (plan: FinancialPlan): Performance => {
  const pairs = consecutivePairs(plan.history);

  const assets = plan.assets.map((asset): AssetPerformance => ({
    assetId: asset.id,
    name: asset.name,
    expectedReturn: asset.expectedReturn,
    ...summarize(pairs.map(([previous, current]) => yearResult(current.year, flowsOf(asset.id, previous, current)))),
  }));

  const totalYears = pairs.map(([previous, current]) => {
    const flows = plan.assets.map((asset) => flowsOf(asset.id, previous, current));
    return yearResult(current.year, {
      start: sum(flows.map((f) => f.start)),
      end: sum(flows.map((f) => f.end)),
      contributions: sum(flows.map((f) => f.contributions)),
    });
  });

  return { evaluatedYears: pairs.map(([, current]) => current.year), assets, total: summarize(totalYears) };
};
