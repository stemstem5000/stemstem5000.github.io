//! What to do with crypto or single stocks: keep them, take gains above a share of the wealth,
//! save only into a world ETF from now on, or move everything there. They mostly
//! bring more if the forecast is right, and end much lower in a bad course of the markets. So
//! neither is simply better, and both sides are shown.

use crate::levers::{broad_fund_return, contributions_to_fund, fund};
use crate::likelihood::{Change, Moved, Simulation};
use crate::plan::{Asset, AssetCategory, CalendarDate, FinancialPlan, Risk};

/// Limits to compare for taking gains, as a share of what is invested.
const LIMITS: [f64; 4] = [0.3, 0.2, 0.1, 0.05];
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FundStrategy {
    /// The plan as entered.
    Keep,
    /// Taking gains: what is above this share at the beginning of a year goes into the fund. The
    /// share is of everything but the emergency fund.
    AtMost(f64),
    /// What is there stays, what is saved from now on goes into the fund.
    NewMoneyToFund,
    AllToFund,
}

/// What becomes of the plan with a strategy. The amounts are in today's money: in working life
/// the wealth at retirement, in retirement what is left at the end of the plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FundOutcome {
    pub strategy: FundStrategy,
    /// One run in ten ends below.
    pub low: f64,
    pub middle: f64,
    /// One run in ten ends above.
    pub high: f64,
    pub lasts: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FundComparison {
    /// What is compared with the fund, one of [`COMPARED`].
    pub kind: Risk,
    /// Beginning with [`FundStrategy::Keep`], ending with [`FundStrategy::AllToFund`].
    pub outcomes: Vec<FundOutcome>,
    /// The share of the runs in which it brings more than the fund until retirement, in
    /// retirement until the end of the plan.
    pub beats_fund: f64,
    pub until_age: i32,
    /// In working life only.
    pub retirement_age: Option<i32>,
}

/// What fluctuates so much that a comparison with a broad fund is worth it.
pub const COMPARED: [Risk; 2] = [Risk::Crypto, Risk::SingleStocks];

/// The comparison for a (validated) plan; None without assets of this kind or without a likelihood.
pub fn compare_with_fund(plan: &FinancialPlan, kind: Risk, as_of: CalendarDate) -> Option<FundComparison> {
    let is_kind = |a: &Asset| a.risk() == kind;
    let retired = plan.assumptions.is_retired();
    let size = |a: &Asset| a.balance + a.monthly_contribution * 12.0;
    let compared = || plan.assets.iter().filter(|a| is_kind(a) && size(a) > 0.0);
    compared().next()?;
    let has_balance = compared().any(|a| a.balance > 0.0);
    let saves = !retired && compared().any(|a| a.monthly_contribution > 0.0);

    let nothing = |plan: &FinancialPlan| Simulation::of(plan, as_of, &|_, _| None, Change::Nothing);
    let keep = nothing(plan)?;
    let all = all_to_fund(plan, kind, broad_fund_return(plan), as_of)?;
    let outcome = |strategy, simulation: &Simulation| {
        let mut amounts = if retired { simulation.left_at_end() } else { simulation.totals.clone() };
        amounts.sort_by(f64::total_cmp);
        let runs = amounts.len();
        FundOutcome {
            strategy,
            middle: f64::midpoint(amounts[runs / 2 - 1], amounts[runs / 2]),
            low: amounts[runs / 10],
            high: amounts[runs - 1 - runs / 10],
            lasts: simulation.lasts(),
        }
    };

    let mut outcomes = vec![outcome(FundStrategy::Keep, &keep)];
    for share in LIMITS {
        // The fund gains are moved to, empty at first.
        let mut with_fund = plan.clone();
        with_fund.assets.push(fund(plan, AssetCategory::Free));
        let change = Change::AtMost { kind, share, fund: with_fund.assets.len() - 1 };
        let limited = Simulation::of(&with_fund, as_of, &|_, _| None, change)?;
        outcomes.push(outcome(FundStrategy::AtMost(share), &limited));
    }
    // Without a balance it would be the same as everything.
    if has_balance && saves {
        let new_money = nothing(&contributions_to_fund(plan, is_kind)?)?;
        outcomes.push(outcome(FundStrategy::NewMoneyToFund, &new_money));
    }
    outcomes.push(outcome(FundStrategy::AllToFund, &all));

    Some(FundComparison {
        kind,
        outcomes,
        beats_fund: beats_fund(plan, kind, as_of)?,
        until_age: keep.until_age,
        retirement_age: (!retired).then(|| keep.start - keep.born),
    })
}

fn all_to_fund(plan: &FinancialPlan, kind: Risk, expected_return: f64, as_of: CalendarDate) -> Option<Simulation> {
    let volatility = Risk::Stocks.volatility();
    let moved =
        |asset: &Asset, _: i32| (asset.risk() == kind).then_some(Moved { share: 1.0, expected_return, volatility });
    Simulation::of(plan, as_of, &|_, _| None, Change::Moved(&moved))
}

/// In which share of the runs this kind alone brings more than the same money in the fund.
fn beats_fund(plan: &FinancialPlan, kind: Risk, as_of: CalendarDate) -> Option<f64> {
    let mut alone = plan.clone();
    alone.assets.retain(|a| a.risk() == kind);
    for asset in &mut alone.assets {
        asset.risk = Some(kind);
        // Else none of it could be spent, and nothing could be compared.
        asset.category = AssetCategory::Free;
    }
    let kept = Simulation::of(&alone, as_of, &|_, _| None, Change::Nothing)?;
    let moved = all_to_fund(&alone, kind, broad_fund_return(plan), as_of)?;
    // At the same time as the amounts of the outcomes.
    let more = if plan.assumptions.is_retired() {
        kept.untouched_at_end().zip(moved.untouched_at_end()).filter(|(a, b)| a > b).count()
    } else {
        kept.totals.iter().zip(&moved.totals).filter(|(a, b)| a > b).count()
    };
    Some(more as f64 / kept.totals.len() as f64)
}
