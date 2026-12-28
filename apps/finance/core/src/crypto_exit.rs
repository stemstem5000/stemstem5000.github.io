//! When to move from crypto to a broad fund, a world ETF: never, in the last years before
//! retirement, only with what is newly saved, or everything now. What brings more is not the
//! same for everyone, so all ways are run through the same courses of the markets.

use crate::levers::{broad_fund_return, contributions_to_fund};
use crate::likelihood::{Likelihood, Moved, Simulation};
use crate::plan::{Asset, CalendarDate, FinancialPlan, Risk};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CryptoExit {
    /// The plan as entered.
    Never,
    /// Step by step in this many years before retirement, the same step every year.
    LastYears(i32),
    /// What is there stays in crypto, what is saved from now on goes into the fund.
    NewMoney,
    Now,
}

/// The ways out of crypto that apply to a (validated) plan and what becomes of it, beginning
/// with [`CryptoExit::Never`]. Empty without crypto or without a likelihood.
pub fn crypto_exits(plan: &FinancialPlan, as_of: CalendarDate) -> Vec<(CryptoExit, Likelihood)> {
    let crypto = || plan.assets.iter().filter(|a| a.risk() == Risk::Crypto);
    let has_balance = crypto().any(|a| a.balance > 0.0);
    let saves = !plan.assumptions.is_retired() && crypto().any(|a| a.monthly_contribution > 0.0);
    if !has_balance && !saves {
        return Vec::new();
    }
    // The current year is left as it is, so the first one to move in is the next.
    let a = &plan.assumptions;
    let years_left = if a.is_retired() { 0 } else { a.retirement_year() - 1 - a.current_year() };
    let last_years = [5, 10].into_iter().filter(|years| *years < years_left).map(CryptoExit::LastYears);
    let mut exits = vec![CryptoExit::Never];
    exits.extend(last_years);
    // Without a balance it would be the same as everything.
    exits.extend((has_balance && saves).then_some(CryptoExit::NewMoney));
    exits.push(CryptoExit::Now);
    exits.into_iter().filter_map(|exit| Some((exit, outcome(plan, exit, as_of)?))).collect()
}

fn outcome(plan: &FinancialPlan, exit: CryptoExit, as_of: CalendarDate) -> Option<Likelihood> {
    let changed = match exit {
        CryptoExit::NewMoney => contributions_to_fund(plan, |a| a.risk() == Risk::Crypto)?,
        _ => plan.clone(),
    };
    let last_year = plan.assumptions.retirement_year() - 1;
    let expected_return = broad_fund_return(plan);
    let moved = |asset: &Asset, year: i32| {
        let share = match exit {
            CryptoExit::Never | CryptoExit::NewMoney => return None,
            CryptoExit::LastYears(years) => share_moved(year, last_year, years),
            CryptoExit::Now => 1.0,
        };
        let volatility = Risk::Stocks.volatility();
        (asset.risk() == Risk::Crypto).then_some(Moved { share, expected_return, volatility })
    };
    Some(Simulation::of(&changed, as_of, &|_, _| None, &moved)?.likelihood())
}

/// How much is moved during `year` when it is done in equal steps until `last_year`.
pub(crate) fn share_moved(year: i32, last_year: i32, years: i32) -> f64 {
    (f64::from(years - (last_year - year)) / f64::from(years.max(1))).clamp(0.0, 1.0)
}
