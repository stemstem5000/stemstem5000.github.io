import { DatabaseSync } from 'node:sqlite';

/**
 * Append-only storage of plan revisions. Every save creates a new version;
 * nothing is ever overwritten, which gives a full audit trail and undo.
 */
export interface StoredRevision {
  version: number;
  savedAt: string;
  note: string;
  data: unknown;
}

export type RevisionInfo = Omit<StoredRevision, 'data'>;

export class VersionConflictError extends Error {
  constructor(readonly expectedVersion: number, readonly currentVersion: number) {
    super(`Version conflict: expected ${expectedVersion}, current is ${currentVersion}`);
    this.name = 'VersionConflictError';
  }
}

export interface RevisionStore {
  latest(): StoredRevision | undefined;
  get(version: number): StoredRevision | undefined;
  list(): RevisionInfo[];
  /** Atomically appends a revision if `expectedVersion` is still the latest (0 = empty store). */
  append(expectedVersion: number, data: unknown, note: string): StoredRevision;
}

interface RevisionRow {
  version: number;
  saved_at: string;
  note: string;
  data: string;
}

const toRevision = (row: RevisionRow): StoredRevision => ({
  version: row.version,
  savedAt: row.saved_at,
  note: row.note,
  data: JSON.parse(row.data),
});

export class SqliteRevisionStore implements RevisionStore {
  private readonly db: DatabaseSync;

  constructor(path: string, private readonly now: () => Date = () => new Date()) {
    this.db = new DatabaseSync(path);
    this.db.exec(`
      PRAGMA journal_mode = WAL;
      CREATE TABLE IF NOT EXISTS plan_revisions (
        version  INTEGER PRIMARY KEY,
        saved_at TEXT    NOT NULL,
        note     TEXT    NOT NULL DEFAULT '',
        data     TEXT    NOT NULL CHECK (json_valid(data))
      );
    `);
  }

  latest(): StoredRevision | undefined {
    const row = this.db
      .prepare('SELECT * FROM plan_revisions ORDER BY version DESC LIMIT 1')
      .get() as RevisionRow | undefined;
    return row && toRevision(row);
  }

  get(version: number): StoredRevision | undefined {
    const row = this.db.prepare('SELECT * FROM plan_revisions WHERE version = ?').get(version) as
      | RevisionRow
      | undefined;
    return row && toRevision(row);
  }

  list(): RevisionInfo[] {
    const rows = this.db
      .prepare('SELECT version, saved_at, note FROM plan_revisions ORDER BY version DESC')
      .all() as Omit<RevisionRow, 'data'>[];
    return rows.map((row) => ({ version: row.version, savedAt: row.saved_at, note: row.note }));
  }

  append(expectedVersion: number, data: unknown, note: string): StoredRevision {
    return this.inTransaction(() => {
      const currentVersion = this.latest()?.version ?? 0;
      if (currentVersion !== expectedVersion) {
        throw new VersionConflictError(expectedVersion, currentVersion);
      }
      const revision: StoredRevision = {
        version: currentVersion + 1,
        savedAt: this.now().toISOString(),
        note,
        data,
      };
      this.db
        .prepare('INSERT INTO plan_revisions (version, saved_at, note, data) VALUES (?, ?, ?, ?)')
        .run(revision.version, revision.savedAt, revision.note, JSON.stringify(data));
      return revision;
    });
  }

  close(): void {
    this.db.close();
  }

  private inTransaction<T>(work: () => T): T {
    this.db.exec('BEGIN IMMEDIATE');
    try {
      const result = work();
      this.db.exec('COMMIT');
      return result;
    } catch (error) {
      this.db.exec('ROLLBACK');
      throw error;
    }
  }
}
