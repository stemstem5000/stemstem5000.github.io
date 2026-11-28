import { Cell, Pie, PieChart as RechartsPieChart, ResponsiveContainer, Tooltip } from 'recharts';
import type { BudgetSummary } from '../../domain';
import { formatChf, formatPercent } from '../format';
import { categoryColor } from './colors';

interface Slice {
  key: string;
  name: string;
  value: number;
  color: string;
}

const slicesFor = (summary: BudgetSummary): Slice[] => [
  ...summary.categories
    .map((c, index) => ({ key: c.id, name: c.name, value: c.total, color: categoryColor(index) }))
    .filter((s) => s.value > 0),
  ...(summary.unassigned > 0
    ? [{ key: '__unassigned', name: 'Nicht verteilt', value: summary.unassigned, color: 'var(--series-neutral)' }]
    : []),
];

/** Donut of the categories as share of income (rendered inside BudgetChart). */
export const PieChart = ({ summary }: { summary: BudgetSummary }) => {
  if (summary.unassigned < 0) {
    return (
      <p className="empty">
        Es ist {formatChf(-summary.unassigned)} mehr verteilt als eingenommen – mehr als 100 % lassen sich nicht als
        Torte zeigen. Das Flussdiagramm zeigt den Fehlbetrag.
      </p>
    );
  }

  const slices = slicesFor(summary);
  return (
    <div className="pie">
      <div className="pie__chart">
        <ResponsiveContainer width="100%" height={300}>
          <RechartsPieChart>
            <Pie data={slices} dataKey="value" nameKey="name" innerRadius="62%" outerRadius="96%"
              paddingAngle={1} stroke="var(--surface-1)" strokeWidth={2} startAngle={90} endAngle={-270} isAnimationActive={false}>
              {slices.map((s) => <Cell key={s.key} fill={s.color} />)}
            </Pie>
            <Tooltip
              formatter={(value) => `${formatChf(Number(value))} · ${formatPercent(Number(value) / summary.income)}`}
              contentStyle={{ background: 'var(--surface-1)', border: '1px solid var(--border)', borderRadius: 8, color: 'var(--text-primary)' }}
              itemStyle={{ color: 'var(--text-primary)' }}
            />
          </RechartsPieChart>
        </ResponsiveContainer>
        <div className="pie__center" aria-hidden>
          <span className="pie__center-label">Einkommen</span>
          <span className="pie__center-value">{formatChf(summary.income)}</span>
        </div>
      </div>
      <ul className="pie__legend">
        {slices.map((s) => (
          <li key={s.key}>
            <span className="legend__swatch" style={{ background: s.color }} aria-hidden />
            <span className="pie__legend-name">{s.name}</span>
            <span className="pie__legend-value">{formatChf(s.value)}</span>
            <span className="pie__legend-share">{formatPercent(s.value / summary.income)}</span>
          </li>
        ))}
      </ul>
    </div>
  );
};
