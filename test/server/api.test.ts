import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { createApi } from '../../src/server/app';
import { PlanService } from '../../src/server/planService';
import { SqliteRevisionStore } from '../../src/server/revisionStore';
import { testPlan } from '../fixtures';

let store: SqliteRevisionStore;
let api: ReturnType<typeof createApi>;

beforeEach(() => {
  store = new SqliteRevisionStore(':memory:', () => new Date('2026-11-28T10:00:00Z'));
  const service = new PlanService(store);
  service.initialize(() => ({ plan: testPlan, source: 'Test' }));
  api = createApi(service, () => new Date(2026, 10, 28));
});

afterEach(() => store.close());

const request = (method: string, path: string, body?: unknown) =>
  api.request(`/api${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    ...(body !== undefined && { body: JSON.stringify(body) }),
  });

const withBalance = (balance: number) => ({
  ...testPlan,
  assets: testPlan.assets.map((a, i) => (i === 0 ? { ...a, balance } : a)),
});

describe('plan API', () => {
  it('serves the seeded plan as version 1', async () => {
    const response = await request('GET', '/plan');
    expect(response.status).toBe(200);
    expect(await response.json()).toMatchObject({ version: 1, plan: testPlan });
  });

  it('saves a valid plan as a new version', async () => {
    const response = await request('PUT', '/plan', { expectedVersion: 1, plan: withBalance(12000), note: 'Update' });
    expect(response.status).toBe(200);
    expect(await response.json()).toMatchObject({ version: 2, note: 'Update' });
    expect(store.latest()?.version).toBe(2);
  });

  it('rejects invalid plans without storing them', async () => {
    const response = await request('PUT', '/plan', { expectedVersion: 1, plan: withBalance(-1) });
    expect(response.status).toBe(422);
    expect(await response.json()).toMatchObject({ error: 'validation', issues: [{ path: 'assets.0.balance' }] });
    expect(store.latest()?.version).toBe(1);
  });

  it('detects concurrent edits via version conflict', async () => {
    await request('PUT', '/plan', { expectedVersion: 1, plan: withBalance(12000) });
    const stale = await request('PUT', '/plan', { expectedVersion: 1, plan: withBalance(13000) });
    expect(stale.status).toBe(409);
    expect(await stale.json()).toEqual({ error: 'conflict', currentVersion: 2 });
  });

  it('rejects malformed requests', async () => {
    const response = await api.request('/api/plan', { method: 'PUT', body: 'not json' });
    expect(response.status).toBe(400);
  });

  it('lists revisions and restores an old one as a new version', async () => {
    await request('PUT', '/plan', { expectedVersion: 1, plan: withBalance(12000) });
    const restored = await request('POST', '/revisions/1/restore', { expectedVersion: 2 });
    expect(restored.status).toBe(200);
    expect(await restored.json()).toMatchObject({ version: 3, plan: testPlan });

    const revisions = await (await request('GET', '/revisions')).json();
    expect(revisions.map((r: { version: number }) => r.version)).toEqual([3, 2, 1]);
  });

  it('returns 404 when restoring an unknown revision', async () => {
    const response = await request('POST', '/revisions/99/restore', { expectedVersion: 1 });
    expect(response.status).toBe(404);
  });

  it('serves the evaluation computed by the domain layer', async () => {
    const evaluation = await (await request('GET', '/evaluation')).json();
    expect(evaluation.summary.wealth.current).toBe(53000);
    const integrity = evaluation.checks.filter((c: { kind: string }) => c.kind === 'integrity');
    expect(integrity.every((c: { passed: boolean }) => c.passed)).toBe(true);
  });
});

describe('PlanService read path', () => {
  it('refuses to hand out corrupted stored data', () => {
    store.append(1, { assumptions: {} }, 'corrupt');
    expect(() => new PlanService(store).current()).toThrow(/Invalid plan/);
  });

  it('does not reseed a non-empty store', () => {
    new PlanService(store).initialize(() => ({ plan: withBalance(1), source: 'Test' }));
    expect(store.list()).toHaveLength(1);
  });
});
