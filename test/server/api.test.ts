import type { DatabaseSync } from 'node:sqlite';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { createEmptyPlan } from '../../src/domain';
import { createApi } from '../../src/server/app';
import { ClientService } from '../../src/server/clientService';
import { openDatabase } from '../../src/server/database';
import { testPlan } from '../fixtures';

let db: DatabaseSync;
let api: ReturnType<typeof createApi>;
let clientId: string;

const request = (method: string, path: string, body?: unknown) =>
  api.request(`/api${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    ...(body !== undefined && { body: JSON.stringify(body) }),
  });

const json = async (method: string, path: string, body?: unknown) => (await request(method, path, body)).json();

const withBalance = (balance: number) => ({
  ...testPlan,
  assets: testPlan.assets.map((a, i) => (i === 0 ? { ...a, balance } : a)),
});

const planPath = () => `/clients/${clientId}/plan`;

beforeEach(async () => {
  db = openDatabase(':memory:');
  const clients = new ClientService(db, () => new Date('2026-11-28T10:00:00Z'));
  api = createApi({ clients, now: () => new Date(2026, 10, 28) });
  clientId = (await json('POST', '/clients', { name: 'Ich' })).id;
  // Version 2: the fictional test plan as entered by the user.
  await request('PUT', planPath(), { expectedVersion: 1, plan: testPlan });
});

afterEach(() => db.close());

describe('clients', () => {
  it('creates a new client with an empty plan by default', async () => {
    const created = await json('POST', '/clients', { name: 'Freund' });
    expect(created).toMatchObject({ name: 'Freund', version: 1 });
    expect((await json('GET', `/clients/${created.id}/plan`)).plan).toEqual(createEmptyPlan(2026));
    expect((await json('GET', '/clients')).map((c: { name: string }) => c.name)).toEqual(['Freund', 'Ich']);
  });

  it('restores a client from an exported plan', async () => {
    const exported = (await json('GET', planPath())).plan;
    const restored = await json('POST', '/clients', { name: 'Kopie', plan: exported });
    expect(restored).toMatchObject({ name: 'Kopie', version: 1 });
    expect(await json('GET', `/clients/${restored.id}/plan`)).toMatchObject({
      plan: testPlan,
      note: 'Wiederhergestellt aus Export',
    });
  });

  it('rejects an invalid export without creating a client', async () => {
    const response = await request('POST', '/clients', { name: 'Kaputt', plan: { assets: 'nein' } });
    expect(response.status).toBe(422);
    expect(await json('GET', '/clients')).toHaveLength(1);
  });

  it('rejects blank names', async () => {
    expect((await request('POST', '/clients', { name: '  ' })).status).toBe(400);
    expect(await json('GET', '/clients')).toHaveLength(1);
  });

  it('renames a client', async () => {
    expect(await json('PATCH', `/clients/${clientId}`, { name: ' Anna ' })).toMatchObject({ name: 'Anna' });
  });

  it('deletes a client with all its versions', async () => {
    expect((await request('DELETE', `/clients/${clientId}`)).status).toBe(204);
    expect((await request('GET', planPath())).status).toBe(404);
    expect(db.prepare('SELECT COUNT(*) AS n FROM client_revisions').get()).toEqual({ n: 0 });
  });

  it('returns 404 for unknown clients', async () => {
    expect((await request('GET', '/clients/nope/plan')).status).toBe(404);
    expect((await request('PATCH', '/clients/nope', { name: 'X' })).status).toBe(404);
    expect((await request('DELETE', '/clients/nope')).status).toBe(404);
  });
});

describe('plan of a client', () => {
  it('serves the latest plan with its version', async () => {
    expect(await json('GET', planPath())).toMatchObject({ version: 2, plan: testPlan });
  });

  it('saves a valid plan as a new version', async () => {
    const saved = await json('PUT', planPath(), { expectedVersion: 2, plan: withBalance(12000), note: 'Update' });
    expect(saved).toMatchObject({ version: 3, note: 'Update' });
    expect(await json('GET', `/clients/${clientId}`)).toMatchObject({ version: 3 });
  });

  it('keeps clients isolated from each other', async () => {
    const other = await json('POST', '/clients', { name: 'Freund' });
    await request('PUT', planPath(), { expectedVersion: 2, plan: withBalance(1) });
    expect(await json('GET', `/clients/${other.id}/plan`)).toMatchObject({ version: 1, plan: createEmptyPlan(2026) });
  });

  it('rejects invalid plans without storing them', async () => {
    const response = await request('PUT', planPath(), { expectedVersion: 2, plan: withBalance(-1) });
    expect(response.status).toBe(422);
    expect(await response.json()).toMatchObject({ error: 'validation', issues: [{ path: 'assets.0.balance' }] });
    expect(await json('GET', `/clients/${clientId}`)).toMatchObject({ version: 2 });
  });

  it('detects concurrent edits via version conflict', async () => {
    await request('PUT', planPath(), { expectedVersion: 2, plan: withBalance(12000) });
    const stale = await request('PUT', planPath(), { expectedVersion: 2, plan: withBalance(13000) });
    expect(stale.status).toBe(409);
    expect(await stale.json()).toEqual({ error: 'conflict', currentVersion: 3 });
  });

  it('rejects malformed requests', async () => {
    const response = await api.request(`/api${planPath()}`, { method: 'PUT', body: 'not json' });
    expect(response.status).toBe(400);
  });

  it('lists revisions and restores an old one as a new version', async () => {
    await request('PUT', planPath(), { expectedVersion: 2, plan: withBalance(12000) });
    const restored = await json('POST', `/clients/${clientId}/revisions/2/restore`, { expectedVersion: 3 });
    expect(restored).toMatchObject({ version: 4, plan: testPlan });
    const revisions = await json('GET', `/clients/${clientId}/revisions`);
    expect(revisions.map((r: { version: number }) => r.version)).toEqual([4, 3, 2, 1]);
  });

  it('returns 404 when restoring an unknown revision', async () => {
    expect((await request('POST', `/clients/${clientId}/revisions/99/restore`, { expectedVersion: 2 })).status).toBe(404);
  });

  it('serves the evaluation computed by the domain layer', async () => {
    const evaluation = await json('GET', `/clients/${clientId}/evaluation`);
    expect(evaluation.summary.wealth.current).toBe(53000);
    const integrity = evaluation.checks.filter((c: { kind: string }) => c.kind === 'integrity');
    expect(integrity.every((c: { passed: boolean }) => c.passed)).toBe(true);
  });

  it('refuses to hand out corrupted stored data', async () => {
    db.prepare("INSERT INTO client_revisions (client_id, version, saved_at, data) VALUES (?, 3, 'x', '{}')").run(clientId);
    expect((await request('GET', planPath())).status).toBe(422);
  });
});
