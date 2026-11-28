import { randomUUID } from 'node:crypto';
import { DatabaseSync } from 'node:sqlite';

/**
 * Opens the SQLite database and brings its schema up to date.
 * Migrations run in order, each in its own transaction, tracked via PRAGMA user_version.
 */

export const LEGACY_CLIENT_NAME = 'Mein Plan';

type Migration = (db: DatabaseSync) => void;

const tableExists = (db: DatabaseSync, name: string): boolean =>
  db.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?").get(name) !== undefined;

const MIGRATIONS: Migration[] = [
  // 1: clients (Mandanten). Revisions from the single-plan era move to a default client.
  (db) => {
    db.exec(`
      CREATE TABLE clients (
        id         TEXT PRIMARY KEY,
        name       TEXT NOT NULL CHECK (length(trim(name)) > 0),
        created_at TEXT NOT NULL
      );
      CREATE TABLE client_revisions (
        client_id TEXT    NOT NULL REFERENCES clients(id) ON DELETE CASCADE,
        version   INTEGER NOT NULL CHECK (version > 0),
        saved_at  TEXT    NOT NULL,
        note      TEXT    NOT NULL DEFAULT '',
        data      TEXT    NOT NULL CHECK (json_valid(data)),
        PRIMARY KEY (client_id, version)
      );
    `);
    if (!tableExists(db, 'plan_revisions')) return;

    const first = db.prepare('SELECT saved_at FROM plan_revisions ORDER BY version LIMIT 1').get() as
      | { saved_at: string }
      | undefined;
    if (first) {
      const clientId = randomUUID();
      db.prepare('INSERT INTO clients (id, name, created_at) VALUES (?, ?, ?)').run(clientId, LEGACY_CLIENT_NAME, first.saved_at);
      db.prepare(
        `INSERT INTO client_revisions (client_id, version, saved_at, note, data)
         SELECT ?, version, saved_at, note, data FROM plan_revisions`,
      ).run(clientId);
    }
    db.exec('DROP TABLE plan_revisions');
  },
];

/**
 * Runs `work` atomically. Nested calls become savepoints, so operations
 * composed of other transactional operations stay all-or-nothing.
 */
export const transaction = <T>(db: DatabaseSync, work: () => T): T => {
  const nested = db.isTransaction;
  db.exec(nested ? 'SAVEPOINT nested' : 'BEGIN IMMEDIATE');
  try {
    const result = work();
    db.exec(nested ? 'RELEASE nested' : 'COMMIT');
    return result;
  } catch (error) {
    db.exec(nested ? 'ROLLBACK TO nested; RELEASE nested' : 'ROLLBACK');
    throw error;
  }
};

const migrate = (db: DatabaseSync): void => {
  const { user_version: current } = db.prepare('PRAGMA user_version').get() as { user_version: number };
  MIGRATIONS.slice(current).forEach((migration, index) => {
    transaction(db, () => {
      migration(db);
      db.exec(`PRAGMA user_version = ${current + index + 1}`);
    });
  });
};

export const openDatabase = (path: string): DatabaseSync => {
  const db = new DatabaseSync(path);
  db.exec('PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;');
  migrate(db);
  return db;
};
