import type { Asset, FinancialPlan } from './plan';
import { growthFactor, mapValues, safeDivide, sum } from './math';

/**
 * Year-by-year wealth projection.
 *
 * - `actual`:   past years, taken from recorded year-end snapshots
 * - `estimate`: the current year, balance plus the contributions still to come
 * - `forecast`: future years, previous balance compounded plus annual contributions
 */
export type RowKind = 'actual' | 'estimate' | 'forecast';

export interface ProjectionRow {
  year: number;
  kind: RowKind;
  /** Year-end balance per asset id. */
  balances: Record<string, number>;
  /** All invested assets (pillar 3a and free, without cash). */
  invested: number;
  /** Invested assets outside pillar 3a (Säule 3b). */
  investedFree: number;
  /** Cash assets such as the emergency fund. */
  cash: number;
  total: number;
  /** Years until the last projected year (retirement year − 1). */
  yearsToRetirement: number;
  /** This year's balance per asset grown to retirement without further contributions. */
  valueAtRetirement: Record<string, number>;
  valueAtRetirementNominal: number;
  /** `valueAtRetirementNominal` in today's purchasing power. */
  valueAtRetirementReal: number;
  /** Change of `total` vs. previous year (first row: the total itself). */
  totalChange: number;
  /** Planned annual contributions relative to `totalChange` (first row: 1). */
  contributionShareOfChange: number;
  /** Change of `valueAtRetirementNominal` vs. previous year (first row: the value itself). */
  retirementValueChange: number;
  /** valueAtRetirementNominal / target wealth. */
  goalProgress: number;
  /** This year's contribution to the target wealth, as share of the target. */
  goalShare: number;
}

export interface Projection {
  rows: ProjectionRow[];
  /** Total wealth at the end of the last year before retirement. */
  targetWealth: number;
}

type Balances = Record<string, number>;

interface BalanceRow {
  year: number;
  kind: RowKind;
  balances: Balances;
}

/** Months with contributions still outstanding in the current year, including the running month. */
export const remainingContributionMonths = (asOf: Date, currentYear: number): number => {
  const year = asOf.getFullYear();
  if (year < currentYear) return 12;
  if (year > currentYear) return 0;
  return 12 - asOf.getMonth();
};

export const annualContribution = (asset: Asset): number => asset.monthlyContribution * 12;

export const totalAnnualContribution = (assets: readonly Asset[]): number =>
  sum(assets.map(annualContribution));

const balancesFrom = (assets: readonly Asset[], valueOf: (asset: Asset) => number): Balances =>
  Object.fromEntries(assets.map((asset) => [asset.id, valueOf(asset)]));

const buildBalanceRows = (plan: FinancialPlan, asOf: Date): BalanceRow[] => {
  const { assets, history, assumptions } = plan;
  const { currentYear, retirementYear } = assumptions;

  const actualRows: BalanceRow[] = [...history]
    .filter((snapshot) => snapshot.year < currentYear)
    .sort((a, b) => a.year - b.year)
    .map((snapshot) => ({
      year: snapshot.year,
      kind: 'actual',
      balances: balancesFrom(assets, (asset) => snapshot.balances[asset.id] ?? 0),
    }));

  const months = remainingContributionMonths(asOf, currentYear);
  const rows: BalanceRow[] = [
    ...actualRows,
    {
      year: currentYear,
      kind: 'estimate',
      balances: balancesFrom(assets, (asset) => asset.balance + months * asset.monthlyContribution),
    },
  ];

  for (let year = currentYear + 1; year < retirementYear; year++) {
    const previous = rows[rows.length - 1]!.balances;
    rows.push({
      year,
      kind: 'forecast',
      balances: balancesFrom(
        assets,
        (asset) => previous[asset.id]! * (1 + asset.expectedReturn) + annualContribution(asset),
      ),
    });
  }
  return rows;
};

export const projectWealth = (plan: FinancialPlan, asOf: Date): Projection => {
  const { assets, assumptions } = plan;
  const { currentYear, retirementYear, inflation } = assumptions;
  const lastYear = retirementYear - 1;
  const assetById = new Map(assets.map((asset) => [asset.id, asset]));
  const idsWhere = (category: Asset['category']) => assets.filter((a) => a.category === category).map((a) => a.id);
  const freeAssetIds = idsWhere('free');
  const cashAssetIds = idsWhere('cash');
  const realDiscount = growthFactor(inflation, retirementYear - currentYear);
  const plannedContribution = totalAnnualContribution(assets);

  const balanceRows = buildBalanceRows(plan, asOf);
  const finalBalances = balanceRows[balanceRows.length - 1]!.balances;
  const targetWealth = sum(Object.values(finalBalances));

  const rows: ProjectionRow[] = [];
  for (const { year, kind, balances } of balanceRows) {
    const previous = rows[rows.length - 1];
    const isFirst = previous === undefined;
    const yearsToRetirement = lastYear - year;

    const total = sum(Object.values(balances));
    const cash = sum(cashAssetIds.map((id) => balances[id]!));
    const invested = total - cash;
    const valueAtRetirement = mapValues(
      balances,
      (balance, id) => balance * growthFactor(assetById.get(id)!.expectedReturn, yearsToRetirement),
    );
    const valueAtRetirementNominal = sum(Object.values(valueAtRetirement));
    const totalChange = isFirst ? total : total - previous.total;
    const retirementValueChange = isFirst
      ? valueAtRetirementNominal
      : valueAtRetirementNominal - previous.valueAtRetirementNominal;

    rows.push({
      year,
      kind,
      balances,
      invested,
      investedFree: sum(freeAssetIds.map((id) => balances[id]!)),
      cash,
      total,
      yearsToRetirement,
      valueAtRetirement,
      valueAtRetirementNominal,
      valueAtRetirementReal: valueAtRetirementNominal / realDiscount,
      totalChange,
      contributionShareOfChange: isFirst ? 1 : safeDivide(plannedContribution, totalChange),
      retirementValueChange,
      goalProgress: safeDivide(valueAtRetirementNominal, targetWealth),
      goalShare: safeDivide(retirementValueChange, targetWealth),
    });
  }

  return { rows, targetWealth };
};
