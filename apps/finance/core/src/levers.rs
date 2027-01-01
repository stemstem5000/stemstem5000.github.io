//! What someone who still works can do so that the money lasts more often: save more, invest
//! differently, work longer or live on less. Every lever is the plan run once more with one thing
//! changed, so it shows what the model says and is no advice.

use crate::likelihood::{CAREFUL, Change, Moved, Simulation};
use crate::pensions::average_monthly_salary;
use crate::plan::{Asset, AssetCategory, CalendarDate, FinancialPlan, Risk};
use crate::scenarios::WORLD_ETF_RETURN;
use crate::wizard::{DEFAULT_RETIREMENT_AGE, retirement_year_of};

/// Years worked longer.
const LONGER: i32 = 2;
/// Nobody plans to work beyond this age.
const OLDEST_WORKING: i32 = 70;
/// The most to save on top, as a share of the net salary.
const MOST_SAVED: f64 = 0.3;
/// Amounts to save are rounded up to this.
const SAVING_STEP: f64 = 50.0;
/// Anything that helps less than this is not worth showing.
const NOTICEABLE: f64 = 0.02;
/// Of the ways to invest differently only the best ones are shown.
const MOST_MOVES: usize = 2;

/// What Swiss bonds of good quality in francs are assumed to bring per year: about their yield
/// in autumn 2026 (funds on the SBI AAA-BBB: 1 %).
pub const BOND_RETURN: f64 = 0.01;
/// How much bonds go up and down per year: 3 % in calm years, more when interest rates move.
pub const BOND_VOLATILITY: f64 = 0.04;
/// Bonds are bought in the last years before retirement.
const BOND_YEARS: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lever {
    /// This much more per month, into a broad fund. Less than needed if it would be more than
    /// [`MOST_SAVED`] of the salary.
    SaveMore {
        monthly: f64,
    },
    /// The same contributions, but all into a broad fund; what is there stays.
    ContributionsToFund,
    /// What is in accounts goes into a broad fund, contributions too. Never the emergency fund.
    AccountsToFund,
    /// Crypto and single stocks go into a broad fund, contributions too.
    SpeculationToFund,
    /// Half of what fluctuates goes into bonds step by step in the last years before retirement
    /// and stays there.
    HalfToBonds {
        years: i32,
    },
    WorkLonger {
        years: i32,
        until_age: i32,
    },
    /// Live on this much per month in retirement, pensions included, in today's money.
    LiveOnLess {
        monthly: f64,
        instead_of: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leverage {
    pub lever: Lever,
    /// The share of the runs in which the money lasts with it.
    pub lasts: f64,
}

/// What helps in a plan of working life.
#[derive(Clone, Debug, PartialEq)]
pub struct Levers {
    /// The share of the runs in which the money lasts as things are.
    pub today: f64,
    /// Empty if the plan is safe already.
    pub helpful: Vec<Leverage>,
}

/// What a broad fund brings per year in this plan after costs: what the person expects of the largest one
/// they have, but never more than a world ETF, so that a high hope does not look like a way out.
pub fn broad_fund_return(plan: &FinancialPlan) -> f64 {
    let size = |a: &Asset| a.balance + a.monthly_contribution * 12.0;
    plan.assets
        .iter()
        .filter(|a| a.risk() == Risk::Stocks && size(a) > 0.0)
        .max_by(|a, b| size(a).total_cmp(&size(b)))
        .map_or(WORLD_ETF_RETURN, |a| a.net_return().min(WORLD_ETF_RETURN))
}

/// The levers for a (validated) plan; None in retirement and where there is no likelihood.
pub fn levers(plan: &FinancialPlan, as_of: CalendarDate) -> Option<Levers> {
    if plan.assumptions.is_retired() {
        return None;
    }
    let simulate = |plan: &FinancialPlan| Simulation::of(plan, as_of, &|_, _| None, Change::Nothing);
    let usual = simulate(plan)?;
    let today = usual.lasts();
    if today >= CAREFUL {
        return Some(Levers { today, helpful: Vec::new() });
    }
    let lasts_in = |plan: &FinancialPlan| simulate(plan).map_or(0.0, |s| s.lasts());
    let helps = |found: &Leverage| found.lasts >= today + NOTICEABLE;

    let mut helpful: Vec<Leverage> = save_more(plan, &usual, simulate).into_iter().filter(helps).collect();

    let mut moves: Vec<Leverage> = moves(plan)
        .into_iter()
        .map(|(lever, plan)| Leverage { lever, lasts: lasts_in(&plan) })
        .chain(half_to_bonds(plan, as_of))
        .filter(helps)
        .collect();
    moves.sort_by(|a, b| b.lasts.total_cmp(&a.lasts));
    moves.truncate(MOST_MOVES);
    helpful.extend(moves);

    let longer = work_longer(plan).map(|(lever, plan)| Leverage { lever, lasts: lasts_in(&plan) });
    helpful.extend(longer.filter(helps));

    let careful = usual.careful_monthly();
    if careful > 0.0 {
        let lever = Lever::LiveOnLess { monthly: careful, instead_of: usual.need() };
        helpful.push(Leverage { lever, lasts: usual.lasts_with(careful) });
    }
    Some(Levers { today, helpful })
}

/// The lowest amount with which the plan is safe, or the most that seems possible.
fn save_more(
    plan: &FinancialPlan,
    usual: &Simulation,
    simulate: impl Fn(&FinancialPlan) -> Option<Simulation>,
) -> Option<Leverage> {
    let most = (average_monthly_salary(&plan.assumptions) * MOST_SAVED / SAVING_STEP).floor() as u32;
    if most == 0 {
        return None;
    }
    let mut more = plan.clone();
    more.assets.push(Asset { monthly_contribution: SAVING_STEP, ..fund(plan, AssetCategory::Free) });
    let more = simulate(&more)?;
    let lasts = |steps: u32| usual.lasts_towards(&more, f64::from(steps));
    let (mut too_little, mut enough) = (0, most);
    while enough - too_little > 1 {
        let middle = u32::midpoint(too_little, enough);
        if lasts(middle) >= CAREFUL { enough = middle } else { too_little = middle }
    }
    let lever = Lever::SaveMore { monthly: f64::from(enough) * SAVING_STEP };
    Some(Leverage { lever, lasts: lasts(enough) })
}

/// The ways to invest differently that apply to this plan.
fn moves(plan: &FinancialPlan) -> Vec<(Lever, FinancialPlan)> {
    let is_calm = |a: &Asset| a.risk() == Risk::Account;
    let is_speculative = |a: &Asset| a.risk().volatility() > Risk::Stocks.volatility();
    let fund = |category| fund(plan, category);
    [
        (Lever::ContributionsToFund, contributions_to_fund(plan, |a| a.risk() != Risk::Stocks)),
        (Lever::AccountsToFund, moved(plan, is_calm, 1.0, fund)),
        (Lever::SpeculationToFund, moved(plan, is_speculative, 1.0, fund)),
    ]
    .into_iter()
    .filter_map(|(lever, plan)| Some((lever, plan?)))
    .collect()
}

/// The plan with the contributions of some assets in a broad fund; what is there stays.
pub(crate) fn contributions_to_fund(plan: &FinancialPlan, is_from: impl Fn(&Asset) -> bool) -> Option<FinancialPlan> {
    moved(plan, is_from, 0.0, |category| fund(plan, category))
}

/// The plan with a share of the balances and all contributions of some assets moved. The
/// emergency fund stays, and the pillar 3a stays pillar 3a. None if there is nothing to move.
fn moved(
    plan: &FinancialPlan,
    is_from: impl Fn(&Asset) -> bool,
    of_balance: f64,
    to: impl Fn(AssetCategory) -> Asset,
) -> Option<FinancialPlan> {
    let mut plan = plan.clone();
    let mut anything = false;
    for category in [AssetCategory::Pillar3a, AssetCategory::Free] {
        // Contributions keep their day of the month, so every asset gets its own counterpart.
        let mut targets = Vec::new();
        for asset in plan.assets.iter_mut().filter(|a| a.category == category && is_from(a)) {
            // Chosen first: the estimate is not to change with the asset.
            asset.risk = Some(asset.risk());
            let (balance, monthly) = (asset.balance * of_balance, asset.monthly_contribution);
            asset.balance -= balance;
            asset.monthly_contribution -= monthly;
            anything |= balance > 0.0 || monthly > 0.0;
            targets.push(Asset {
                id: format!("{}-moved", asset.id),
                balance,
                monthly_contribution: monthly,
                contribution_day: asset.contribution_day,
                ..to(category)
            });
        }
        plan.assets.extend(targets);
    }
    anything.then_some(plan)
}

pub(crate) fn fund(plan: &FinancialPlan, category: AssetCategory) -> Asset {
    Asset {
        id: "more".to_owned(),
        name: String::new(),
        category,
        balance: 0.0,
        monthly_contribution: 0.0,
        contribution_day: None,
        expected_return: broad_fund_return(plan),
        costs: None,
        unit_price: None,
        units: None,
        risk: Some(Risk::Stocks),
    }
}

/// Not from now on: until shortly before retirement the money is to bring a return.
fn half_to_bonds(plan: &FinancialPlan, as_of: CalendarDate) -> Option<Leverage> {
    let a = &plan.assumptions;
    let last_year = a.retirement_year() - 1;
    let years = (last_year - a.current_year()).min(BOND_YEARS);
    if years < 1 {
        return None;
    }
    let moved = |asset: &Asset, year: i32| {
        (asset.risk() != Risk::Account).then(|| Moved {
            // The same step every year.
            share: 0.5 * (f64::from(years - (last_year - year)) / f64::from(years)).clamp(0.0, 1.0),
            expected_return: BOND_RETURN,
            volatility: BOND_VOLATILITY,
        })
    };
    let simulation = Simulation::of(plan, as_of, &|_, _| None, Change::Moved(&moved))?;
    Some(Leverage { lever: Lever::HalfToBonds { years }, lasts: simulation.lasts() })
}

fn work_longer(plan: &FinancialPlan) -> Option<(Lever, FinancialPlan)> {
    let mut plan = plan.clone();
    let a = &mut plan.assumptions;
    // Without a year of birth it is assumed from the year of retirement, which is about to change.
    if a.birth_year.is_none_or(|year| !year.is_finite()) {
        a.birth_year = Some(f64::from(a.retirement_year() - retirement_year_of(0, DEFAULT_RETIREMENT_AGE)));
    }
    let until_age = a.retirement_age()? + LONGER;
    a.retirement_year += f64::from(LONGER);
    (until_age <= OLDEST_WORKING).then_some((Lever::WorkLonger { years: LONGER, until_age }, plan))
}
