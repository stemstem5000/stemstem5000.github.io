import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { serve } from '@hono/node-server';
import { serveStatic } from '@hono/node-server/serve-static';
import { createApi } from './app';
import { PlanService } from './planService';
import { SqliteRevisionStore } from './revisionStore';
import { loadInitialPlan } from './initialPlan';

const port = Number(process.env.API_PORT ?? 3001);
const databasePath = resolve(process.env.DATABASE_PATH ?? 'data/finanzapp.db');
const seedPath = resolve(process.env.SEED_PATH ?? 'data/seed.json');
const isProduction = process.env.NODE_ENV === 'production';

mkdirSync(dirname(databasePath), { recursive: true });
const store = new SqliteRevisionStore(databasePath);
const service = new PlanService(store);
service.initialize(() => loadInitialPlan(seedPath));

const app = createApi(service);
if (isProduction) {
  app.use('/*', serveStatic({ root: './dist' }));
  app.get('*', serveStatic({ path: './dist/index.html' }));
}

serve({ fetch: app.fetch, port }, () => {
  console.log(`Finanzapp ${isProduction ? '' : 'API '}läuft auf http://localhost:${port}`);
  console.log(`Datenbank: ${databasePath}`);
});

const shutdown = () => {
  store.close();
  process.exit(0);
};
process.on('SIGINT', shutdown);
process.on('SIGTERM', shutdown);
