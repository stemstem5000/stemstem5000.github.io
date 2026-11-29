import type { Asset, Assumptions, FinancialPlan } from './plan';

/**
 * Immutable edit operations on a plan. They keep cross-references consistent
 * (e.g. removing an asset also removes it from all snapshots).
 */

/** Common starting values for the general assumptions; users adjust them. */
export const DEFAULT_PENSION_ASSUMPTIONS = {
  withdrawalRate: 0.04,
  inflation: 0.02,
  statePensionReplacementRate: 0.6,
  targetReplacementRate: 0.8,
} as const satisfies Partial<Assumptions>;

/** Default horizon for a new plan until the user enters a retirement year. */
const DEFAULT_YEARS_TO_RETIREMENT = 30;

/**
 * A new plan without any personal data: no assets, no history, all amounts zero.
 * Only general assumptions (rates, salary count) carry common default values.
 */
export const createEmptyPlan = (currentYear: number): FinancialPlan => ({
  assumptions: {
    ...DEFAULT_PENSION_ASSUMPTIONS,
    currentYear,
    retirementYear: currentYear + DEFAULT_YEARS_TO_RETIREMENT,
    monthlyNetSalary: 0,
    salaryPaymentsPerYear: 12,
  },
  assets: [],
  history: [],
});

export const updateAssumption = <K extends keyof Assumptions>(
  plan: FinancialPlan,
  key: K,
  value: Assumptions[K],
): FinancialPlan => ({ ...plan, assumptions: { ...plan.assumptions, [key]: value } });

export const updateAsset = (plan: FinancialPlan, id: string, changes: Partial<Omit<Asset, 'id'>>): FinancialPlan => ({
  ...plan,
  assets: plan.assets.map((asset) => (asset.id === id ? { ...asset, ...changes } : asset)),
});

const nextAssetId = (plan: FinancialPlan): string => {
  const ids = new Set(plan.assets.map((asset) => asset.id));
  let n = plan.assets.length + 1;
  while (ids.has(`asset-${n}`)) n++;
  return `asset-${n}`;
};

export const addAsset = (plan: FinancialPlan): FinancialPlan => ({
  ...plan,
  assets: [
    ...plan.assets,
    { id: nextAssetId(plan), name: 'Neue Anlage', category: 'free', balance: 0, monthlyContribution: 0, expectedReturn: 0.05 },
  ],
});

export const removeAsset = (plan: FinancialPlan, id: string): FinancialPlan => ({
  ...plan,
  assets: plan.assets.filter((asset) => asset.id !== id),
  history: plan.history.map((snapshot) => {
    const { [id]: _balance, ...balances } = snapshot.balances;
    const { [id]: _contribution, ...contributions } = snapshot.contributions;
    return { ...snapshot, balances, contributions };
  }),
});

export const setSnapshotBalance = (plan: FinancialPlan, year: number, assetId: string, value: number): FinancialPlan => ({
  ...plan,
  history: plan.history.map((snapshot) =>
    snapshot.year === year ? { ...snapshot, balances: { ...snapshot.balances, [assetId]: value } } : snapshot,
  ),
});

export const setSnapshotContribution = (plan: FinancialPlan, year: number, assetId: string, value: number): FinancialPlan => ({
  ...plan,
  history: plan.history.map((snapshot) =>
    snapshot.year === year
      ? { ...snapshot, contributions: { ...snapshot.contributions, [assetId]: value } }
      : snapshot,
  ),
});

const perAsset = (plan: FinancialPlan, valueOf: (asset: Asset) => number): Record<string, number> =>
  Object.fromEntries(plan.assets.map((asset) => [asset.id, valueOf(asset)]));

/** The year a new past snapshot gets: the one before the oldest recorded year. */
export const nextPastYear = (plan: FinancialPlan): number =>
  Math.min(plan.assumptions.currentYear, ...plan.history.map((s) => s.year)) - 1;

/** Adds the next earlier year with all balances and contributions at zero, in chronological order. */
export const addPastYear = (plan: FinancialPlan): FinancialPlan => {
  const snapshot = {
    year: nextPastYear(plan),
    balances: perAsset(plan, () => 0),
    contributions: perAsset(plan, () => 0),
  };
  return { ...plan, history: [snapshot, ...plan.history].sort((a, b) => a.year - b.year) };
};

export const removeSnapshot = (plan: FinancialPlan, year: number): FinancialPlan => ({
  ...plan,
  history: plan.history.filter((snapshot) => snapshot.year !== year),
});

/**
 * Year-end closing: records the current balances as actual values of the
 * current year and moves the plan to the next year. Contributions are
 * prefilled with the planned savings of the year and can be corrected.
 */
export const closeYear = (plan: FinancialPlan): FinancialPlan => {
  const { currentYear } = plan.assumptions;
  const snapshot = {
    year: currentYear,
    balances: perAsset(plan, (asset) => asset.balance),
    contributions: perAsset(plan, (asset) => asset.monthlyContribution * 12),
  };
  return {
    ...plan,
    assumptions: { ...plan.assumptions, currentYear: currentYear + 1 },
    history: [...plan.history.filter((s) => s.year !== currentYear), snapshot].sort((a, b) => a.year - b.year),
  };
};
