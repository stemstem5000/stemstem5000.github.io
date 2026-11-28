import type { Revision } from '../../storage/budgetDocument';
import { formatDateTime } from '../format';

interface RevisionListProps {
  /** Oldest first, as stored in the file. */
  revisions: Revision[];
  currentVersion: number;
  disabled: boolean;
  onRestore: (version: number) => void;
  onDownloadCopy: () => void;
}

export const RevisionList = ({ revisions, currentVersion, disabled, onRestore, onDownloadCopy }: RevisionListProps) => (
  <section className="card">
    <h2>Versionen</h2>
    <p className="muted">
      Jede Speicherung wird als neue Version in der Datei abgelegt – nichts wird überschrieben.
      Wiederherstellen legt den alten Stand als neue Version an.
    </p>
    <button type="button" className="button" onClick={onDownloadCopy}>Kopie der Datei herunterladen</button>
    <ol className="revisions">
      {[...revisions].reverse().map((r) => (
        <li key={r.version} className="revision">
          <span className="revision__version">v{r.version}</span>
          <span className="revision__meta">
            {formatDateTime(r.savedAt)}
            {r.note && <span className="muted"> · {r.note}</span>}
          </span>
          {r.version === currentVersion ? (
            <span className="tag">aktuell</span>
          ) : (
            <button type="button" className="button button--ghost" disabled={disabled} onClick={() => onRestore(r.version)}>
              Wiederherstellen
            </button>
          )}
        </li>
      ))}
    </ol>
  </section>
);
