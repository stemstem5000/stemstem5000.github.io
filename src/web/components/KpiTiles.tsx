import type { PlanSummary } from '../../domain';
import { formatChf, formatPercent } from '../format';

interface Tile {
  label: string;
  value: string;
  detail: string;
}

const tilesFor = ({ wealth, pension, savings }: PlanSummary, retirementYear: number): Tile[] => [
  {
    label: 'Vermögen heute',
    value: formatChf(wealth.current),
    detail: `${formatPercent(wealth.availableShare)} frei verfügbar`,
  },
  {
    label: `Vermögen ${retirementYear} (nominal)`,
    value: formatChf(wealth.atRetirementNominal),
    detail: `real ${formatChf(wealth.atRetirementReal)}`,
  },
  {
    label: 'Rente pro Monat',
    value: formatChf(pension.totalMonthly),
    detail: `Bedarf ${formatChf(pension.requiredMonthly)} · Überschuss ${formatChf(pension.surplusMonthly)}`,
  },
  {
    label: 'Sparrate pro Monat',
    value: formatChf(savings.monthly),
    detail: `Sparquote ${formatPercent(savings.rate)}`,
  },
];

export const KpiTiles = ({ summary, retirementYear }: { summary: PlanSummary; retirementYear: number }) => (
  <section className="kpis" aria-label="Kennzahlen">
    {tilesFor(summary, retirementYear).map((tile) => (
      <article key={tile.label} className="card kpi">
        <h3 className="kpi__label">{tile.label}</h3>
        <p className="kpi__value">{tile.value}</p>
        <p className="kpi__detail">{tile.detail}</p>
      </article>
    ))}
  </section>
);
