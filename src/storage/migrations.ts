/**
 * Upgrades content written by earlier app versions to the current format.
 * Works on raw JSON before validation, so nothing is silently dropped.
 */

type JsonObject = Record<string, unknown>;

const isObject = (value: unknown): value is JsonObject =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

export const CASH_ASSET_NAME = 'Notgroschen';
const CASH_ASSET_ID = 'notgroschen';

const uniqueId = (base: string, assets: unknown[]): string => {
  const taken = new Set(assets.filter(isObject).map((a) => a.id));
  let id = base;
  for (let n = 2; taken.has(id); n++) id = `${base}-${n}`;
  return id;
};

/**
 * Plan v1 → v2: the fixed emergency fund (`assumptions.emergencyFund`) becomes
 * a cash asset. Past years get the same amount, so all totals stay unchanged.
 * Plans without the field are returned as they are.
 */
export const migratePlan = (raw: unknown): unknown => {
  if (!isObject(raw) || !isObject(raw.assumptions) || !('emergencyFund' in raw.assumptions)) return raw;

  const { emergencyFund, ...assumptions } = raw.assumptions;
  const assets = Array.isArray(raw.assets) ? raw.assets : [];
  const history = Array.isArray(raw.history) ? raw.history : [];
  if (typeof emergencyFund !== 'number' || emergencyFund <= 0) return { ...raw, assumptions };

  const id = uniqueId(CASH_ASSET_ID, assets);
  return {
    ...raw,
    assumptions,
    assets: [
      ...assets,
      { id, name: CASH_ASSET_NAME, category: 'cash', balance: emergencyFund, monthlyContribution: 0, expectedReturn: 0 },
    ],
    history: history.map((snapshot) =>
      isObject(snapshot)
        ? {
            ...snapshot,
            balances: { ...(isObject(snapshot.balances) ? snapshot.balances : {}), [id]: emergencyFund },
            contributions: { ...(isObject(snapshot.contributions) ? snapshot.contributions : {}), [id]: 0 },
          }
        : snapshot,
    ),
  };
};

/** Document format 1 → 2: every revision's plan is migrated. */
export const migrateDocument = (raw: JsonObject): JsonObject => {
  if (raw.formatVersion !== 1 || !Array.isArray(raw.revisions)) return raw;
  return {
    ...raw,
    formatVersion: 2,
    revisions: raw.revisions.map((revision) =>
      isObject(revision) ? { ...revision, plan: migratePlan(revision.plan) } : revision,
    ),
  };
};
