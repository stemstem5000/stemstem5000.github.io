//! Key figures of a plan: wealth, pension, savings and per-asset shares.

use crate::math::{growth_factor, safe_divide, sum};
use crate::plan::{AssetCategory, FinancialPlan};
use crate::projection::{Projection, RowKind, annual_contribution, total_annual_contribution};

#[derive(Clone, Debug, PartialEq)]
pub struct AssetSummary {
    pub asset_id: String,
    pub name: String,
    pub current_balance: f64,
    pub year_end_estimate: f64,
    pub value_at_retirement: f64,
    pub annual_contribution: f64,
    pub share_of_contributions: f64,
    pub share_of_current_wealth: f64,
    pub share_at_retirement: f64,
    /// Projected unit price at retirement, if the asset has a unit price.
    pub unit_price_at_retirement: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WealthSummary {
    /// Everything including cash.
    pub current: f64,
    /// All invested assets (pillar 3a and free), without cash.
    pub current_invested: f64,
    pub current_excluding_pillar3a: f64,
    pub current_free_invested: f64,
    /// Share of current wealth that is freely available (not in pillar 3a).
    pub available_share: f64,
    pub at_retirement_nominal: f64,
    pub at_retirement_real: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PensionSummary {
    /// Monthly income from own wealth (real), based on the withdrawal rate.
    pub own_monthly: f64,
    /// Monthly AHV + Pensionskasse.
    pub state_monthly: f64,
    pub total_monthly: f64,
    pub required_monthly: f64,
    /// Positive: more than required; negative: pension gap per month.
    pub surplus_monthly: f64,
    pub total_annual: f64,
    /// Whether the total pension covers the required income.
    pub gap_closed: bool,
    /// Additional wealth at retirement (in today's money) that would close the gap
    /// at the given withdrawal rate; 0 if there is no gap.
    pub missing_capital_real: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavingsSummary {
    pub annual: f64,
    pub monthly: f64,
    /// Monthly savings relative to the monthly net salary.
    pub rate: f64,
    pub annual_net_salary: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlanSummary {
    pub wealth: WealthSummary,
    pub pension: PensionSummary,
    pub savings: SavingsSummary,
    pub assets: Vec<AssetSummary>,
}

pub fn summarize_plan(plan: &FinancialPlan, projection: &Projection) -> PlanSummary {
    let assets = &plan.assets;
    let a = &plan.assumptions;
    let years_until_retirement = f64::from(a.retirement_year() - a.current_year());
    let estimate_row = projection.rows.iter().find(|r| r.kind == RowKind::Estimate).expect("estimate row");
    let final_row = projection.rows.last().expect("at least one row");

    let balance_of = |category: AssetCategory| sum(assets.iter().filter(|x| x.category == category).map(|x| x.balance));
    let current = sum(assets.iter().map(|x| x.balance));
    let pillar3a = balance_of(AssetCategory::Pillar3a);
    let invested = current - balance_of(AssetCategory::Cash);
    let at_retirement_nominal = projection.target_wealth;
    let at_retirement_real = at_retirement_nominal / growth_factor(a.inflation, years_until_retirement);

    let savings_annual = total_annual_contribution(assets);
    let own_monthly = at_retirement_real * a.withdrawal_rate / 12.0;
    let state_monthly = a.monthly_net_salary * a.state_pension_replacement_rate;
    let required_monthly = a.monthly_net_salary * a.target_replacement_rate;
    let total_monthly = own_monthly + state_monthly;

    PlanSummary {
        wealth: WealthSummary {
            current,
            current_invested: invested,
            current_excluding_pillar3a: current - pillar3a,
            current_free_invested: invested - pillar3a,
            available_share: safe_divide(current - pillar3a, current),
            at_retirement_nominal,
            at_retirement_real,
        },
        pension: PensionSummary {
            own_monthly,
            state_monthly,
            total_monthly,
            required_monthly,
            surplus_monthly: total_monthly - required_monthly,
            total_annual: own_monthly * 12.0 + state_monthly * a.salary_payments_per_year,
            gap_closed: total_monthly >= required_monthly,
            missing_capital_real: safe_divide(0f64.max(required_monthly - total_monthly) * 12.0, a.withdrawal_rate),
        },
        savings: SavingsSummary {
            annual: savings_annual,
            monthly: savings_annual / 12.0,
            rate: safe_divide(savings_annual / 12.0, a.monthly_net_salary),
            annual_net_salary: a.monthly_net_salary * a.salary_payments_per_year,
        },
        assets: assets
            .iter()
            .map(|asset| {
                let at_retirement = final_row.balances[&asset.id];
                AssetSummary {
                    asset_id: asset.id.clone(),
                    name: asset.name.clone(),
                    current_balance: asset.balance,
                    year_end_estimate: estimate_row.balances[&asset.id],
                    value_at_retirement: at_retirement,
                    annual_contribution: annual_contribution(asset),
                    share_of_contributions: safe_divide(annual_contribution(asset), savings_annual),
                    share_of_current_wealth: safe_divide(asset.balance, current),
                    share_at_retirement: safe_divide(at_retirement, at_retirement_nominal),
                    unit_price_at_retirement: asset
                        .unit_price
                        .map(|price| price * growth_factor(asset.expected_return, years_until_retirement)),
                }
            })
            .collect(),
    }
}
