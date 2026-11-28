import { Hono, type Context } from 'hono';
import { z } from 'zod';
import { evaluatePlan } from '../domain';
import { ClientNotFoundError, type ClientService } from './clientService';
import { PlanValidationError, RevisionNotFoundError } from './planService';
import { VersionConflictError } from './revisionStore';
import type { TemplateCatalog } from './templates';
import { TemplateNotFoundError } from './templates';

const clientName = z.string().trim().min(1).max(100);

const createClientSchema = z.union([
  z.object({ name: clientName, templateId: z.string().min(1) }),
  z.object({ name: clientName, plan: z.unknown() }),
]);

const renameClientSchema = z.object({ name: clientName });

const saveRequestSchema = z.object({
  expectedVersion: z.number().int().nonnegative(),
  plan: z.unknown(),
  note: z.string().max(200).optional(),
});

const restoreRequestSchema = z.object({
  expectedVersion: z.number().int().nonnegative(),
});

const versionParam = z.coerce.number().int().positive();

const readJson = async (c: Context): Promise<unknown> => c.req.json().catch(() => undefined);

const toErrorResponse = (c: Context, error: unknown) => {
  if (error instanceof PlanValidationError) {
    return c.json({ error: 'validation', issues: error.issues }, 422);
  }
  if (error instanceof VersionConflictError) {
    return c.json({ error: 'conflict', currentVersion: error.currentVersion }, 409);
  }
  if (error instanceof ClientNotFoundError || error instanceof TemplateNotFoundError || error instanceof RevisionNotFoundError) {
    return c.json({ error: 'not_found', message: error.message }, 404);
  }
  if (error instanceof z.ZodError || error instanceof SyntaxError) {
    return c.json({ error: 'bad_request', message: error.message }, 400);
  }
  console.error(error);
  return c.json({ error: 'internal' }, 500);
};

interface ApiDependencies {
  clients: ClientService;
  templates: TemplateCatalog;
  now?: () => Date;
}

export const createApi = ({ clients, templates, now = () => new Date() }: ApiDependencies) => {
  const api = new Hono();
  api.onError((error, c) => toErrorResponse(c, error));

  api.get('/templates', (c) => c.json(templates.list()));

  api.get('/clients', (c) => c.json(clients.list()));

  api.post('/clients', async (c) => {
    const { name, ...source } = createClientSchema.parse(await readJson(c));
    return c.json(clients.create(name, source), 201);
  });

  api.get('/clients/:id', (c) => c.json(clients.get(c.req.param('id'))));

  api.patch('/clients/:id', async (c) => {
    const { name } = renameClientSchema.parse(await readJson(c));
    return c.json(clients.rename(c.req.param('id'), name));
  });

  api.delete('/clients/:id', (c) => {
    clients.delete(c.req.param('id'));
    return c.body(null, 204);
  });

  const plansOf = (c: Context) => clients.plansOf(c.req.param('id')!);

  api.get('/clients/:id/plan', (c) => c.json(plansOf(c).current()));

  api.put('/clients/:id/plan', async (c) => {
    const body = saveRequestSchema.parse(await readJson(c));
    return c.json(plansOf(c).save(body.plan, body.expectedVersion, body.note));
  });

  api.get('/clients/:id/evaluation', (c) => c.json(evaluatePlan(plansOf(c).current().plan, now())));

  api.get('/clients/:id/revisions', (c) => c.json(plansOf(c).history()));

  api.post('/clients/:id/revisions/:version/restore', async (c) => {
    const version = versionParam.parse(c.req.param('version'));
    const body = restoreRequestSchema.parse(await readJson(c));
    return c.json(plansOf(c).restore(version, body.expectedVersion));
  });

  return new Hono().route('/api', api);
};
