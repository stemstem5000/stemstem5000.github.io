import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import type { Asset, Projection } from '../../domain';
import { formatChf, formatCompact } from '../format';

/** Categorical slots in fixed order: colour follows the asset's position, never its rank. */
const SERIES_VARS = ['--series-1', '--series-2', '--series-3', '--series-4', '--series-5', '--series-6', '--series-7', '--series-8'];

interface WealthChartProps {
  projection: Projection;
  assets: Asset[];
}

export const WealthChart = ({ projection, assets }: WealthChartProps) => {
  const data = projection.rows.map((row) => ({ year: row.year, ...row.balances }));
  // Cash at the bottom of the stack in neutral grey; invested assets keep their colour slot.
  const cash = assets.filter((asset) => asset.category === 'cash');
  const invested = assets.filter((asset) => asset.category !== 'cash');
  const series = [
    ...cash.map((asset) => ({ key: asset.id, name: asset.name, color: 'var(--series-neutral)' })),
    ...invested.map((asset, i) => ({
      key: asset.id,
      name: asset.name,
      color: `var(${SERIES_VARS[i % SERIES_VARS.length]})`,
    })),
  ];

  return (
    <section className="card">
      <h2>Vermögensentwicklung</h2>
      <p className="muted">Jahresendbestand pro Anlage, gestapelt (nominal)</p>
      <ul className="legend">
        {[...series].reverse().map((s) => (
          <li key={s.key}>
            <span className="legend__swatch" style={{ background: s.color }} aria-hidden />
            {s.name}
          </li>
        ))}
      </ul>
      <div className="chart">
        <ResponsiveContainer width="100%" height={340}>
          <AreaChart data={data} margin={{ top: 8, right: 8, bottom: 0, left: 8 }}>
            <CartesianGrid vertical={false} stroke="var(--grid)" />
            <XAxis dataKey="year" tickLine={false} axisLine={{ stroke: 'var(--axis)' }} tick={{ fill: 'var(--text-muted)', fontSize: 12 }} minTickGap={24} />
            <YAxis tickFormatter={formatCompact} tickLine={false} axisLine={false} tick={{ fill: 'var(--text-muted)', fontSize: 12 }} width={56} />
            <Tooltip
              formatter={(value) => formatChf(Number(value))}
              labelFormatter={(year) => `Ende ${year}`}
              cursor={{ stroke: 'var(--axis)', strokeWidth: 1 }}
              contentStyle={{ background: 'var(--surface-1)', border: '1px solid var(--border)', borderRadius: 8, color: 'var(--text-primary)' }}
              itemStyle={{ color: 'var(--text-primary)' }}
              itemSorter={(item) => -Number(item.value)}
            />
            {series.map((s) => (
              <Area
                key={s.key}
                type="monotone"
                dataKey={s.key}
                name={s.name}
                stackId="wealth"
                stroke="var(--surface-1)"
                strokeWidth={2}
                fill={s.color}
                fillOpacity={0.9}
                isAnimationActive={false}
              />
            ))}
          </AreaChart>
        </ResponsiveContainer>
      </div>
    </section>
  );
};
