import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { serve } from '@hono/node-server';
import { serveStatic } from '@hono/node-server/serve-static';
import { createApi } from './app';
import { ClientService } from './clientService';
import { openDatabase } from './database';
import { TemplateCatalog } from './templates';

const port = Number(process.env.API_PORT ?? 3001);
const databasePath = resolve(process.env.DATABASE_PATH ?? 'data/finanzapp.db');
const seedDirectory = resolve(process.env.SEED_DIR ?? 'data/seeds');
const isProduction = process.env.NODE_ENV === 'production';

mkdirSync(dirname(databasePath), { recursive: true });
const db = openDatabase(databasePath);
const templates = new TemplateCatalog(seedDirectory);
const clients = new ClientService(db, templates);

const app = createApi({ clients, templates });
if (isProduction) {
  app.use('/*', serveStatic({ root: './dist' }));
  app.get('*', serveStatic({ path: './dist/index.html' }));
}

serve({ fetch: app.fetch, port }, () => {
  console.log(`Finanzapp ${isProduction ? '' : 'API '}läuft auf http://localhost:${port}`);
  console.log(`Datenbank: ${databasePath}`);
  console.log(`Vorlagen:  ${seedDirectory}`);
});

const shutdown = () => {
  db.close();
  process.exit(0);
};
process.on('SIGINT', shutdown);
process.on('SIGTERM', shutdown);
