import type { Asset, Projection, RowKind } from '../../domain';
import { formatChf, formatPercent } from '../format';

const KIND_LABEL: Record<RowKind, string> = { actual: 'Ist', estimate: 'Schätzung', forecast: 'Prognose' };

export const ProjectionTable = ({ projection, assets }: { projection: Projection; assets: Asset[] }) => (
  <section className="card">
    <h2>Projektion</h2>
    <p className="muted">
      «Wert bei Pension» = Bestand des Jahres, ohne weitere Einzahlungen bis zur Pensionierung verzinst.
    </p>
    <div className="table-scroll">
      <table className="table">
        <thead>
          <tr>
            <th>Jahr</th>
            <th>Art</th>
            {assets.map((asset) => (
              <th key={asset.id} className="num">{asset.name}</th>
            ))}
            <th className="num">Notgroschen</th>
            <th className="num">Total</th>
            <th className="num">Zuwachs</th>
            <th className="num">Anteil Sparen</th>
            <th className="num">Wert bei Pension</th>
            <th className="num">real</th>
            <th className="num">Ziel kumuliert</th>
            <th className="num">Zielanteil</th>
          </tr>
        </thead>
        <tbody>
          {projection.rows.map((row) => (
            <tr key={row.year} className={`row--${row.kind}`}>
              <td>{row.year}</td>
              <td><span className={`tag tag--${row.kind}`}>{KIND_LABEL[row.kind]}</span></td>
              {assets.map((asset) => (
                <td key={asset.id} className="num">{formatChf(row.balances[asset.id] ?? 0)}</td>
              ))}
              <td className="num">{formatChf(row.cash)}</td>
              <td className="num strong">{formatChf(row.total)}</td>
              <td className="num">{formatChf(row.totalChange)}</td>
              <td className="num">{formatPercent(row.contributionShareOfChange)}</td>
              <td className="num">{formatChf(row.valueAtRetirementNominal)}</td>
              <td className="num">{formatChf(row.valueAtRetirementReal)}</td>
              <td className="num">{formatPercent(row.goalProgress)}</td>
              <td className="num">{formatPercent(row.goalShare)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  </section>
);
