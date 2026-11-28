import type { FinancialPlan, ValidationIssue } from '../domain';

export interface PlanRevision {
  version: number;
  savedAt: string;
  note: string;
  plan: FinancialPlan;
}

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
  return { kind: 'other', message: `${response.status} ${body.error ?? response.statusText}` };
};

const request = async <T>(method: string, path: string, body?: unknown): Promise<T> => {
  const response = await fetch(`/api${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    ...(body !== undefined && { body: JSON.stringify(body) }),
  });
  if (!response.ok) throw new ApiRequestError(await toApiError(response));
  return response.json() as Promise<T>;
};

export const planApi = {
  load: () => request<PlanRevision>('GET', '/plan'),
  save: (plan: FinancialPlan, expectedVersion: number, note: string) =>
    request<PlanRevision>('PUT', '/plan', { plan, expectedVersion, note }),
  revisions: () => request<RevisionInfo[]>('GET', '/revisions'),
  restore: (version: number, expectedVersion: number) =>
    request<PlanRevision>('POST', `/revisions/${version}/restore`, { expectedVersion }),
};
