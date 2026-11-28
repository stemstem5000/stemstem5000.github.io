import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { evaluatePlan, validatePlan, type FinancialPlan, type PlanEvaluation } from '../domain';
import { ApiRequestError, planApi, type ApiError, type PlanRevision, type RevisionInfo } from './planClient';

/**
 * Holds the saved revision and the user's working draft. The draft is
 * validated and evaluated live with the same domain code the server uses,
 * so the UI never shows figures computed from inconsistent input.
 */
export const usePlanEditor = () => {
  const [saved, setSaved] = useState<PlanRevision>();
  const [draft, setDraft] = useState<FinancialPlan>();
  const [revisions, setRevisions] = useState<RevisionInfo[]>([]);
  const [error, setError] = useState<ApiError>();
  const [busy, setBusy] = useState(false);

  const apply = useCallback((revision: PlanRevision) => {
    setSaved(revision);
    setDraft(revision.plan);
    setError(undefined);
    planApi.revisions().then(setRevisions).catch(() => setRevisions([]));
  }, []);

  const run = useCallback(
    async (action: () => Promise<PlanRevision>) => {
      setBusy(true);
      try {
        apply(await action());
      } catch (e) {
        setError(e instanceof ApiRequestError ? e.error : { kind: 'other', message: String(e) });
      } finally {
        setBusy(false);
      }
    },
    [apply],
  );

  useEffect(() => {
    void run(planApi.load);
  }, [run]);

  const validation = useMemo(() => (draft ? validatePlan(draft) : undefined), [draft]);
  // While the draft is invalid, keep showing the figures of the last valid state.
  const lastValid = useRef<{ plan: FinancialPlan; evaluation: PlanEvaluation }>(undefined);
  const evaluated = useMemo(() => {
    if (validation?.ok) {
      lastValid.current = { plan: validation.plan, evaluation: evaluatePlan(validation.plan, new Date()) };
    }
    return lastValid.current;
  }, [validation]);
  const isDirty = useMemo(
    () => saved !== undefined && JSON.stringify(saved.plan) !== JSON.stringify(draft),
    [saved, draft],
  );

  return {
    saved,
    draft,
    revisions,
    validation,
    /** Plan and evaluation of the latest valid draft. */
    evaluated,
    isDirty,
    busy,
    error,
    edit: (change: (plan: FinancialPlan) => FinancialPlan) => setDraft((p) => (p ? change(p) : p)),
    discard: () => saved && setDraft(saved.plan),
    reload: () => run(planApi.load),
    save: (note: string) => {
      if (saved && validation?.ok) void run(() => planApi.save(validation.plan, saved.version, note));
    },
    restore: (version: number) => {
      if (saved) void run(() => planApi.restore(version, saved.version));
    },
  };
};

export type PlanEditor = ReturnType<typeof usePlanEditor>;
