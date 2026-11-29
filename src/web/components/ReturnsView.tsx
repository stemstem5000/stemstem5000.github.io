import type { Performance, PerformanceSummary, YearResult } from '../../domain';
import { formatChf, formatPercent } from '../format';

const formatRate = (rate: number | undefined): string => (rate === undefined ? '–' : formatPercent(rate));

const RateCell = ({ result }: { result: YearResult | undefined }) => (
  <td className="num">
    {result === undefined ? '–' : (
      <>
        <span>{formatRate(result.rate)}</span>
        <span className="cell-detail">{formatChf(result.gain)}</span>
      </>
    )}
  </td>
);

const SummaryRow = ({ name, summary, expected }: { name: string; summary: PerformanceSummary; expected?: number }) => (
  <tr>
    <td>{name}</td>
    <td className="num strong">{formatRate(summary.averageRate)}</td>
    <td className="num">{expected === undefined ? '' : formatPercent(expected)}</td>
    <td className="num">{formatChf(summary.totalGain)}</td>
    <td className="num">{formatChf(summary.totalContributions)}</td>
  </tr>
);

const EmptyState = () => (
  <p className="banner">
    Für die Rendite braucht es mindestens zwei aufeinanderfolgende Jahre in der Historie, z. B. 2024 und 2025:
    der Endstand des Vorjahres ist der Anfangsstand. Erfasse sie unter «Eingaben» → «Historie»
    mit Stand und eingezahltem Betrag.
  </p>
);

/** Actual returns per asset and year, computed from the recorded history. */
export const ReturnsView = ({ performance }: { performance: Performance }) => {
  const { evaluatedYears, assets, total } = performance;

  return (
    <section className="card">
      <h2>Rendite</h2>
      <p className="muted">
        Erzielte Rendite aus der Historie: Gewinn = Endstand − Anfangsstand − Einzahlungen, geteilt durch
        Anfangsstand plus halbe Einzahlungen (sie fliessen übers Jahr verteilt). Der Durchschnitt verkettet die
        Jahresrenditen und ist damit unabhängig von der Höhe der Einzahlungen.
      </p>
      {evaluatedYears.length === 0 ? (
        <EmptyState />
      ) : (
        <>
          <h3>Pro Jahr</h3>
          <div className="table-scroll">
            <table className="table returns-table">
              <thead>
                <tr>
                  <th>Jahr</th>
                  {assets.map((a) => <th key={a.assetId} className="num">{a.name}</th>)}
                  <th className="num">Total</th>
                </tr>
              </thead>
              <tbody>
                {evaluatedYears.map((year, i) => (
                  <tr key={year}>
                    <td>{year}</td>
                    {assets.map((a) => <RateCell key={a.assetId} result={a.years[i]} />)}
                    <RateCell result={total.years[i]} />
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <h3>Zusammenfassung {evaluatedYears[0]}–{evaluatedYears[evaluatedYears.length - 1]}</h3>
          <div className="table-scroll">
            <table className="table">
              <thead>
                <tr>
                  <th>Anlage</th>
                  <th className="num">Ø Rendite p.a.</th>
                  <th className="num">Annahme</th>
                  <th className="num">Gewinn</th>
                  <th className="num">Eingezahlt</th>
                </tr>
              </thead>
              <tbody>
                {assets.map((a) => <SummaryRow key={a.assetId} name={a.name} summary={a} expected={a.expectedReturn} />)}
                <SummaryRow name="Total" summary={total} />
              </tbody>
            </table>
          </div>
        </>
      )}
    </section>
  );
};
