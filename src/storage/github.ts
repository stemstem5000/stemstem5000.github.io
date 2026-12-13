import { base64ToText, textToBase64 } from './encoding';

/**
 * Reading and writing files in the private data repository through the
 * GitHub REST API. Every write is a commit; writing requires the version
 * (sha) that was read, so changes made elsewhere are never overwritten.
 */

export interface RepoRef {
  owner: string;
  repo: string;
  branch: string;
}

export interface RemoteFile {
  /** Git blob sha of the file: identifies the version that was read. */
  sha: string;
  text: string;
}

export interface Commit {
  sha: string;
  date: string;
}

/** Where household files and the registry are kept. Implemented by GitHub; tests use an in-memory version. */
export interface DataStore {
  read(path: string): Promise<RemoteFile | null>;
  /** `sha` null creates the file. Returns the new sha. Throws ConflictError if the file changed meanwhile. */
  write(path: string, text: string, sha: string | null, message: string): Promise<string>;
  /** Commits that changed the file, newest first, HISTORY_PAGE_SIZE per page; an empty page means there are no more. */
  history(path: string, page?: number): Promise<Commit[]>;
  readAt(path: string, commitSha: string): Promise<string | null>;
  /** The files and folders directly in a folder; empty if it does not exist. */
  list(dir: string): Promise<DirEntry[]>;
  /** Deletes the file. Throws ConflictError if it changed meanwhile. */
  remove(path: string, sha: string, message: string): Promise<void>;
}

export interface DirEntry {
  name: string;
  type: 'file' | 'dir';
}

export class ConflictError extends Error {
  constructor() {
    super('Die Datei wurde inzwischen anderswo geändert');
    this.name = 'ConflictError';
  }
}

/** The token is missing, expired or has no access to the repository. */
export class AccessError extends Error {
  constructor(message = 'Kein Zugriff auf das Daten-Repository: Token ungültig, abgelaufen oder ohne Berechtigung') {
    super(message);
    this.name = 'AccessError';
  }
}

export class RemoteError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'RemoteError';
  }
}

const API = 'https://api.github.com';

/** The most GitHub returns per page. */
export const HISTORY_PAGE_SIZE = 100;

const pageOf = <T>(list: T[], page: number): T[] => list.slice((page - 1) * HISTORY_PAGE_SIZE, page * HISTORY_PAGE_SIZE);

export const githubStore = (repo: RepoRef, token: string, fetchFn: typeof fetch = (...args) => fetch(...args)): DataStore => {
  const base = `${API}/repos/${encodeURIComponent(repo.owner)}/${encodeURIComponent(repo.repo)}`;
  const contentsUrl = (path: string) => `${base}/contents/${path.split('/').map(encodeURIComponent).join('/')}`;

  const call = async (url: string, init: RequestInit = {}): Promise<Response> => {
    let response: Response;
    try {
      response = await fetchFn(url, {
        ...init,
        // GitHub caches API responses for a minute; changes of the other person must show up right away.
        cache: 'no-store',
        headers: {
          Accept: 'application/vnd.github+json',
          Authorization: `Bearer ${token}`,
          'X-GitHub-Api-Version': '2022-11-28',
          ...(init.body ? { 'Content-Type': 'application/json' } : {}),
        },
      });
    } catch {
      throw new RemoteError('Keine Verbindung zu GitHub');
    }
    if (response.status === 401 || response.status === 403) throw new AccessError();
    return response;
  };

  const failure = async (response: Response): Promise<never> => {
    const body = (await response.json().catch(() => ({}))) as { message?: string };
    throw new RemoteError(`GitHub antwortet mit ${response.status}${body.message ? `: ${body.message}` : ''}`);
  };

  /** A private repository answers 404 to anyone without access, so a 404 needs a second look. */
  const ensureRepoAccess = async () => {
    const response = await call(base);
    if (response.status === 404) throw new AccessError();
    if (!response.ok) await failure(response);
  };

  const readRef = async (path: string, ref: string): Promise<RemoteFile | null> => {
    const response = await call(`${contentsUrl(path)}?ref=${encodeURIComponent(ref)}`);
    if (response.status === 404) {
      await ensureRepoAccess();
      return null;
    }
    if (!response.ok) await failure(response);
    const body = (await response.json()) as { sha: string; content?: string; encoding?: string };
    if (body.encoding !== 'base64' || body.content === undefined) throw new RemoteError(`${path} ist zu gross oder keine Datei`);
    return { sha: body.sha, text: base64ToText(body.content) };
  };

  return {
    read: (path) => readRef(path, repo.branch),

    write: async (path, text, sha, message) => {
      const response = await call(contentsUrl(path), {
        method: 'PUT',
        body: JSON.stringify({ message, content: textToBase64(text), branch: repo.branch, ...(sha ? { sha } : {}) }),
      });
      // 409: sha no longer current; 422: file exists but no sha given.
      if (response.status === 409 || response.status === 422) throw new ConflictError();
      if (response.status === 404) {
        await ensureRepoAccess();
        await failure(response);
      }
      if (!response.ok) await failure(response);
      const body = (await response.json()) as { content: { sha: string } };
      return body.content.sha;
    },

    history: async (path, page = 1) => {
      const query = `path=${encodeURIComponent(path)}&sha=${encodeURIComponent(repo.branch)}&per_page=${HISTORY_PAGE_SIZE}&page=${page}`;
      const response = await call(`${base}/commits?${query}`);
      if (response.status === 404) {
        await ensureRepoAccess();
        return [];
      }
      if (!response.ok) await failure(response);
      const body = (await response.json()) as { sha: string; commit: { committer?: { date?: string }; author?: { date?: string } } }[];
      return body.map((c) => ({ sha: c.sha, date: c.commit.committer?.date ?? c.commit.author?.date ?? '' }));
    },

    readAt: async (path, commitSha) => (await readRef(path, commitSha))?.text ?? null,

    list: async (dir) => {
      const response = await call(`${contentsUrl(dir)}?ref=${encodeURIComponent(repo.branch)}`);
      if (response.status === 404) {
        await ensureRepoAccess();
        return [];
      }
      if (!response.ok) await failure(response);
      const body = (await response.json()) as unknown;
      if (!Array.isArray(body)) return [];
      return (body as { name: string; type: string }[])
        .filter((e) => e.type === 'file' || e.type === 'dir')
        .map((e) => ({ name: e.name, type: e.type as DirEntry['type'] }));
    },

    remove: async (path, sha, message) => {
      const response = await call(contentsUrl(path), {
        method: 'DELETE',
        body: JSON.stringify({ message, sha, branch: repo.branch }),
      });
      if (response.status === 409 || response.status === 422) throw new ConflictError();
      if (response.status === 404) return; // already gone
      if (!response.ok) await failure(response);
    },
  };
};

/** A stored version; `deleted` marks the commit that removed the file. */
type StoredVersion = RemoteFile & { deleted?: true };

const listOf = (paths: Iterable<string>, dir: string): DirEntry[] => {
  const prefix = `${dir.replace(/\/$/, '')}/`;
  const entries = new Map<string, DirEntry['type']>();
  for (const path of paths) {
    if (!path.startsWith(prefix)) continue;
    const [name, ...rest] = path.slice(prefix.length).split('/');
    if (name) entries.set(name, rest.length > 0 ? 'dir' : 'file');
  }
  return [...entries].map(([name, type]) => ({ name, type }));
};

const live = (versions: StoredVersion[] | undefined): RemoteFile | null => {
  const last = versions?.at(-1);
  return last && !last.deleted ? last : null;
};

/** In-memory store with the same behaviour (versions, conflicts), for tests and local trials. */
export const memoryStore = (): DataStore & { files: Map<string, StoredVersion[]> } => {
  const files = new Map<string, StoredVersion[]>();
  let counter = 0;
  return {
    files,
    read: async (path) => live(files.get(path)),
    write: async (path, text, sha) => {
      const versions = files.get(path) ?? [];
      if ((live(versions)?.sha ?? null) !== sha) throw new ConflictError();
      const next = { sha: `sha-${++counter}`, text };
      files.set(path, [...versions, next]);
      return next.sha;
    },
    history: async (path, page = 1) => pageOf([...(files.get(path) ?? [])].reverse().map((f) => ({ sha: f.sha, date: '' })), page),
    readAt: async (path, commitSha) => {
      const version = files.get(path)?.find((f) => f.sha === commitSha);
      return version && !version.deleted ? version.text : null;
    },
    list: async (dir) => listOf([...files].filter(([, v]) => live(v) !== null).map(([path]) => path), dir),
    remove: async (path, sha) => {
      const versions = files.get(path) ?? [];
      const current = live(versions);
      if (current === null) return;
      if (current.sha !== sha) throw new ConflictError();
      files.set(path, [...versions, { sha: `sha-${++counter}`, text: '', deleted: true }]);
    },
  };
};

/** Like memoryStore, but kept in the browser's local storage. Only for trying the app during development. */
export const browserStore = (prefix: string): DataStore => {
  const key = (path: string) => `${prefix}:${path}`;
  const versions = (path: string): StoredVersion[] => JSON.parse(localStorage.getItem(key(path)) ?? '[]') as StoredVersion[];
  const newSha = () => `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
  const paths = () => {
    const all: string[] = [];
    for (let i = 0; i < localStorage.length; i++) {
      const k = localStorage.key(i);
      if (k?.startsWith(`${prefix}:`)) all.push(k.slice(prefix.length + 1));
    }
    return all;
  };
  return {
    read: async (path) => live(versions(path)),
    write: async (path, text, sha) => {
      const list = versions(path);
      if ((live(list)?.sha ?? null) !== sha) throw new ConflictError();
      const next = { sha: newSha(), text };
      localStorage.setItem(key(path), JSON.stringify([...list, next]));
      return next.sha;
    },
    list: async (dir) => listOf(paths().filter((p) => live(versions(p)) !== null), dir),
    remove: async (path, sha) => {
      const list = versions(path);
      const current = live(list);
      if (current === null) return;
      if (current.sha !== sha) throw new ConflictError();
      localStorage.setItem(key(path), JSON.stringify([...list, { sha: newSha(), text: '', deleted: true }]));
    },
    history: async (path, page = 1) => pageOf(
      [...versions(path)].reverse().map((f) => ({ sha: f.sha, date: new Date(parseInt(f.sha.slice(0, -4), 36)).toISOString() })),
      page,
    ),
    readAt: async (path, commitSha) => {
      const version = versions(path).find((f) => f.sha === commitSha);
      return version && !version.deleted ? version.text : null;
    },
  };
};
