import { browserStore, githubStore, type DataStore, type RepoRef } from '../storage/github';

/** The private repository that holds the registry and the households' encrypted plans. */
export const DATA_REPO: RepoRef = { owner: 'stemstem5000', repo: 'meals-data', branch: 'main' };

/**
 * Public half of the admin key: only household lists signed with the matching
 * private key are accepted. Created once in the admin area (#admin).
 */
const PUBLISHED_ADMIN_PUBLIC_KEY: JsonWebKey | null = {
  kty: 'EC',
  crv: 'P-256',
  x: '2NmzGh9nMk8sJcW8bzJ69SrQqWL13Xv4eucPrsJll80',
  y: 'TJVpRU0DTXWoOPvLSIJHVUKooGYolEmKEr0XS6eDZrc',
};

/**
 * Development only (`npm run dev`): the token «dev» uses the browser's local
 * storage instead of GitHub, and a public key can be set in local storage,
 * so the whole flow can be tried without the real repository. Production
 * builds drop this code.
 */
const DEV_TOKEN = 'dev';
const DEV_KEY_STORAGE = 'meal-plan-app:dev-admin-public-key';

export const ADMIN_PUBLIC_KEY: JsonWebKey | null = import.meta.env.DEV && localStorage.getItem(DEV_KEY_STORAGE)
  ? (JSON.parse(localStorage.getItem(DEV_KEY_STORAGE)!) as JsonWebKey)
  : PUBLISHED_ADMIN_PUBLIC_KEY;

export const openDataStore = (token: string): DataStore =>
  import.meta.env.DEV && token === DEV_TOKEN ? browserStore('meal-plan-app:dev-repo') : githubStore(DATA_REPO, token);
