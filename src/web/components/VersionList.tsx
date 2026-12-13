import { useEffect, useState } from 'react';
import type { MealPlan } from '../../domain';
import type { Commit, DataStore } from '../../storage/github';
import { householdPath } from '../../storage/householdFile';
import { loadVersion, type Household } from '../../storage/householdSync';
import { describeError } from '../errors';
import { formatDateTime } from '../format';
import { groupCommits } from '../versionGroups';

/** How many sessions are shown at first; more on demand. */
const PAGE = 10;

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
  const [shown, setShown] = useState(PAGE);
  /** Sessions whose single saves are shown. */
  const [expanded, setExpanded] = useState<Set<string>>(new Set());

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

  const groups = commits ? groupCommits(commits) : [];
  const when = (commit: Commit) => (commit.date ? formatDateTime(commit.date) : commit.sha.slice(0, 7));
  const restoreButton = (commit: Commit) => (
    <button type="button" className="button button--ghost" disabled={disabled || busy !== undefined} onClick={() => void restore(commit)}>
      {busy === commit.sha ? 'Lade …' : 'Wiederherstellen'}
    </button>
  );
  const toggle = (sha: string) => setExpanded((current) => {
    const next = new Set(current);
    if (next.has(sha)) next.delete(sha);
    else next.add(sha);
    return next;
  });

  return (
    <section className="card">
      <h2>Versionen</h2>
      <p className="muted">
        Jede Speicherung bleibt erhalten. Speicherungen kurz nacheinander sind hier zu einer Bearbeitung zusammengefasst.
        Wiederherstellen macht einen alten Stand wieder zum aktuellen.
      </p>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
      {commits === undefined && !error && <p className="muted">Lade …</p>}
      <ol className="revisions">
        {groups.slice(0, shown).map((group, index) => {
          const open = expanded.has(group.latest.sha);
          const older = group.commits.slice(1);
          return (
            <li key={group.latest.sha} className="revision revision--group">
              <div className="revision__row">
                <span className="revision__meta">
                  {when(group.latest)}
                  {older.length > 0 && (
                    <button type="button" className="link-button revision__count" aria-expanded={open} onClick={() => toggle(group.latest.sha)}>
                      {open ? '▾' : '▸'} {group.commits.length} Speicherungen
                    </button>
                  )}
                </span>
                {index === 0 ? <span className="tag">aktuell</span> : restoreButton(group.latest)}
              </div>
              {open && (
                <ol className="revisions revisions--nested">
                  {older.map((commit) => (
                    <li key={commit.sha} className="revision">
                      <span className="revision__meta">{when(commit)}</span>
                      {restoreButton(commit)}
                    </li>
                  ))}
                </ol>
              )}
            </li>
          );
        })}
      </ol>
      {groups.length > shown && (
        <button type="button" className="button button--ghost" onClick={() => setShown((n) => n + PAGE)}>Ältere anzeigen</button>
      )}
    </section>
  );
};
