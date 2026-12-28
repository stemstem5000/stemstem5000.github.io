//! What to do with crypto: keep it, take gains above a share of the wealth, save only into a
//! world ETF from now on, or move everything there. Crypto brings more on average, because of a
//! few enormous gains, and less in most courses of the markets. So neither is simply better, and
//! both sides are shown.

use crate::levers::{broad_fund_return, contributions_to_fund, fund};
use crate::likelihood::{Change, Moved, RUNS, Simulation};
use crate::plan::{Asset, AssetCategory, CalendarDate, FinancialPlan, Risk};

/// Limits to compare for taking gains, as a share of what is invested.
const LIMITS: [f64; 4] = [0.3, 0.2, 0.1, 0.05];
/// Nobody should count on more than this per year.
const HIGHEST_RETURN: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CryptoStrategy {
    /// The plan as entered.
    Keep,
    /// Taking gains: what is above this share at the beginning of a year goes into the fund. The
    /// share is of everything but the emergency fund.
    AtMost(f64),
    /// What is there stays in crypto, what is saved from now on goes into the fund.
    NewMoneyToFund,
    AllToFund,
}

/// What becomes of the plan with a strategy. The amounts are in today's money: in working life
/// the wealth at retirement, in retirement what is left at the end of the plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CryptoOutcome {
    pub strategy: CryptoStrategy,
    pub middle: f64,
    /// In working life only: in retirement the average says little, as most runs end at zero.
    pub average: Option<f64>,
    /// One run in twenty ends above.
    pub best: f64,
    pub lasts: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CryptoComparison {
    /// Beginning with [`CryptoStrategy::Keep`], ending with [`CryptoStrategy::AllToFund`].
    pub outcomes: Vec<CryptoOutcome>,
    /// The share of the runs in which crypto brings more than the fund until retirement, in
    /// retirement until the end of the plan.
    pub beats_fund: f64,
    /// The return per year with which it would in half of them; None if none is high enough.
    pub break_even: Option<f64>,
    /// The return entered for the largest crypto asset.
    pub expected_return: f64,
    pub until_age: i32,
    /// In working life only.
    pub retirement_age: Option<i32>,
}

fn is_crypto(asset: &Asset) -> bool {
    asset.risk() == Risk::Crypto
}

/// The comparison for a (validated) plan; None without crypto or without a likelihood.
pub fn compare_crypto(plan: &FinancialPlan, as_of: CalendarDate) -> Option<CryptoComparison> {
    let retired = plan.assumptions.is_retired();
    let size = |a: &Asset| a.balance + a.monthly_contribution * 12.0;
    let crypto = || plan.assets.iter().filter(|a| is_crypto(a) && size(a) > 0.0);
    let expected_return = crypto().max_by(|a, b| size(a).total_cmp(&size(b)))?.expected_return;
    let has_balance = crypto().any(|a| a.balance > 0.0);
    let saves = !retired && crypto().any(|a| a.monthly_contribution > 0.0);

    let nothing = |plan: &FinancialPlan| Simulation::of(plan, as_of, &|_, _| None, Change::Nothing);
    let keep = nothing(plan)?;
    let all = all_to_fund(plan, broad_fund_return(plan), as_of)?;
    let outcome = |strategy, simulation: &Simulation, average: f64| {
        let mut amounts = if retired { simulation.left_at_end() } else { simulation.totals.clone() };
        amounts.sort_by(f64::total_cmp);
        CryptoOutcome {
            strategy,
            middle: f64::midpoint(amounts[RUNS / 2 - 1], amounts[RUNS / 2]),
            average: (!retired).then_some(average),
            best: amounts[RUNS - 1 - RUNS / 20],
            lasts: simulation.lasts(),
        }
    };

    let mut outcomes = vec![outcome(CryptoStrategy::Keep, &keep, keep.average_total)];
    for share in LIMITS {
        // The fund gains are moved to, empty at first.
        let mut with_fund = plan.clone();
        with_fund.assets.push(fund(plan, AssetCategory::Free));
        let change = Change::CryptoAtMost { share, fund: with_fund.assets.len() - 1 };
        let limited = Simulation::of(&with_fund, as_of, &|_, _| None, change)?;
        // Only the runs tell this average. The difference to the fund is much steadier than the
        // amounts themselves, and the average of the fund is known exactly.
        let more: f64 = limited.totals.iter().zip(&all.totals).map(|(a, b)| a - b).sum();
        outcomes.push(outcome(CryptoStrategy::AtMost(share), &limited, all.average_total + more / RUNS as f64));
    }
    // Without a balance it would be the same as everything.
    if has_balance && saves {
        let new_money = nothing(&contributions_to_fund(plan, is_crypto)?)?;
        outcomes.push(outcome(CryptoStrategy::NewMoneyToFund, &new_money, new_money.average_total));
    }
    outcomes.push(outcome(CryptoStrategy::AllToFund, &all, all.average_total));

    Some(CryptoComparison {
        outcomes,
        beats_fund: beats_fund(plan, None, as_of)?,
        break_even: break_even(plan, as_of),
        expected_return,
        until_age: keep.until_age,
        retirement_age: (!retired).then(|| keep.start - keep.born),
    })
}

fn all_to_fund(plan: &FinancialPlan, expected_return: f64, as_of: CalendarDate) -> Option<Simulation> {
    let volatility = Risk::Stocks.volatility();
    let moved = |asset: &Asset, _: i32| is_crypto(asset).then_some(Moved { share: 1.0, expected_return, volatility });
    Simulation::of(plan, as_of, &|_, _| None, Change::Moved(&moved))
}

/// In which share of the runs crypto alone brings more than the same money in the fund, with
/// the returns of the plan or with another one.
fn beats_fund(plan: &FinancialPlan, crypto_return: Option<f64>, as_of: CalendarDate) -> Option<f64> {
    let mut only_crypto = plan.clone();
    only_crypto.assets.retain(is_crypto);
    for asset in &mut only_crypto.assets {
        asset.risk = Some(Risk::Crypto);
        // Else none of it could be spent, and nothing could be compared.
        asset.category = AssetCategory::Free;
        asset.expected_return = crypto_return.unwrap_or(asset.expected_return);
    }
    let kept = Simulation::of(&only_crypto, as_of, &|_, _| None, Change::Nothing)?;
    let moved = all_to_fund(&only_crypto, broad_fund_return(plan), as_of)?;
    // At the same time as the amounts of the outcomes.
    let more = if plan.assumptions.is_retired() {
        kept.untouched_at_end().zip(moved.untouched_at_end()).filter(|(a, b)| a > b).count()
    } else {
        kept.totals.iter().zip(&moved.totals).filter(|(a, b)| a > b).count()
    };
    Some(more as f64 / RUNS as f64)
}

fn break_even(plan: &FinancialPlan, as_of: CalendarDate) -> Option<f64> {
    let is_enough = |percent: u32| beats_fund(plan, Some(f64::from(percent) / 100.0), as_of).is_some_and(|s| s >= 0.5);
    let (mut too_low, mut enough) = (0, (HIGHEST_RETURN * 100.0) as u32);
    if !is_enough(enough) {
        return None;
    }
    while enough - too_low > 1 {
        let middle = u32::midpoint(too_low, enough);
        if is_enough(middle) { enough = middle } else { too_low = middle }
    }
    Some(f64::from(enough) / 100.0)
}
