//! Consistency checks on computed results.
//! `Integrity` checks guard the calculation itself; `Goal` checks evaluate the plan.

use crate::drawdown::Drawdown;
use crate::math::{approximately_equal, sum};
use crate::plan::{CalendarDate, FinancialPlan};
use crate::projection::Projection;
use crate::summary::PlanSummary;
use spaces_core::lang::tr;
use spaces_core::trf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckKind {
    Integrity,
    Goal,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CheckResult {
    pub id: &'static str,
    pub kind: CheckKind,
    pub label: &'static str,
    pub passed: bool,
    pub detail: String,
}

fn format_percent(value: f64) -> String {
    format!("{:.2} %", value * 100.0)
}

/// Rounds like JavaScript's `Math.round` (halves towards +∞).
fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Whole francs with Swiss thousands separators, e.g. `CHF 1'234'567`.
pub fn format_chf_plain(value: f64) -> String {
    let rounded = round_half_up(value);
    let digits = format!("{}", rounded.abs() as i64);
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('\'');
        }
        grouped.push(digit);
    }
    let sign = if rounded < 0.0 { "-" } else { "" };
    format!("CHF {sign}{grouped}")
}

fn year_check(plan: &FinancialPlan, as_of: CalendarDate) -> CheckResult {
    let plan_year = plan.assumptions.current_year();
    CheckResult {
        id: "current-year-matches-date",
        kind: CheckKind::Integrity,
        label: tr("Aktuelles Jahr entspricht heutigem Datum", "Current year matches today's date"),
        passed: as_of.is_plan_year(plan_year),
        detail: trf!("Plan: {plan_year}, heute: {}", "Plan: {plan_year}, today: {}", as_of.year),
    }
}

/// The checks of a plan in retirement.
pub fn run_drawdown_checks(plan: &FinancialPlan, drawdown: &Drawdown, as_of: CalendarDate) -> Vec<CheckResult> {
    let flows = || drawdown.rows.iter().filter_map(|r| r.flows);
    let covered = flows().all(|f| {
        let income = f.pensions + f.withdrawal + f.shortfall;
        income >= f.need || approximately_equal(income, f.need) || f.need - income <= 0.01
    });
    vec![
        CheckResult {
            id: "need-is-accounted-for",
            kind: CheckKind::Integrity,
            label: tr(
                "Kontrolle Entnahme: Renten, Entnahmen und Lücken ergeben den Bedarf",
                "Check of withdrawals: pensions, withdrawals and gaps add up to what you need",
            ),
            passed: covered,
            detail: trf!("{} Jahre geprüft", "{} years checked", flows().count()),
        },
        year_check(plan, as_of),
        CheckResult {
            id: "money-lasts",
            kind: CheckKind::Goal,
            label: tr("Das Geld reicht bis zum geplanten Alter", "The money lasts until the planned age"),
            passed: drawdown.runs_out.is_none() || drawdown.lives_on_pensions(),
            detail: trf!(
                "Entnahme höchstens {} / Monat, geplant {}",
                "Withdrawal at most {} / month, planned {}",
                format_chf_plain(drawdown.max_withdrawal()),
                format_chf_plain(drawdown.withdrawal_monthly)
            ),
        },
    ]
}

pub fn run_checks(
    plan: &FinancialPlan,
    projection: &Projection,
    summary: &PlanSummary,
    as_of: CalendarDate,
) -> Vec<CheckResult> {
    let rows = &projection.rows;
    let target = projection.target_wealth;
    let final_row = rows.last().expect("at least one row");
    let goal_share_sum = sum(rows.iter().map(|r| r.goal_share));
    let retirement_value_sum = sum(rows.iter().map(|r| r.retirement_value_change));
    let pension = &summary.pension;
    vec![
        CheckResult {
            id: "goal-shares-sum-to-one",
            kind: CheckKind::Integrity,
            label: tr(
                "Kontrolle Ziel: Zielanteile ergeben 100 %",
                "Check of the goal: shares of the goal add up to 100 %",
            ),
            // Without any target wealth there is nothing to distribute.
            passed: target == 0.0 || (goal_share_sum * 100.0).round() / 100.0 == 1.0,
            detail: trf!("Summe der Zielanteile: {}", "Sum of the shares: {}", format_percent(goal_share_sum)),
        },
        CheckResult {
            id: "retirement-changes-match-target",
            kind: CheckKind::Integrity,
            label: tr(
                "Kontrolle Vermögen: Zuwächse ergeben Zielvermögen",
                "Check of wealth: growth adds up to the target wealth",
            ),
            passed: approximately_equal(retirement_value_sum, target),
            detail: format!("{} vs. {}", format_chf_plain(retirement_value_sum), format_chf_plain(target)),
        },
        CheckResult {
            id: "final-year-has-no-remaining-growth",
            kind: CheckKind::Integrity,
            label: tr(
                "Letztes Jahr: Projektion entspricht Endbestand",
                "Last year: projection matches the final balance",
            ),
            passed: approximately_equal(final_row.value_at_retirement_nominal, target),
            detail: format!(
                "{} vs. {}",
                format_chf_plain(final_row.value_at_retirement_nominal),
                format_chf_plain(target)
            ),
        },
        year_check(plan, as_of),
        CheckResult {
            id: "pension-gap-closed",
            kind: CheckKind::Goal,
            label: tr("Lücke geschlossen: Rente deckt Bedarf", "Gap closed: pension covers what you need"),
            passed: pension.gap_closed,
            detail: trf!(
                "{} / Monat vs. Bedarf {}",
                "{} / month, needed {}",
                format_chf_plain(pension.total_monthly),
                format_chf_plain(pension.required_monthly)
            ),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::format_chf_plain;

    #[test]
    fn formats_whole_francs_with_separators() {
        assert_eq!(format_chf_plain(1_234_567.6), "CHF 1'234'568");
        assert_eq!(format_chf_plain(-1234.0), "CHF -1'234");
        assert_eq!(format_chf_plain(999.0), "CHF 999");
        assert_eq!(format_chf_plain(0.2), "CHF 0");
    }
}
