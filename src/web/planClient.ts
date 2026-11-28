import type { FinancialPlan, ValidationIssue } from '../domain';

export interface PlanRevision {
  version: number;
  savedAt: string;
  note: string;
  plan: FinancialPlan;
}

export interface ClientInfo {
  id: string;
  name: string;
  createdAt: string;
  version: number;
  updatedAt: string;
}

export interface PlanTemplate {
  id: string;
  name: string;
}

export type ClientSource = { templateId: string } | { plan: unknown };

export interface RevisionInfo {
  version: number;
  savedAt: string;
  note: string;
}

export type ApiError =
  | { kind: 'conflict'; currentVersion: number }
  | { kind: 'validation'; issues: ValidationIssue[] }
  | { kind: 'other'; message: string };

export class ApiRequestError extends Error {
  constructor(readonly error: ApiError) {
    super(error.kind);
  }
}

const toApiError = async (response: Response): Promise<ApiError> => {
  const body = await response.json().catch(() => ({}));
  if (response.status === 409) return { kind: 'conflict', currentVersion: body.currentVersion };
  if (response.status === 422) return { kind: 'validation', issues: body.issues ?? [] };
  return { kind: 'other', message: body.message ?? `${response.status} ${body.error ?? response.statusText}` };
};

const request = async <T>(method: string, path: string, body?: unknown): Promise<T> => {
  const response = await fetch(`/api${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    ...(body !== undefined && { body: JSON.stringify(body) }),
  });
  if (!response.ok) throw new ApiRequestError(await toApiError(response));
  return (response.status === 204 ? undefined : response.json()) as Promise<T>;
};

export const clientsApi = {
  list: () => request<ClientInfo[]>('GET', '/clients'),
  get: (id: string) => request<ClientInfo>('GET', `/clients/${encodeURIComponent(id)}`),
  templates: () => request<PlanTemplate[]>('GET', '/templates'),
  create: (name: string, source: ClientSource) => request<ClientInfo>('POST', '/clients', { name, ...source }),
  rename: (id: string, name: string) => request<ClientInfo>('PATCH', `/clients/${encodeURIComponent(id)}`, { name }),
  remove: (id: string) => request<void>('DELETE', `/clients/${encodeURIComponent(id)}`),
};

export type PlanApi = ReturnType<typeof planApiFor>;

/** Plan operations scoped to one client. */
export const planApiFor = (clientId: string) => {
  const base = `/clients/${encodeURIComponent(clientId)}`;
  return {
    load: () => request<PlanRevision>('GET', `${base}/plan`),
    save: (plan: FinancialPlan, expectedVersion: number, note: string) =>
      request<PlanRevision>('PUT', `${base}/plan`, { plan, expectedVersion, note }),
    revisions: () => request<RevisionInfo[]>('GET', `${base}/revisions`),
    restore: (version: number, expectedVersion: number) =>
      request<PlanRevision>('POST', `${base}/revisions/${version}/restore`, { expectedVersion }),
  };
};
