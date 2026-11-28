import { Hono, type Context } from 'hono';
import { z } from 'zod';
import { evaluatePlan } from '../domain';
import { PlanService, PlanValidationError, RevisionNotFoundError } from './planService';
import { VersionConflictError } from './revisionStore';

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
  if (error instanceof RevisionNotFoundError) {
    return c.json({ error: 'not_found', version: error.version }, 404);
  }
  if (error instanceof z.ZodError) {
    return c.json({ error: 'bad_request', issues: error.issues }, 400);
  }
  console.error(error);
  return c.json({ error: 'internal' }, 500);
};

export const createApi = (service: PlanService, now: () => Date = () => new Date()) => {
  const api = new Hono();

  api.onError((error, c) => toErrorResponse(c, error));

  api.get('/plan', (c) => c.json(service.current()));

  api.put('/plan', async (c) => {
    const body = saveRequestSchema.parse(await readJson(c));
    return c.json(service.save(body.plan, body.expectedVersion, body.note));
  });

  api.get('/evaluation', (c) => c.json(evaluatePlan(service.current().plan, now())));

  api.get('/revisions', (c) => c.json(service.history()));

  api.post('/revisions/:version/restore', async (c) => {
    const version = versionParam.parse(c.req.param('version'));
    const body = restoreRequestSchema.parse(await readJson(c));
    return c.json(service.restore(version, body.expectedVersion));
  });

  return new Hono().route('/api', api);
};
