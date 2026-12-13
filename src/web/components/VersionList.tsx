import { useEffect, useState } from 'react';
import type { MealPlan } from '../../domain';
import type { Commit, DataStore } from '../../storage/github';
import { householdPath } from '../../storage/householdFile';
import { loadVersion, type Household } from '../../storage/householdSync';
import { describeError } from '../errors';
import { formatDateTime } from '../format';

interface VersionListProps {
  store: DataStore;
  household: Household;
  /** sha of the version that is current, to mark it. */
  currentSha: string;
  disabled: boolean;
  onRestore: (plan: MealPlan) => void;
}

/** Every save is a commit in the data repository; older states can be brought back. */
export const VersionList = ({ store, household, currentSha, disabled, onRestore }: VersionListProps) => {
  const [commits, setCommits] = useState<Commit[]>();
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState<string>();

  useEffect(() => {
    let active = true;
    store.history(householdPath(household.id)).then(
      (list) => active && setCommits(list),
      (e: unknown) => active && setError(describeError(e)),
    );
    return () => {
      active = false;
    };
  }, [store, household, currentSha]);

  const restore = async (commit: Commit) => {
    if (!window.confirm(`Den Stand vom ${formatDateTime(commit.date)} wiederherstellen? Der jetzige Stand bleibt als Version erhalten.`)) return;
    setBusy(commit.sha);
    try {
      const version = await loadVersion(store, household, commit.sha);
      if (version) onRestore(version.plan);
    } catch (e) {
      setError(describeError(e));
    } finally {
      setBusy(undefined);
    }
  };

  return (
    <section className="card">
      <h2>Versionen</h2>
      <p className="muted">
        Jede Speicherung ist eine eigene Version – nichts geht verloren. Wiederherstellen macht einen alten Stand
        wieder zum aktuellen.
      </p>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
      {commits === undefined && !error && <p className="muted">Lade …</p>}
      <ol className="revisions">
        {commits?.map((commit, index) => (
          <li key={commit.sha} className="revision">
            <span className="revision__version">v{commits.length - index}</span>
            <span className="revision__meta">{commit.date ? formatDateTime(commit.date) : commit.sha.slice(0, 7)}</span>
            {index === 0 ? (
              <span className="tag">aktuell</span>
            ) : (
              <button type="button" className="button button--ghost" disabled={disabled || busy !== undefined} onClick={() => void restore(commit)}>
                {busy === commit.sha ? 'Lade …' : 'Wiederherstellen'}
              </button>
            )}
          </li>
        ))}
      </ol>
    </section>
  );
};
