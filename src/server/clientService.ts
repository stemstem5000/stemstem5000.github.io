import { randomUUID } from 'node:crypto';
import type { DatabaseSync } from 'node:sqlite';
import { createEmptyPlan } from '../domain';
import { transaction } from './database';
import { PlanService } from './planService';
import { SqliteRevisionStore } from './revisionStore';

/**
 * Clients (Mandanten): independent plans, each with its own revision history.
 */
export interface ClientInfo {
  id: string;
  name: string;
  createdAt: string;
  /** Latest plan version. */
  version: number;
  updatedAt: string;
}

export class ClientNotFoundError extends Error {
  constructor(readonly clientId: string) {
    super(`Client "${clientId}" not found`);
    this.name = 'ClientNotFoundError';
  }
}

interface ClientRow {
  id: string;
  name: string;
  created_at: string;
  version: number;
  updated_at: string;
}

const toClient = (row: ClientRow): ClientInfo => ({
  id: row.id,
  name: row.name,
  createdAt: row.created_at,
  version: row.version,
  updatedAt: row.updated_at,
});

const CLIENT_QUERY = `
  SELECT c.id, c.name, c.created_at, r.version, r.saved_at AS updated_at
  FROM clients c
  JOIN client_revisions r ON r.client_id = c.id
   AND r.version = (SELECT MAX(version) FROM client_revisions WHERE client_id = c.id)`;

export class ClientService {
  constructor(
    private readonly db: DatabaseSync,
    private readonly now: () => Date = () => new Date(),
  ) {}

  list(): ClientInfo[] {
    const rows = this.db.prepare(`${CLIENT_QUERY} ORDER BY c.name COLLATE NOCASE`).all() as unknown as ClientRow[];
    return rows.map(toClient);
  }

  get(id: string): ClientInfo {
    const row = this.db.prepare(`${CLIENT_QUERY} WHERE c.id = ?`).get(id) as ClientRow | undefined;
    if (row === undefined) throw new ClientNotFoundError(id);
    return toClient(row);
  }

  /** Creates a client with an empty plan as version 1 (all or nothing). */
  create(name: string): ClientInfo {
    const id = randomUUID();
    const now = this.now();
    transaction(this.db, () => {
      this.db
        .prepare('INSERT INTO clients (id, name, created_at) VALUES (?, ?, ?)')
        .run(id, name.trim(), now.toISOString());
      this.plans(id).save(createEmptyPlan(now.getFullYear()), 0, 'Neuer Mandant');
    });
    return this.get(id);
  }

  rename(id: string, name: string): ClientInfo {
    const { changes } = this.db.prepare('UPDATE clients SET name = ? WHERE id = ?').run(name.trim(), id);
    if (changes === 0) throw new ClientNotFoundError(id);
    return this.get(id);
  }

  /** Permanently deletes a client including all its versions. */
  delete(id: string): void {
    const { changes } = this.db.prepare('DELETE FROM clients WHERE id = ?').run(id);
    if (changes === 0) throw new ClientNotFoundError(id);
  }

  /** Plan operations of one existing client. */
  plansOf(id: string): PlanService {
    this.get(id);
    return this.plans(id);
  }

  private plans(id: string): PlanService {
    return new PlanService(new SqliteRevisionStore(this.db, id, this.now));
  }
}
