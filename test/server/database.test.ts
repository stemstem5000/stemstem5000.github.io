import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { describe, expect, it } from 'vitest';
import { LEGACY_CLIENT_NAME, openDatabase, transaction } from '../../src/server/database';
import { testPlan } from '../fixtures';

const tempDatabasePath = () => join(mkdtempSync(join(tmpdir(), 'finanzapp-')), 'test.db');

/** Database layout before clients existed (single plan). */
const createLegacyDatabase = (path: string) => {
  const legacy = new DatabaseSync(path);
  legacy.exec(`CREATE TABLE plan_revisions (
    version INTEGER PRIMARY KEY, saved_at TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', data TEXT NOT NULL)`);
  const insert = legacy.prepare('INSERT INTO plan_revisions VALUES (?, ?, ?, ?)');
  insert.run(1, '2026-11-01T00:00:00.000Z', 'Import', JSON.stringify(testPlan));
  insert.run(2, '2026-11-02T00:00:00.000Z', 'Update', JSON.stringify(testPlan));
  legacy.close();
};

describe('openDatabase', () => {
  it('creates the current schema on a new database', () => {
    const db = openDatabase(':memory:');
    expect(db.prepare('PRAGMA user_version').get()).toEqual({ user_version: 1 });
    expect(db.prepare('SELECT COUNT(*) AS n FROM clients').get()).toEqual({ n: 0 });
  });

  it('moves all revisions of a single-plan database into a default client', () => {
    const path = tempDatabasePath();
    createLegacyDatabase(path);

    const db = openDatabase(path);
    const clients = db.prepare('SELECT id, name, created_at FROM clients').all() as { id: string; name: string; created_at: string }[];
    expect(clients).toHaveLength(1);
    expect(clients[0]).toMatchObject({ name: LEGACY_CLIENT_NAME, created_at: '2026-11-01T00:00:00.000Z' });

    const revisions = db.prepare('SELECT client_id, version, note FROM client_revisions ORDER BY version').all();
    expect(revisions).toEqual([
      { client_id: clients[0]!.id, version: 1, note: 'Import' },
      { client_id: clients[0]!.id, version: 2, note: 'Update' },
    ]);
    expect(db.prepare("SELECT name FROM sqlite_master WHERE name = 'plan_revisions'").get()).toBeUndefined();
    db.close();
  });

  it('is idempotent when opened again', () => {
    const path = tempDatabasePath();
    createLegacyDatabase(path);
    openDatabase(path).close();
    const db = openDatabase(path);
    expect(db.prepare('SELECT COUNT(*) AS n FROM client_revisions').get()).toEqual({ n: 2 });
  });
});

describe('transaction', () => {
  it('rolls back everything, including nested work, when an error occurs', () => {
    const db = openDatabase(':memory:');
    expect(() =>
      transaction(db, () => {
        db.prepare("INSERT INTO clients VALUES ('a', 'A', 'now')").run();
        transaction(db, () => db.prepare("INSERT INTO clients VALUES ('b', 'B', 'now')").run());
        throw new Error('boom');
      }),
    ).toThrow('boom');
    expect(db.prepare('SELECT COUNT(*) AS n FROM clients').get()).toEqual({ n: 0 });
  });

  it('rolls back only the nested part when the inner error is handled', () => {
    const db = openDatabase(':memory:');
    transaction(db, () => {
      db.prepare("INSERT INTO clients VALUES ('a', 'A', 'now')").run();
      try {
        transaction(db, () => {
          db.prepare("INSERT INTO clients VALUES ('b', 'B', 'now')").run();
          throw new Error('inner');
        });
      } catch {
        // handled
      }
    });
    expect(db.prepare('SELECT id FROM clients').all()).toEqual([{ id: 'a' }]);
  });
});
