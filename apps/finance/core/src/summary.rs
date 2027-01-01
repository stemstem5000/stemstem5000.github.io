//! Key figures of a plan: wealth, pension, savings and per-asset shares.

use crate::bridge::{Bridge, Income};
use crate::capital_tax::PayoutTax;
use crate::math::{growth_factor, safe_divide, sum};
use crate::pensions::{Pensions, average_monthly_salary};
use crate::plan::{Asset, AssetCategory, FinancialPlan};
use crate::projection::{Projection, RowKind, annual_contribution, total_annual_contribution};
use crate::wealth_tax::YearlyTax;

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
    /// Monthly AHV + Pensionskasse, averaged over the year (13 AHV pensions, 12 PK pensions).
    pub state_monthly: f64,
    /// AHV and PK on their own, entered or estimated.
    pub pensions: Pensions,
    pub total_monthly: f64,
    pub required_monthly: f64,
    /// The tax on drawing the pillar 3a at retirement; `own_monthly` is what is left after it.
    pub payout_tax: Option<PayoutTax>,
    /// The pillar 3a at retirement in the money of that year, as the projection shows it.
    pub pillar3a_nominal: f64,
    /// With retirement before 65: what replaces the pensions until all are paid. If it is
    /// more than the wealth, `total_monthly` is less than the pensions, for the years until then.
    pub bridge: Option<Bridge>,
    /// Positive: more than required; negative: pension gap per month.
    pub surplus_monthly: f64,
    pub total_annual: f64,
    /// Whether the total pension covers the required income.
    pub gap_closed: bool,
    /// Additional wealth at retirement (in today's money) that would close the gap
    /// at the given withdrawal rate; 0 if there is no gap.
    pub missing_capital_real: f64,
    /// Share of the required income the total pension covers (1 = exactly covered).
    pub coverage: f64,
    /// Additional monthly savings, from next year until retirement, that would close
    /// the gap at `saving_return`; `None` without a gap or without years left to save.
    pub extra_monthly_saving: Option<f64>,
    /// Expected return used for `extra_monthly_saving`: invested assets, weighted
    /// by their monthly contribution (or by their balance if nothing is saved).
    pub saving_return: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavingsSummary {
    pub annual: f64,
    pub monthly: f64,
    /// Savings relative to the net salary, both of the whole year.
    pub rate: f64,
    /// As entered, for one of the `salary_payments` of the year.
    pub monthly_net_salary: f64,
    /// 12, 13 or 14.
    pub salary_payments: f64,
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
    // Cash stays a reserve in retirement too and pays no pension.
    let retirement_capital_real =
        (at_retirement_nominal - final_row.cash) / growth_factor(a.inflation, years_until_retirement);
    let pillar3a_nominal =
        sum(assets.iter().filter(|x| x.category == AssetCategory::Pillar3a).map(|x| final_row.balances[&x.id]));
    let payout_tax = PayoutTax::of(a, pillar3a_nominal / growth_factor(a.inflation, years_until_retirement));
    let retirement_capital_real = retirement_capital_real - payout_tax.map_or(0.0, |t| t.tax);
    let pensions = Pensions::of(a);
    let state_monthly = pensions.average_monthly();
    // The need is a share of the salary averaged over the year, so a 13th month's salary counts.
    let required_monthly = average_monthly_salary(a) * a.target_replacement_rate;
    let income = Income::new(a, &pensions);
    let total_monthly = income.monthly_for(retirement_capital_real);
    let own_monthly = (total_monthly - state_monthly).max(0.0);
    let missing_capital_real = if total_monthly < required_monthly {
        (income.capital_for(required_monthly) - retirement_capital_real).max(0.0)
    } else {
        0.0
    };
    let saving_return = typical_return(assets);
    // Contributions at each year end from next year until the last projected year, like the projection.
    let saving_years = years_until_retirement - 1.0;
    let extra_monthly_saving = (missing_capital_real > 0.0 && saving_years >= 1.0).then(|| {
        let missing_nominal = missing_capital_real * growth_factor(a.inflation, years_until_retirement);
        // What is saved on top is taxed, too, with the rate at the end: the highest on the way.
        let is_taxed = |x: &&Asset| x.category != AssetCategory::Pillar3a;
        let taxed = sum(assets.iter().filter(is_taxed).map(|x| final_row.balances[&x.id]));
        let tax_share = YearlyTax::of(plan)
            .map_or(0.0, |tax| tax.share_of_more(taxed, missing_nominal, final_row.year - a.current_year()));
        let return_after_tax = (1.0 + saving_return) * (1.0 - tax_share) - 1.0;
        let annuity = if return_after_tax == 0.0 {
            saving_years
        } else {
            (growth_factor(return_after_tax, saving_years) - 1.0) / return_after_tax
        };
        missing_nominal / annuity / 12.0
    });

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
            total_annual: total_monthly * 12.0,
            payout_tax,
            pillar3a_nominal,
            bridge: income.bridge(retirement_capital_real),
            pensions,
            total_monthly,
            required_monthly,
            surplus_monthly: total_monthly - required_monthly,
            gap_closed: total_monthly >= required_monthly,
            missing_capital_real,
            coverage: safe_divide(total_monthly, required_monthly),
            extra_monthly_saving,
            saving_return,
        },
        savings: SavingsSummary {
            annual: savings_annual,
            monthly: savings_annual / 12.0,
            rate: safe_divide(savings_annual, a.monthly_net_salary * a.salary_payments_per_year),
            monthly_net_salary: a.monthly_net_salary,
            salary_payments: a.salary_payments_per_year,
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
                        .map(|price| price * growth_factor(asset.net_return(), years_until_retirement)),
                }
            })
            .collect(),
    }
}

/// Expected return of the invested assets (no cash), weighted by monthly contribution,
/// or by balance if nothing is saved; 0 without invested assets.
fn typical_return(assets: &[Asset]) -> f64 {
    let invested: Vec<&Asset> = assets.iter().filter(|x| x.category != AssetCategory::Cash).collect();
    let weighted = |weight: fn(&Asset) -> f64| {
        let total = sum(invested.iter().map(|x| weight(x)));
        (total > 0.0).then(|| sum(invested.iter().map(|x| weight(x) * x.net_return())) / total)
    };
    weighted(|x| x.monthly_contribution).or_else(|| weighted(|x| x.balance)).unwrap_or(0.0)
}
