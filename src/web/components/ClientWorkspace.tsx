import { useState } from 'react';
import { usePlanEditor } from '../usePlanEditor';
import { AssetSummaryTable } from './AssetSummaryTable';
import { ChecksPanel } from './ChecksPanel';
import { KpiTiles } from './KpiTiles';
import { PlanForm } from './PlanForm';
import { ProjectionTable } from './ProjectionTable';
import { RevisionList } from './RevisionList';
import { SaveBar } from './SaveBar';
import { WealthChart } from './WealthChart';

const TABS = [
  { id: 'overview', label: 'Übersicht' },
  { id: 'inputs', label: 'Eingaben' },
  { id: 'projection', label: 'Projektion' },
  { id: 'revisions', label: 'Versionen' },
] as const;

type TabId = (typeof TABS)[number]['id'];

interface ClientWorkspaceProps {
  clientId: string;
  onSwitchClient: () => void;
}

/** Everything for one client: overview, inputs, projection and versions. */
export const ClientWorkspace = ({ clientId, onSwitchClient }: ClientWorkspaceProps) => {
  const editor = usePlanEditor(clientId);
  const [tab, setTab] = useState<TabId>('overview');
  const { draft, evaluated, validation, saved } = editor;

  if (!draft || !saved || !evaluated) {
    return (
      <main className="app">
        <p className="muted">{editor.error ? 'Mandant konnte nicht geladen werden.' : 'Lade …'}</p>
        {editor.error && <button type="button" className="button" onClick={onSwitchClient}>Zur Mandantenauswahl</button>}
      </main>
    );
  }

  const issues = validation && !validation.ok ? validation.issues : [];
  const { plan, evaluation } = evaluated;
  const { retirementYear } = plan.assumptions;

  return (
    <main className="app">
      <header className="header">
        <div className="header__title">
          <button type="button" className="button button--ghost" onClick={onSwitchClient}
            disabled={editor.isDirty} title={editor.isDirty ? 'Zuerst speichern oder verwerfen' : undefined}>
            ← Mandanten
          </button>
          <h1>{editor.clientName ?? 'Finanzplan'}</h1>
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
        <div className="grid-2 grid-2--inputs">
          <PlanForm plan={draft} issues={issues} onEdit={editor.edit} />
          <ChecksPanel checks={evaluation.checks} issues={issues} />
        </div>
      )}
      {tab === 'projection' && <ProjectionTable projection={evaluation.projection} assets={plan.assets} />}
      {tab === 'revisions' && (
        <RevisionList revisions={editor.revisions} currentVersion={saved.version} currentPlan={saved.plan} exportName={editor.clientName ?? 'finanzplan'}
          disabled={editor.busy || editor.isDirty} onRestore={editor.restore} />
      )}
    </main>
  );
};
