import type { PlanSummary } from '../../domain';
import { formatChf, formatPercent } from '../format';

export const AssetSummaryTable = ({ summary, retirementYear }: { summary: PlanSummary; retirementYear: number }) => {
  const { wealth, pension, savings } = summary;
  return (
    <section className="card">
      <h2>Kennzahlen pro Anlage</h2>
      <div className="table-scroll">
        <table className="table">
          <thead>
            <tr>
              <th>Anlage</th>
              <th className="num">Heute</th>
              <th className="num">Ende Jahr (Schätzung)</th>
              <th className="num">{retirementYear - 1}</th>
              <th className="num">Sparen / Jahr</th>
              <th className="num">Anteil Sparrate</th>
              <th className="num">Anteil heute</th>
              <th className="num">Anteil {retirementYear - 1}</th>
              <th className="num">Kurs {retirementYear}</th>
            </tr>
          </thead>
          <tbody>
            {summary.assets.map((a) => (
              <tr key={a.assetId}>
                <td>{a.name}</td>
                <td className="num">{formatChf(a.currentBalance)}</td>
                <td className="num">{formatChf(a.yearEndEstimate)}</td>
                <td className="num">{formatChf(a.valueAtRetirement)}</td>
                <td className="num">{formatChf(a.annualContribution)}</td>
                <td className="num">{formatPercent(a.shareOfContributions)}</td>
                <td className="num">{formatPercent(a.shareOfCurrentWealth)}</td>
                <td className="num">{formatPercent(a.shareAtRetirement)}</td>
                <td className="num">{a.unitPriceAtRetirement === undefined ? '–' : formatChf(a.unitPriceAtRetirement)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <dl className="facts">
        <div><dt>Vermögen investiert (3a + 3b)</dt><dd>{formatChf(wealth.currentInvested)}</dd></div>
        <div><dt>Vermögen ohne 3a</dt><dd>{formatChf(wealth.currentExcludingPillar3a)}</dd></div>
        <div><dt>Vermögen 3b (investiert)</dt><dd>{formatChf(wealth.currentFreeInvested)}</dd></div>
        <div><dt>Eigenrente / Monat (real)</dt><dd>{formatChf(pension.ownMonthly)}</dd></div>
        <div><dt>AHV + PK / Monat</dt><dd>{formatChf(pension.stateMonthly)}</dd></div>
        <div><dt>Rente jährlich</dt><dd>{formatChf(pension.totalAnnual)}</dd></div>
        <div><dt>Sparrate / Jahr</dt><dd>{formatChf(savings.annual)}</dd></div>
        <div><dt>Jahreslohn netto</dt><dd>{formatChf(savings.annualNetSalary)}</dd></div>
      </dl>
    </section>
  );
};
