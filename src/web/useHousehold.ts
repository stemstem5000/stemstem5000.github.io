import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { mergePlans, validateMealPlan, type MealPlan } from '../domain';
import type { DataStore } from '../storage/github';
import { loadHousehold, MissingHouseholdError, saveHousehold, type Household, type Synced } from '../storage/householdSync';
import { storeSeenRevision } from './device';
import { describeError } from './errors';

/**
 * Every save is a commit in the data repository, so typing must not save each
 * pause. A finished step (closing a dialog, a click in the plan) is saved
 * shortly after; anything else at the latest this long after the last change.
 */
const IDLE_SAVE_DELAY_MS = 30_000;
/** After a finished step; several clicks in a row become one save. */
const STEP_SAVE_DELAY_MS = 5_000;
/** After a failed save, try again after this long. */
const RETRY_DELAY_MS = 15_000;
/** How often to look for changes made on other devices. */
const POLL_INTERVAL_MS = 30_000;

const same = (a: MealPlan, b: MealPlan) => JSON.stringify(a) === JSON.stringify(b);

export type SyncStatus = 'saved' | 'pending' | 'saving' | 'invalid' | 'error';

/**
 * One household's plan, shared by several devices: edits are saved
 * automatically, changes from other devices are picked up regularly and
 * merged if both sides changed something at the same time.
 */
export const useHousehold = (store: DataStore, household: Household, initial: Synced) => {
  const [synced, setSynced] = useState(initial);
  const [draft, setDraft] = useState(initial.plan);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string>();
  const [notice, setNotice] = useState<string>();
  /** A finished step is waiting to be saved. */
  const [stepDone, setStepDone] = useState(false);

  // Async work reads the latest state through refs.
  const syncedRef = useRef(synced);
  const draftRef = useRef(draft);
  const busyRef = useRef(false);
  draftRef.current = draft;

  const validation = useMemo(() => validateMealPlan(draft), [draft]);
  const dirty = !same(draft, synced.plan);

  const apply = (next: Synced) => {
    syncedRef.current = next;
    setSynced(next);
  };

  const save = useCallback(async () => {
    const plan = draftRef.current;
    const valid = validateMealPlan(plan);
    if (busyRef.current || !valid.ok || same(plan, syncedRef.current.plan)) return;
    busyRef.current = true;
    setSaving(true);
    try {
      const result = await saveHousehold(store, household, syncedRef.current, valid.plan, new Date());
      apply(result.synced);
      setStepDone(false);
      // Keep edits made while saving: merge them onto what was saved.
      setDraft((current) => (same(current, plan) ? result.synced.plan : mergePlans(plan, current, result.synced.plan)));
      setError(undefined);
      if (result.merged) setNotice('Änderungen von einem anderen Gerät wurden mit deinen zusammengeführt.');
    } catch (e) {
      setError(describeError(e));
    } finally {
      busyRef.current = false;
      setSaving(false);
    }
  }, [store, household]);

  /** Loads changes made elsewhere, unless there is unsaved work (which is merged when it is saved). */
  const refresh = useCallback(async () => {
    if (busyRef.current || !same(draftRef.current, syncedRef.current.plan)) return;
    busyRef.current = true;
    try {
      // Rejects a file older than the one this device has: someone wrote an old version back.
      const latest = await loadHousehold(store, household, syncedRef.current.revision);
      if (latest === null) throw new MissingHouseholdError();
      if (latest.sha !== syncedRef.current.sha && same(draftRef.current, syncedRef.current.plan)) {
        apply(latest);
        setDraft(latest.plan);
        setNotice('Der Plan wurde auf einem anderen Gerät geändert und ist jetzt aktuell.');
      }
      setError(undefined);
    } catch (e) {
      setError(describeError(e));
    } finally {
      busyRef.current = false;
    }
  }, [store, household]);

  // Remember the newest revision seen, so an older file is noticed later, also after a restart.
  useEffect(() => storeSeenRevision(household.id, synced.kdf.salt, synced.revision), [household.id, synced]);

  // Save automatically: soon after a finished step, otherwise once the edits have rested a while.
  useEffect(() => {
    if (!dirty || !validation.ok || saving) return;
    const delay = error ? RETRY_DELAY_MS : stepDone ? STEP_SAVE_DELAY_MS : IDLE_SAVE_DELAY_MS;
    const timer = window.setTimeout(() => void save(), delay);
    return () => window.clearTimeout(timer);
  }, [draft, dirty, validation.ok, saving, error, stepDone, save]);

  // Look for changes from other devices regularly and whenever the app comes back to the front.
  useEffect(() => {
    const onVisibility = () => {
      if (document.visibilityState === 'visible') void refresh();
      else void save(); // leaving the app: save right away
    };
    // A phone may close the page without a visibility change.
    const onPageHide = () => void save();
    window.addEventListener('pagehide', onPageHide);
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') void refresh();
    }, POLL_INTERVAL_MS);
    document.addEventListener('visibilitychange', onVisibility);
    window.addEventListener('focus', onVisibility);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('focus', onVisibility);
      window.removeEventListener('pagehide', onPageHide);
    };
  }, [refresh, save]);

  useEffect(() => {
    if (!dirty) return;
    const warn = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [dirty]);

  const status: SyncStatus = saving ? 'saving' : error ? 'error' : !dirty ? 'saved' : validation.ok ? 'pending' : 'invalid';

  return {
    draft,
    synced,
    validation,
    status,
    error,
    notice,
    dismissNotice: () => setNotice(undefined),
    edit: (change: (plan: MealPlan) => MealPlan) => setDraft((plan) => change(plan)),
    /** A step is finished (dialog closed, click in the plan): save soon instead of waiting. */
    stepDone: () => setStepDone(true),
    /** Makes an older version the current plan; it is saved right after. */
    replace: (plan: MealPlan) => {
      setDraft(plan);
      setStepDone(true);
    },
    saveNow: () => void save(),
    refresh: () => void refresh(),
  };
};

export type HouseholdEditor = ReturnType<typeof useHousehold>;
