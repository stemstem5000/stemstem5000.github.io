import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { DatabaseSync } from 'node:sqlite';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { createApi } from '../../src/server/app';
import { ClientService } from '../../src/server/clientService';
import { openDatabase } from '../../src/server/database';
import { examplePlan } from '../../src/server/examplePlan';
import { TemplateCatalog } from '../../src/server/templates';
import { testPlan } from '../fixtures';

let db: DatabaseSync;
let api: ReturnType<typeof createApi>;
let clientId: string;

const seedDirectory = () => {
  const dir = join(mkdtempSync(join(tmpdir(), 'finanzapp-')), 'seeds');
  mkdirSync(dir);
  writeFileSync(join(dir, 'Freund.json'), JSON.stringify(testPlan));
  writeFileSync(join(dir, 'Kaputt.json'), JSON.stringify({ assets: [] }));
  writeFileSync(join(dir, 'notiz.txt'), 'ignored');
  return dir;
};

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

beforeEach(async () => {
  db = openDatabase(':memory:');
  const templates = new TemplateCatalog(seedDirectory());
  const clients = new ClientService(db, templates, () => new Date('2026-11-28T10:00:00Z'));
  api = createApi({ clients, templates, now: () => new Date(2026, 10, 28) });
  clientId = (await json('POST', '/clients', { name: 'Ich', plan: testPlan })).id;
});

afterEach(() => db.close());

describe('templates', () => {
  it('lists the example plan and every JSON file in the seed directory', async () => {
    expect(await json('GET', '/templates')).toEqual([
      { id: 'beispiel', name: 'Beispielplan (fiktiv)' },
      { id: 'datei:Freund.json', name: 'Freund' },
      { id: 'datei:Kaputt.json', name: 'Kaputt' },
    ]);
  });
});

describe('clients', () => {
  it('creates clients from a template, a file template or an imported plan', async () => {
    const fromExample = await json('POST', '/clients', { name: 'Beispiel', templateId: 'beispiel' });
    const fromFile = await json('POST', '/clients', { name: 'Freund', templateId: 'datei:Freund.json' });

    expect(fromExample).toMatchObject({ name: 'Beispiel', version: 1 });
    expect((await json('GET', `/clients/${fromExample.id}/plan`)).plan).toEqual(examplePlan);
    expect((await json('GET', `/clients/${fromFile.id}/plan`)).plan).toEqual(testPlan);
    expect((await json('GET', '/clients')).map((c: { name: string }) => c.name)).toEqual(['Beispiel', 'Freund', 'Ich']);
  });

  it('rejects unknown templates, path tricks and invalid seed files', async () => {
    expect((await request('POST', '/clients', { name: 'X', templateId: 'datei:../finanzapp.db' })).status).toBe(404);
    expect((await request('POST', '/clients', { name: 'X', templateId: 'datei:Kaputt.json' })).status).toBe(422);
    expect((await request('POST', '/clients', { name: 'X', plan: { assets: [] } })).status).toBe(422);
    expect((await request('POST', '/clients', { name: '  ', templateId: 'beispiel' })).status).toBe(400);
    expect(await json('GET', '/clients')).toHaveLength(1);
  });

  it('renames a client', async () => {
    expect(await json('PATCH', `/clients/${clientId}`, { name: ' Anna ' })).toMatchObject({ name: 'Anna' });
  });

  it('deletes a client with all its versions', async () => {
    await request('PUT', `/clients/${clientId}/plan`, { expectedVersion: 1, plan: withBalance(1) });
    expect((await request('DELETE', `/clients/${clientId}`)).status).toBe(204);
    expect((await request('GET', `/clients/${clientId}/plan`)).status).toBe(404);
    expect(db.prepare('SELECT COUNT(*) AS n FROM client_revisions').get()).toEqual({ n: 0 });
  });

  it('returns 404 for unknown clients', async () => {
    expect((await request('GET', '/clients/nope/plan')).status).toBe(404);
    expect((await request('PATCH', '/clients/nope', { name: 'X' })).status).toBe(404);
    expect((await request('DELETE', '/clients/nope')).status).toBe(404);
  });
});

describe('plan of a client', () => {
  it('serves the first plan as version 1', async () => {
    expect(await json('GET', `/clients/${clientId}/plan`)).toMatchObject({ version: 1, plan: testPlan });
  });

  it('saves a valid plan as a new version', async () => {
    const saved = await json('PUT', `/clients/${clientId}/plan`, { expectedVersion: 1, plan: withBalance(12000), note: 'Update' });
    expect(saved).toMatchObject({ version: 2, note: 'Update' });
    expect(await json('GET', `/clients/${clientId}`)).toMatchObject({ version: 2 });
  });

  it('keeps clients isolated from each other', async () => {
    const other = await json('POST', '/clients', { name: 'Freund', templateId: 'beispiel' });
    await request('PUT', `/clients/${clientId}/plan`, { expectedVersion: 1, plan: withBalance(1) });
    expect(await json('GET', `/clients/${other.id}/plan`)).toMatchObject({ version: 1, plan: examplePlan });
  });

  it('rejects invalid plans without storing them', async () => {
    const response = await request('PUT', `/clients/${clientId}/plan`, { expectedVersion: 1, plan: withBalance(-1) });
    expect(response.status).toBe(422);
    expect(await response.json()).toMatchObject({ error: 'validation', issues: [{ path: 'assets.0.balance' }] });
    expect(await json('GET', `/clients/${clientId}`)).toMatchObject({ version: 1 });
  });

  it('detects concurrent edits via version conflict', async () => {
    await request('PUT', `/clients/${clientId}/plan`, { expectedVersion: 1, plan: withBalance(12000) });
    const stale = await request('PUT', `/clients/${clientId}/plan`, { expectedVersion: 1, plan: withBalance(13000) });
    expect(stale.status).toBe(409);
    expect(await stale.json()).toEqual({ error: 'conflict', currentVersion: 2 });
  });

  it('rejects malformed requests', async () => {
    const response = await api.request(`/api/clients/${clientId}/plan`, { method: 'PUT', body: 'not json' });
    expect(response.status).toBe(400);
  });

  it('lists revisions and restores an old one as a new version', async () => {
    await request('PUT', `/clients/${clientId}/plan`, { expectedVersion: 1, plan: withBalance(12000) });
    const restored = await json('POST', `/clients/${clientId}/revisions/1/restore`, { expectedVersion: 2 });
    expect(restored).toMatchObject({ version: 3, plan: testPlan });
    const revisions = await json('GET', `/clients/${clientId}/revisions`);
    expect(revisions.map((r: { version: number }) => r.version)).toEqual([3, 2, 1]);
  });

  it('returns 404 when restoring an unknown revision', async () => {
    expect((await request('POST', `/clients/${clientId}/revisions/99/restore`, { expectedVersion: 1 })).status).toBe(404);
  });

  it('serves the evaluation computed by the domain layer', async () => {
    const evaluation = await json('GET', `/clients/${clientId}/evaluation`);
    expect(evaluation.summary.wealth.current).toBe(53000);
    const integrity = evaluation.checks.filter((c: { kind: string }) => c.kind === 'integrity');
    expect(integrity.every((c: { passed: boolean }) => c.passed)).toBe(true);
  });

  it('refuses to hand out corrupted stored data', async () => {
    db.prepare("INSERT INTO client_revisions (client_id, version, saved_at, data) VALUES (?, 2, 'x', '{}')").run(clientId);
    expect((await request('GET', `/clients/${clientId}/plan`)).status).toBe(422);
  });
});
