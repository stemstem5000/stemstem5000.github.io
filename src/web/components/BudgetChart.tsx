import { useState } from 'react';
import type { BudgetEvaluation } from '../../domain';
import { FlowChart } from './FlowChart';
import { PieChart } from './PieChart';

const VIEWS = [
  { id: 'flow', label: 'Fluss', title: 'Flussdiagramm', subtitle: 'Wohin dein Einkommen jeden Monat fliesst' },
  { id: 'pie', label: 'Torte', title: 'Verteilung', subtitle: 'Anteil der Kategorien am Einkommen' },
] as const;

type ViewId = (typeof VIEWS)[number]['id'];

/** Only a display preference, so it is kept in the browser rather than in the budget file. */
const STORAGE_KEY = 'budget-app:chart-view';

const loadView = (): ViewId => {
  try {
    return localStorage.getItem(STORAGE_KEY) === 'pie' ? 'pie' : 'flow';
  } catch {
    return 'flow';
  }
};

/** Chart card that switches between the flow diagram and a donut. */
export const BudgetChart = ({ evaluation }: { evaluation: BudgetEvaluation }) => {
  const [view, setView] = useState<ViewId>(loadView);
  const current = VIEWS.find((v) => v.id === view)!;
  const isEmpty = evaluation.flow.links.length === 0;

  const choose = (id: ViewId) => {
    setView(id);
    try {
      localStorage.setItem(STORAGE_KEY, id);
    } catch {
      // Not remembered; fine.
    }
  };

  return (
    <section className="card">
      <div className="card__head">
        <div>
          <h2>{current.title}</h2>
          <p className="muted">{current.subtitle}</p>
        </div>
        <div className="segmented" role="radiogroup" aria-label="Diagrammart">
          {VIEWS.map((v) => (
            <button key={v.id} type="button" role="radio" aria-checked={view === v.id}
              className={`segmented__option${view === v.id ? ' segmented__option--active' : ''}`} onClick={() => choose(v.id)}>
              {v.label}
            </button>
          ))}
        </div>
      </div>
      {isEmpty ? (
        <p className="empty">Trage unter «Eingaben» ein Einkommen und Kategorien ein, dann erscheint hier das Diagramm.</p>
      ) : view === 'flow' ? (
        <FlowChart flow={evaluation.flow} />
      ) : (
        <PieChart summary={evaluation.summary} />
      )}
    </section>
  );
};
