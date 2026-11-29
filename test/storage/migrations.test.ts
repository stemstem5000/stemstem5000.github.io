import { describe, expect, it } from 'vitest';
import { evaluatePlan, validatePlan } from '../../src/domain';
import { migrateDocument, migratePlan } from '../../src/storage/migrations';
import { parseDocument } from '../../src/storage/planDocument';

/** A plan as written by app versions with a fixed emergency fund. */
const planV1 = {
  assumptions: {
    currentYear: 2026, retirementYear: 2036, emergencyFund: 10_000, monthlyNetSalary: 6000, salaryPaymentsPerYear: 13,
    withdrawalRate: 0.04, inflation: 0.02, statePensionReplacementRate: 0.6, targetReplacementRate: 0.8,
  },
  assets: [{ id: 'etf', name: 'ETF', category: 'free', balance: 20_000, monthlyContribution: 500, expectedReturn: 0.06 }],
  history: [{ year: 2025, balances: { etf: 15_000 } }],
};

const migrated = () => {
  const result = validatePlan(migratePlan(planV1));
  if (!result.ok) throw new Error(JSON.stringify(result.issues));
  return result.plan;
};

describe('migratePlan (v1 → v2)', () => {
  it('turns the emergency fund into a cash asset, also in past years', () => {
    const plan = migrated();
    expect(plan.assets[1]).toEqual({
      id: 'notgroschen', name: 'Notgroschen', category: 'cash', balance: 10_000, monthlyContribution: 0, expectedReturn: 0,
    });
    expect(plan.history[0]).toEqual({ year: 2025, balances: { etf: 15_000, notgroschen: 10_000 }, contributions: { notgroschen: 0 } });
    expect('emergencyFund' in plan.assumptions).toBe(false);
  });

  it('keeps all totals unchanged', () => {
    const { summary, projection, checks } = evaluatePlan(migrated(), new Date(2026, 10, 29));
    expect(summary.wealth.current).toBe(30_000);
    expect(summary.wealth.currentInvested).toBe(20_000);
    expect(projection.rows[0]!.total).toBe(25_000); // 2025: 15'000 + 10'000 as before
    expect(projection.rows.every((row) => row.cash === 10_000)).toBe(true);
    expect(checks.filter((c) => c.kind === 'integrity' && !c.passed)).toEqual([]);
  });

  it('drops a zero emergency fund without adding an asset', () => {
    const plan = migratePlan({ ...planV1, assumptions: { ...planV1.assumptions, emergencyFund: 0 } }) as typeof planV1;
    expect(plan.assets).toHaveLength(1);
    expect('emergencyFund' in plan.assumptions).toBe(false);
  });

  it('avoids id collisions and leaves current plans untouched', () => {
    const taken = { ...planV1, assets: [...planV1.assets, { ...planV1.assets[0]!, id: 'notgroschen' }] };
    expect((migratePlan(taken) as typeof planV1).assets[2]!.id).toBe('notgroschen-2');
    const current = migrated();
    expect(migratePlan(current)).toBe(current);
  });
});

describe('documents of format 1', () => {
  const docV1 = {
    format: 'finanzapp-plan',
    formatVersion: 1,
    name: 'Anna',
    revisions: [{ version: 1, savedAt: '2026-11-28T10:00:00.000Z', note: '', plan: planV1 }],
  };

  it('are upgraded to format 2 when opened', () => {
    const doc = parseDocument(JSON.stringify(docV1), 'Anna.json', new Date());
    expect(doc.formatVersion).toBe(2);
    expect(doc.revisions[0]!.plan.assets.map((a) => a.id)).toEqual(['etf', 'notgroschen']);
  });

  it('migrate every revision and nothing else', () => {
    expect(migrateDocument({ ...docV1, formatVersion: 2 })).toEqual({ ...docV1, formatVersion: 2 });
  });

  it('plain exports with an emergency fund are migrated too', () => {
    const doc = parseDocument(JSON.stringify(planV1), 'Alt.json', new Date());
    expect(doc.revisions[0]!.plan.assets.map((a) => a.id)).toEqual(['etf', 'notgroschen']);
  });
});
