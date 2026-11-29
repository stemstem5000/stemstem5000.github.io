import { useState } from 'react';
import { useDocumentEditor, type Session } from '../useDocumentEditor';
import { clearWorkingCopy } from '../workingCopy';
import { BudgetForm } from './BudgetForm';
import { CategoryTable } from './CategoryTable';
import { ChecksPanel } from './ChecksPanel';
import { BudgetChart } from './BudgetChart';
import { KpiTiles } from './KpiTiles';
import { RevisionList } from './RevisionList';
import { SaveBar } from './SaveBar';

const TABS = [
  { id: 'overview', label: 'Übersicht' },
  { id: 'inputs', label: 'Eingaben' },
  { id: 'revisions', label: 'Versionen' },
] as const;

type TabId = (typeof TABS)[number]['id'];

interface DocumentWorkspaceProps {
  session: Session;
  onClose: () => void;
}

/** Everything for one budget file: overview, inputs and versions. */
export const DocumentWorkspace = ({ session, onClose }: DocumentWorkspaceProps) => {
  const editor = useDocumentEditor(session);
  const [tab, setTab] = useState<TabId>(() => {
    // A brand-new, still empty budget starts with the inputs; everything else with the overview.
    const isEmptyNew = !session.savedToFile && session.document.revisions.length === 1 && editor.draft.incomes.length === 0;
    return isEmptyNew ? 'inputs' : 'overview';
  });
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
  const { evaluation } = evaluated;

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
          <KpiTiles summary={evaluation.summary} />
          <BudgetChart evaluation={evaluation} />
          <div className="grid-2">
            <CategoryTable summary={evaluation.summary} />
            <ChecksPanel checks={evaluation.checks} issues={issues} />
          </div>
        </>
      )}
      {tab === 'inputs' && (
        <div className="grid-2 grid-2--inputs">
          <BudgetForm budget={draft} summary={evaluation.summary} issues={issues} onEdit={editor.edit} />
          <div className="stack sticky-side">
            <KpiTiles summary={evaluation.summary} compact />
            <ChecksPanel checks={evaluation.checks} issues={issues} />
          </div>
        </div>
      )}
      {tab === 'revisions' && (
        <RevisionList revisions={document.revisions} currentVersion={editor.latest.version}
          disabled={editor.busy || editor.isDirty} onRestore={editor.restore} onDownloadCopy={editor.downloadCopy} />
      )}
    </main>
  );
};
