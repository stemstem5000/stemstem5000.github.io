import type { FinancialPlan } from '../../domain';
import { downloadJson } from '../download';
import type { RevisionInfo } from '../planClient';
import { formatDateTime } from '../format';

interface RevisionListProps {
  revisions: RevisionInfo[];
  currentVersion: number;
  currentPlan: FinancialPlan;
  /** File name for the JSON export, without extension. */
  exportName: string;
  disabled: boolean;
  onRestore: (version: number) => void;
}

export const RevisionList = ({ revisions, currentVersion, currentPlan, exportName, disabled, onRestore }: RevisionListProps) => (
  <section className="card">
    <h2>Versionen</h2>
    <p className="muted">
      Jede Speicherung wird als neue Version abgelegt – nichts wird überschrieben.
      Der Export speichert den aktuellen Stand als JSON-Datei: als Backup, zum Weitergeben
      oder als Vorlage für neue Mandanten (Datei in <code>data/seeds/</code> ablegen).
    </p>
    <button type="button" className="button" onClick={() => downloadJson(`${exportName}.json`, currentPlan)}>
      Als JSON exportieren
    </button>
    <ol className="revisions">
      {revisions.map((r) => (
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
