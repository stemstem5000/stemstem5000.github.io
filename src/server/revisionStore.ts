import type { DatabaseSync } from 'node:sqlite';
import { transaction } from './database';

/**
 * Append-only storage of one client's plan revisions. Every save creates a new
 * version; nothing is ever overwritten, which gives a full audit trail and undo.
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
  /** Atomically appends a revision if `expectedVersion` is still the latest (0 = no revision yet). */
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
  constructor(
    private readonly db: DatabaseSync,
    private readonly clientId: string,
    private readonly now: () => Date = () => new Date(),
  ) {}

  latest(): StoredRevision | undefined {
    const row = this.db
      .prepare('SELECT * FROM client_revisions WHERE client_id = ? ORDER BY version DESC LIMIT 1')
      .get(this.clientId) as RevisionRow | undefined;
    return row && toRevision(row);
  }

  get(version: number): StoredRevision | undefined {
    const row = this.db
      .prepare('SELECT * FROM client_revisions WHERE client_id = ? AND version = ?')
      .get(this.clientId, version) as RevisionRow | undefined;
    return row && toRevision(row);
  }

  list(): RevisionInfo[] {
    const rows = this.db
      .prepare('SELECT version, saved_at, note FROM client_revisions WHERE client_id = ? ORDER BY version DESC')
      .all(this.clientId) as Omit<RevisionRow, 'data'>[];
    return rows.map((row) => ({ version: row.version, savedAt: row.saved_at, note: row.note }));
  }

  append(expectedVersion: number, data: unknown, note: string): StoredRevision {
    return transaction(this.db, () => {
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
        .prepare('INSERT INTO client_revisions (client_id, version, saved_at, note, data) VALUES (?, ?, ?, ?, ?)')
        .run(this.clientId, revision.version, revision.savedAt, revision.note, JSON.stringify(data));
      return revision;
    });
  }
}
