import type { BudgetSummary } from '../../domain';
import { formatChf, formatPercent } from '../format';
import { categoryColor } from './colors';

/** Categories and their items with amount and share of income. */
export const CategoryTable = ({ summary }: { summary: BudgetSummary }) => {
  // Bars are scaled to the largest category so differences stay visible.
  const largest = Math.max(0, ...summary.categories.map((c) => c.total));
  return (
  <section className="card">
    <h2>Kategorien</h2>
    <p className="muted">Beträge pro Monat und Anteil am Einkommen</p>
    <div className="table-scroll">
      <table className="table">
        <thead>
          <tr>
            <th>Kategorie / Position</th>
            <th className="num">Betrag</th>
            <th className="num">Anteil</th>
            <th className="share-col" aria-hidden />
          </tr>
        </thead>
        <tbody>
          {summary.categories.map((category, index) => (
            <CategoryRows key={category.id} category={category} color={categoryColor(index)} barShare={largest > 0 ? category.total / largest : 0} />
          ))}
          {summary.unassigned !== 0 && (
            <tr className={summary.unassigned < 0 ? 'row--deficit' : 'row--unassigned'}>
              <td>{summary.unassigned < 0 ? 'Fehlbetrag' : 'Nicht verteilt'}</td>
              <td className="num">{formatChf(summary.unassigned)}</td>
              <td className="num">{summary.income > 0 ? formatPercent(summary.unassigned / summary.income) : '–'}</td>
              <td />
            </tr>
          )}
        </tbody>
        <tfoot>
          <tr>
            <td className="strong">Einkommen</td>
            <td className="num strong">{formatChf(summary.income)}</td>
            <td className="num strong">{summary.income > 0 ? formatPercent(1) : '–'}</td>
            <td />
          </tr>
        </tfoot>
      </table>
    </div>
  </section>
  );
};

const CategoryRows = ({ category, color, barShare }: { category: BudgetSummary['categories'][number]; color: string; barShare: number }) => (
  <>
    <tr className="row--category">
      <td>
        <span className="legend__swatch legend__swatch--inline" style={{ background: color }} aria-hidden />
        {category.name}
      </td>
      <td className="num strong">{formatChf(category.total)}</td>
      <td className="num">{formatPercent(category.shareOfIncome)}</td>
      <td className="share-col">
        <span className="share-bar" style={{ width: `${barShare * 100}%`, background: color }} />
      </td>
    </tr>
    {category.items.map((item) => (
      <tr key={item.id} className="row--item">
        <td>{item.name}</td>
        <td className="num">{formatChf(item.amount)}</td>
        <td className="num">{formatPercent(item.shareOfIncome)}</td>
        <td />
      </tr>
    ))}
  </>
);
