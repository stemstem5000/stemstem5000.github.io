import { useState } from 'react';
import { useDocumentEditor, type Session } from '../useDocumentEditor';
import { clearWorkingCopy } from '../workingCopy';
import { AssetSummaryTable } from './AssetSummaryTable';
import { ChecksPanel } from './ChecksPanel';
import { KpiTiles } from './KpiTiles';
import { PlanForm } from './PlanForm';
import { ProjectionTable } from './ProjectionTable';
import { ReturnsView } from './ReturnsView';
import { RevisionList } from './RevisionList';
import { SaveBar } from './SaveBar';
import { WealthChart } from './WealthChart';

const TABS = [
  { id: 'overview', label: 'Übersicht' },
  { id: 'inputs', label: 'Eingaben' },
  { id: 'projection', label: 'Projektion' },
  { id: 'returns', label: 'Rendite' },
  { id: 'revisions', label: 'Versionen' },
] as const;

type TabId = (typeof TABS)[number]['id'];

interface DocumentWorkspaceProps {
  session: Session;
  onClose: () => void;
}

/** Everything for one client's file: overview, inputs, projection and versions. */
export const DocumentWorkspace = ({ session, onClose }: DocumentWorkspaceProps) => {
  const editor = useDocumentEditor(session);
  const [tab, setTab] = useState<TabId>('overview');
  const { draft, evaluated, validation, document } = editor;

  const close = () => {
    const message = 'Es gibt Änderungen, die noch nicht in der Datei gespeichert sind. Trotzdem schliessen? '
      + 'Sie bleiben als Zwischenstand in diesem Browser erhalten.';
    if (!editor.hasUnsavedWork) {
      clearWorkingCopy(); // everything is in the file; nothing to resume
      onClose();
    } else if (window.confirm(message)) {
      onClose(); // the working copy keeps the unsaved changes
    }
  };

  const issues = validation.ok ? [] : validation.issues;
  // A stored document always holds a valid plan, so there is always a last valid evaluation.
  const { plan, evaluation } = evaluated!;
  const { retirementYear } = plan.assumptions;

  return (
    <main className="app">
      <header className="header">
        <div className="header__title">
          <button type="button" className="button button--ghost" onClick={close}>← Schliessen</button>
          <h1>{document.name}</h1>
        </div>
        <nav className="tabs" role="tablist">
          {TABS.map((t) => (
            <button key={t.id} type="button" role="tab" aria-selected={tab === t.id}
              className={`tab${tab === t.id ? ' tab--active' : ''}`} onClick={() => setTab(t.id)}>
              {t.label}
            </button>
          ))}
        </nav>
      </header>
      <SaveBar editor={editor} />
      {issues.length > 0 && (
        <p className="banner" role="status">
          Eingaben ungültig – angezeigt werden die Zahlen des letzten gültigen Stands.
        </p>
      )}

      {tab === 'overview' && (
        <>
          <KpiTiles summary={evaluation.summary} retirementYear={retirementYear} />
          <WealthChart projection={evaluation.projection} assets={plan.assets} />
          <AssetSummaryTable summary={evaluation.summary} retirementYear={retirementYear} />
          <ChecksPanel checks={evaluation.checks} issues={issues} />
        </>
      )}
      {tab === 'inputs' && (
        <>
          <PlanForm plan={draft} issues={issues} onEdit={editor.edit} />
          <ChecksPanel checks={evaluation.checks} issues={issues} />
        </>
      )}
      {tab === 'projection' && <ProjectionTable projection={evaluation.projection} assets={plan.assets} />}
      {tab === 'returns' && <ReturnsView performance={evaluation.performance} />}
      {tab === 'revisions' && (
        <RevisionList revisions={document.revisions} currentVersion={editor.latest.version}
          disabled={editor.busy || editor.isDirty} onRestore={editor.restore} onDownloadCopy={editor.downloadCopy} />
      )}
    </main>
  );
};
