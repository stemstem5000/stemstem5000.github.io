import type { BudgetSummary } from '../../domain';
import { formatChf, formatPercent } from '../format';

interface Tile {
  label: string;
  value: string;
  detail: string;
  tone?: 'good' | 'critical';
}

const tilesFor = ({ income, expenses, unassigned, assignedShare, categories }: BudgetSummary): Tile[] => [
  { label: 'Einkommen / Monat', value: formatChf(income), detail: `${formatChf(income * 12)} pro Jahr` },
  { label: 'Verteilt', value: formatChf(expenses), detail: `${formatPercent(assignedShare)} vom Einkommen · ${categories.length} Kategorien` },
  unassigned >= 0
    ? { label: 'Nicht verteilt', value: formatChf(unassigned), detail: unassigned === 0 ? 'Jeder Franken hat eine Aufgabe' : 'Noch frei verfügbar', tone: 'good' }
    : { label: 'Fehlbetrag', value: formatChf(-unassigned), detail: 'Mehr verteilt als eingenommen', tone: 'critical' },
];

export const KpiTiles = ({ summary, compact = false }: { summary: BudgetSummary; compact?: boolean }) => (
  <section className={`kpis${compact ? ' kpis--compact' : ''}`} aria-label="Kennzahlen">
    {tilesFor(summary).map((tile) => (
      <article key={tile.label} className="card kpi">
        <h3 className="kpi__label">{tile.label}</h3>
        <p className={`kpi__value${tile.tone ? ` kpi__value--${tile.tone}` : ''}`}>{tile.value}</p>
        <p className="kpi__detail">{tile.detail}</p>
      </article>
    ))}
  </section>
);
