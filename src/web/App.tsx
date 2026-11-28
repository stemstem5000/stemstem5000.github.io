import { useState } from 'react';
import { AssetSummaryTable } from './components/AssetSummaryTable';
import { ChecksPanel } from './components/ChecksPanel';
import { KpiTiles } from './components/KpiTiles';
import { PlanForm } from './components/PlanForm';
import { ProjectionTable } from './components/ProjectionTable';
import { RevisionList } from './components/RevisionList';
import { SaveBar } from './components/SaveBar';
import { WealthChart } from './components/WealthChart';
import { usePlanEditor } from './usePlanEditor';

const TABS = [
  { id: 'overview', label: 'Übersicht' },
  { id: 'inputs', label: 'Eingaben' },
  { id: 'projection', label: 'Projektion' },
  { id: 'revisions', label: 'Versionen' },
] as const;

type TabId = (typeof TABS)[number]['id'];

export const App = () => {
  const editor = usePlanEditor();
  const [tab, setTab] = useState<TabId>('overview');
  const { draft, evaluated, validation, saved } = editor;

  if (!draft || !saved || !evaluated) {
    return <main className="app"><p className="muted">{editor.error ? 'Plan konnte nicht geladen werden.' : 'Lade …'}</p></main>;
  }

  const issues = validation && !validation.ok ? validation.issues : [];
  const { plan, evaluation } = evaluated;
  const { retirementYear } = plan.assumptions;

  return (
    <main className="app">
      <header className="header">
        <h1>Finanzplan</h1>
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
        <div className="grid-2 grid-2--inputs">
          <PlanForm plan={draft} issues={issues} onEdit={editor.edit} />
          <ChecksPanel checks={evaluation.checks} issues={issues} />
        </div>
      )}
      {tab === 'projection' && <ProjectionTable projection={evaluation.projection} assets={plan.assets} />}
      {tab === 'revisions' && (
        <RevisionList revisions={editor.revisions} currentVersion={saved.version} currentPlan={saved.plan}
          disabled={editor.busy || editor.isDirty} onRestore={editor.restore} />
      )}
    </main>
  );
};
