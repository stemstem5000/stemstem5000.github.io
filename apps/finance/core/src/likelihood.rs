//! How likely is it that the money lasts? The plan run through many times, with good and bad
//! years in random order (a Monte Carlo simulation). With the same return every year a plan
//! looks safer than it is: losses early in retirement hurt more than the average shows.
//!
//! - Only the returns vary. In every run a year is good or bad for all funds and shares at once
//!   (cautious: nothing makes up for the losses of the rest), and the more an asset
//!   fluctuates ([`Risk::volatility`]), the more it moves. Crypto follows the markets only in
//!   part ([`CRYPTO_WITH_MARKETS`]).
//! - The expected return is the middle for every asset: half of the runs do better, half worse.
//!   With contributions, too: see [`keep_middle_at_base`]. People take it from forecasts, which say the same for funds, stocks and crypto. The risk
//!   shows only in how far apart the runs end, so it matters that the forecast is right.
//! - The random numbers are always the same ones, so the same plan gives the same figures,
//!   and two plans differ only by what is different about them.
//! - Working life goes on into retirement: saving as in [`crate::projection`], then living on
//!   the need as in [`crate::drawdown`]. The PK pension stays the same in francs there, too.
//! - If the plan pays the tax on wealth out of the wealth, every run pays its own, until retirement.
//! - The pillar 3a is taxed when it is drawn, and cash stays untouched as a reserve.

use std::sync::LazyLock;

use crate::capital_tax::{PayoutTax, payout_tax_today};
use crate::drawdown::{is_spendable, need_monthly, pensions_monthly};
use crate::math::{growth_factor, sum};
use crate::pensions::{AHV_PAYMENTS_PER_YEAR, Pensions, average_monthly_salary};
use crate::plan::{Asset, AssetCategory, CalendarDate, FinancialPlan, Risk};
use crate::projection::{
    GrowthOf, annual_contribution, contribution_indexation, remaining_contribution_months, remaining_contributions,
    tops_up_fund,
};
use crate::scenarios::{Scenario, case_summary, plan_under};
use crate::wealth_tax::YearlyTax;
use crate::wizard::DEFAULT_RETIREMENT_AGE;

/// How many times the plan is run through. The runs come in pairs that mirror each other,
/// which keeps the middle steady.
pub const RUNS: usize = 10_000;
/// The first runs are enough to find the middle of an asset, and much faster.
const RUNS_FOR_MIDDLE: usize = 2_000;
/// The share of the runs in which the money has to last for an amount to count as careful.
pub const CAREFUL: f64 = 0.85;
/// Below this share it is not just tight any more but uncertain.
pub const TIGHT: f64 = 0.65;
/// How closely crypto follows the stock markets, from 0 (not at all) to 1 (always): the
/// correlation. For Bitcoin it was 0.2 on average from 2014 to 2025, but between 0 and 0.6
/// since 2020 and about 0.5 lately (CME Group, 2025). The cautious end of it is taken.
pub const CRYPTO_WITH_MARKETS: f64 = 0.5;
/// No plan reaches further.
const MAX_YEARS: usize = 100;
/// Rounding must not make a plan fail that uses up its last franc.
const TOLERANCE: f64 = 1e-6;

impl Risk {
    /// How much the return of a single year typically is off the expected one (the standard
    /// deviation). Rounded assumptions: broad stock markets fluctuate by 15 to 20 % a year,
    /// Bitcoin by 60 to 80 % for long, less in recent years.
    pub fn volatility(self) -> f64 {
        match self {
            Risk::Account => 0.0,
            Risk::Mixed => 0.1,
            Risk::Stocks => 0.15,
            Risk::SingleStocks => 0.3,
            Risk::Crypto | Risk::Speculative => 0.6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Safety {
    Safe,
    Tight,
    Uncertain,
}

/// What the wealth at retirement may be, in today's money and with cash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    /// One run in ten ends below.
    pub low: f64,
    pub middle: f64,
    /// One run in ten ends above.
    pub high: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Likelihood {
    /// The share of the runs in which the money lasts until `until_age`.
    pub lasts: f64,
    pub until_age: i32,
    /// The age and the share of the runs that still cover the need in that year, from retirement on.
    pub by_age: Vec<(i32, f64)>,
    /// Lived on per month, pensions included, in today's money.
    pub need_monthly: f64,
    /// The pensions that are part of it, all of them once they are paid.
    pub pensions_monthly: f64,
    /// What can be lived on per month so that it lasts in [`CAREFUL`] of the runs.
    pub careful_monthly: f64,
    /// In working life only.
    pub at_retirement: Option<Range>,
    /// The age in the first year of retirement; an assumption without a year of birth.
    pub retirement_age: Option<i32>,
    pub age_assumed: bool,
}

/// What comes out of every single run, sorted from the worst to the best, in today's money.
#[derive(Clone, Debug, PartialEq)]
pub struct Runs {
    /// What could be lived on per month so that the money just lasts, pensions included.
    pub monthly: Vec<f64>,
    /// The wealth at retirement with cash; in working life only.
    pub at_retirement: Option<Vec<f64>>,
}

/// All runs of a (validated) plan one by one; None where there is no [`likelihood`].
pub fn all_runs(plan: &FinancialPlan, as_of: CalendarDate) -> Option<Runs> {
    let simulation = Simulation::of(plan, as_of, &|_, _| None, Change::Nothing)?;
    let sorted = |mut amounts: Vec<f64>| {
        amounts.sort_by(f64::total_cmp);
        amounts
    };
    let monthly = simulation.untouched.iter().map(|untouched| simulation.affordable(untouched)).collect();
    Some(Runs { monthly: sorted(monthly), at_retirement: (!simulation.retired).then(|| sorted(simulation.totals)) })
}

/// How a case ends with the same return in every year, in the terms of [`Runs`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteadyEnd {
    pub case: Scenario,
    /// While working what the overview says, with the withdrawal rate; in retirement the most
    /// that lasts until the planned age.
    pub monthly: f64,
    pub at_retirement: Option<f64>,
}

/// Every one of [`Scenario::CASES`] without ups and downs, to compare the runs with.
pub fn steady_ends(plan: &FinancialPlan, as_of: CalendarDate) -> Vec<SteadyEnd> {
    let end = |case: Scenario| {
        let overview = (!plan.assumptions.is_retired()).then(|| case_summary(plan, case, as_of).pension.total_monthly);
        let mut plan = plan_under(plan, case);
        // The return is set already; what is left of the risk are the ups and downs.
        plan.assets.iter_mut().for_each(|asset| asset.risk = Some(Risk::Account));
        let simulation = Simulation::with_runs(1, &plan, as_of, &|_, _| None, Change::Nothing)?;
        Some(SteadyEnd {
            case,
            monthly: match overview {
                Some(monthly) => monthly,
                None => simulation.affordable(simulation.untouched.first()?),
            },
            at_retirement: if simulation.retired { None } else { simulation.totals.first().copied() },
        })
    };
    Scenario::CASES.into_iter().filter_map(end).collect()
}

/// The share of the sorted amounts that are at least `amount`.
pub fn share_at_least(sorted: &[f64], amount: f64) -> f64 {
    (sorted.len() - sorted.partition_point(|a| *a < amount)) as f64 / sorted.len().max(1) as f64
}

impl Likelihood {
    pub fn safety(&self) -> Safety {
        match self.lasts {
            share if share >= CAREFUL => Safety::Safe,
            share if share >= TIGHT => Safety::Tight,
            _ => Safety::Uncertain,
        }
    }

    /// In how many of ten runs the money lasts, for a sentence.
    pub fn of_ten(&self) -> u32 {
        (self.lasts * 10.0).round() as u32
    }
}

/// The random numbers of all runs, by pair of runs a row of [`MAX_YEARS`].
struct Numbers {
    markets: Vec<f64>,
    /// The part of the luck of crypto that has nothing to do with the markets.
    crypto_alone: Vec<f64>,
}

static NUMBERS: LazyLock<Numbers> =
    LazyLock::new(|| Numbers { markets: random_numbers(2_026), crypto_alone: random_numbers(2_009) });

/// Random numbers around 0, normally distributed.
fn random_numbers(start: u64) -> Vec<f64> {
    // SplitMix64 with a fixed start: small, and the same on every device.
    let mut state = start;
    let mut uniform = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        // Never 0, which has no logarithm.
        (((z ^ (z >> 31)) >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    };
    (0..RUNS / 2 * MAX_YEARS)
        .map(|_| (-2.0 * uniform().ln()).sqrt() * (std::f64::consts::TAU * uniform()).cos())
        .collect()
}

/// How good or bad a year of a run is.
#[derive(Clone, Copy)]
struct Luck {
    markets: f64,
    crypto: f64,
}

fn luck(numbers: &Numbers, run: usize, year: usize) -> Luck {
    let index = run / 2 * MAX_YEARS + year.min(MAX_YEARS - 1);
    let mirrored = if run.is_multiple_of(2) { 1.0 } else { -1.0 };
    let markets = mirrored * numbers.markets[index];
    // What is left for its own luck, so that crypto fluctuates as much as before.
    let own = (1.0 - CRYPTO_WITH_MARKETS * CRYPTO_WITH_MARKETS).sqrt();
    Luck { markets, crypto: CRYPTO_WITH_MARKETS * markets + own * mirrored * numbers.crypto_alone[index] }
}

/// A year of retirement: the need is `need_factor` times the need per month in today's money,
/// and the pensions pay a part of it.
struct NeedOfYear {
    need_factor: f64,
    /// Added whatever the need is: with a withdrawal that stays the same in francs.
    fixed: f64,
    pensions: f64,
}

impl NeedOfYear {
    fn withdrawal(&self, need_monthly: f64) -> f64 {
        (need_monthly * self.need_factor + self.fixed - self.pensions).max(0.0)
    }
}

/// What an asset does in a year, the same in every run.
struct Step {
    /// The expected factor on its balance.
    growth: f64,
    volatility: f64,
    /// Has the luck of crypto, not the one of the markets.
    is_crypto: bool,
    /// Paid in after that.
    paid_in: f64,
    /// Topped up to this factor of the previous balance, if it brought less.
    at_least: f64,
    /// A part does something else, with the luck of the markets.
    moved: Option<Moved>,
}

/// Lowers the growth of an asset in working life so that the middle of the runs is the base
/// case, which is what the expected return stands for. Without it contributions would lift the
/// middle, for crypto by half: those bought in bad years gain more than the others lose.
fn keep_middle_at_base(working: &mut [Vec<Step>], index: usize, asset: &Asset) {
    let paid_in: Vec<f64> = working.iter().map(|steps| steps[index].paid_in).collect();
    let is_crypto = asset.risk() == Risk::Crypto;
    let share = |expected: f64, volatility: f64, is_crypto: bool| {
        share_of_growth(asset.balance, &paid_in, 1.0 + expected, volatility, is_crypto)
    };
    let own = share(asset.net_return(), asset.risk().volatility(), is_crypto);
    let moved = working.iter().find_map(|steps| steps[index].moved);
    let moved = moved.map_or(1.0, |m| share(m.expected_return, m.volatility, false));
    for step in working.iter_mut().skip(1).map(|steps| &mut steps[index]) {
        // A year that is not as expected has no ups and downs and stays as it is.
        if step.volatility > 0.0 {
            step.growth *= own;
        }
        if let Some(m) = &mut step.moved {
            m.expected_return = (1.0 + m.expected_return) * moved - 1.0;
        }
    }
}

/// The factor on `growth` with which the middle of the runs ends where a steady growth does.
/// The first year is the current one, without growth.
fn share_of_growth(balance: f64, paid_in: &[f64], growth: f64, volatility: f64, is_crypto: bool) -> f64 {
    if volatility == 0.0 || paid_in.len() < 2 || paid_in.iter().all(|p| *p <= 0.0) {
        return 1.0;
    }
    let start = balance + paid_in[0];
    let later = &paid_in[1..];
    let base = later.iter().fold(start, |balance, paid_in| balance * growth + paid_in);
    let ups_and_downs: Vec<f64> = (0..RUNS_FOR_MIDDLE)
        .flat_map(|run| (1..=later.len()).map(move |year| luck(&NUMBERS, run, year)))
        .map(|luck| growth * (volatility * if is_crypto { luck.crypto } else { luck.markets }).exp())
        .collect();
    let mut ends = vec![0.0; RUNS_FOR_MIDDLE];
    let mut middle = |share: f64| {
        for (end, factors) in ends.iter_mut().zip(ups_and_downs.chunks(later.len())) {
            *end = factors.iter().zip(later).fold(start, |balance, (f, paid_in)| balance * f * share + paid_in);
        }
        *ends.select_nth_unstable_by(RUNS_FOR_MIDDLE / 2, f64::total_cmp).1
    };
    let (mut low, mut high) = (0.5, 1.0);
    for _ in 0..14 {
        let share = f64::midpoint(low, high);
        if middle(share) > base { high = share } else { low = share }
    }
    high
}

/// The plan as a table of years, ready to be run many times.
struct Course {
    balances: Vec<f64>,
    spendable: Vec<bool>,
    /// Which assets are taxed when they are drawn, at retirement.
    taxed: Vec<bool>,
    /// Years until retirement, by asset; none in retirement.
    working: Vec<Vec<Step>>,
    /// Years of retirement, by asset; the growth comes after the withdrawal.
    retired: Vec<Vec<Step>>,
    needs: Vec<NeedOfYear>,
    /// Prices at retirement compared with today.
    prices: f64,
    limit: Option<Limit>,
    yearly_tax: Option<YearlyTax>,
}

/// The likelihood for a (validated) plan; None without a need to cover or money to do it with.
pub fn likelihood(plan: &FinancialPlan, as_of: CalendarDate) -> Option<Likelihood> {
    likelihood_with(plan, as_of, &|_, _| None)
}

/// [`likelihood`] with some years that are not as expected, like a crash. A year in which an
/// asset loses is taken as it is; the years after it fluctuate again.
pub(crate) fn likelihood_with(plan: &FinancialPlan, as_of: CalendarDate, unexpected: GrowthOf) -> Option<Likelihood> {
    Some(Simulation::of(plan, as_of, unexpected, Change::Nothing)?.likelihood())
}

/// The part of an asset that is invested differently during a year.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moved {
    pub share: f64,
    pub expected_return: f64,
    pub volatility: f64,
}

/// What is done differently from the plan. The current year stays as it is.
#[derive(Clone, Copy)]
pub(crate) enum Change<'a> {
    Nothing,
    /// Which part of an asset is moved in a year, if any.
    Moved(&'a dyn Fn(&Asset, i32) -> Option<Moved>),
    /// Assets of this kind above this share of what can be spent go into the asset with the
    /// index `fund` at the beginning of every year.
    AtMost {
        kind: Risk,
        share: f64,
        fund: usize,
    },
}

/// [`Change::AtMost`] for the assets of a plan.
struct Limit {
    share: f64,
    fund: usize,
    limited: Vec<bool>,
}

impl Limit {
    fn apply(&self, balances: &mut [f64], spendable: &[bool]) {
        let total = sum(balances.iter().zip(spendable).filter(|(_, s)| **s).map(|(b, _)| *b));
        let limited = sum(balances.iter().zip(&self.limited).filter(|(_, c)| **c).map(|(b, _)| *b));
        let excess = limited - total * self.share;
        if excess > 0.0 {
            let left = 1.0 - excess / limited;
            balances.iter_mut().zip(&self.limited).filter(|(_, c)| **c).for_each(|(b, _)| *b *= left);
            balances[self.fund] += excess;
        }
    }
}

/// All runs of a plan, before anything is counted.
pub(crate) struct Simulation {
    course: Course,
    /// By run: what there would be to spend in each year of retirement if nothing were taken out.
    untouched: Vec<Vec<f64>>,
    /// By run: the wealth at retirement in today's money.
    pub(crate) totals: Vec<f64>,
    need: f64,
    pensions_monthly: f64,
    /// The first year of retirement, or of the plan in retirement.
    pub(crate) start: i32,
    /// The year of birth, or the assumed one.
    pub(crate) born: i32,
    pub(crate) until_age: i32,
    /// Prices at the end of the plan compared with today.
    end_prices: f64,
    retired: bool,
    age_assumed: bool,
}

impl Simulation {
    pub(crate) fn of(plan: &FinancialPlan, as_of: CalendarDate, unexpected: GrowthOf, change: Change) -> Option<Self> {
        Self::with_runs(RUNS, plan, as_of, unexpected, change)
    }

    fn with_runs(
        runs: usize,
        plan: &FinancialPlan,
        as_of: CalendarDate,
        unexpected: GrowthOf,
        change: Change,
    ) -> Option<Self> {
        let a = &plan.assumptions;
        let now = a.current_year();
        let retired = a.is_retired();
        let start = if retired { now } else { a.retirement_year() };
        let birth_year = a.birth_year.filter(|y| y.is_finite()).map(|y| y as i32);
        let born = birth_year.unwrap_or(start - DEFAULT_RETIREMENT_AGE);
        let until_age = a.plan_until_age().max(start - born);

        let pensions = Pensions::of(a);
        let (need, all_pensions) = if retired {
            (need_monthly(a)?, pensions_monthly(a, 0.0))
        } else {
            (average_monthly_salary(a) * a.target_replacement_rate, pensions.average_monthly())
        };

        let moved_in = |x: &Asset, year: i32| if let Change::Moved(of) = change { of(x, year) } else { None };
        let limit = if let Change::AtMost { kind, share, fund } = change {
            // From the pillar 3a nothing can be taken out for it.
            let limited = |x: &Asset| x.risk() == kind && x.category == AssetCategory::Free;
            Some(Limit { share, fund, limited: plan.assets.iter().map(limited).collect() })
        } else {
            None
        };
        let step = |x: &Asset, year: i32| {
            let special = unexpected(x, year);
            let growth = special.unwrap_or(1.0 + x.net_return());
            // The loss is what happens that year, nothing on top of it.
            let volatility = if special.is_some_and(|g| g < 1.0) { 0.0 } else { x.risk().volatility() };
            Step {
                growth,
                volatility,
                is_crypto: x.risk() == Risk::Crypto,
                paid_in: 0.0,
                at_least: 0.0,
                moved: moved_in(x, year),
            }
        };
        let mut working: Vec<Vec<Step>> = (now..if retired { now } else { start })
            .map(|year| {
                plan.assets
                    .iter()
                    .map(|x| {
                        if year == now {
                            // Like the projection: no return in what is left of this year.
                            let growth = unexpected(x, year).unwrap_or(1.0);
                            let months = f64::from(remaining_contributions(x, as_of, now));
                            let paid_in = months * x.monthly_contribution;
                            return Step {
                                growth,
                                volatility: 0.0,
                                is_crypto: false,
                                paid_in,
                                at_least: 0.0,
                                moved: None,
                            };
                        }
                        Step {
                            paid_in: annual_contribution(x) * contribution_indexation(plan, year),
                            at_least: if tops_up_fund(plan, x) { 1.0 + a.inflation } else { 0.0 },
                            ..step(x, year)
                        }
                    })
                    .collect()
            })
            .collect();
        for (index, asset) in plan.assets.iter().enumerate() {
            keep_middle_at_base(&mut working, index, asset);
        }
        let years = start..=born + until_age;
        let retired_steps = years
            .clone()
            .map(|year| {
                let still = |_: &Asset| Step {
                    growth: 1.0,
                    volatility: 0.0,
                    is_crypto: false,
                    paid_in: 0.0,
                    at_least: 0.0,
                    moved: None,
                };
                plan.assets.iter().map(|x| if year == now { still(x) } else { step(x, year) }).collect()
            })
            .collect();
        let needs = years
            .map(|year| {
                let since = f64::from(year - now);
                let prices = growth_factor(a.inflation, since);
                if retired {
                    let months = if year == now { f64::from(remaining_contribution_months(as_of, now)) } else { 12.0 };
                    let paid = pensions_monthly(a, since) * months;
                    if a.withdrawal_stays_same {
                        let fixed = paid - pensions_monthly(a, 0.0) * months;
                        return NeedOfYear { need_factor: months, fixed, pensions: paid };
                    }
                    return NeedOfYear { need_factor: prices * months, fixed: 0.0, pensions: paid };
                }
                let ahv = if a.ahv_start_year().is_none_or(|first| year >= first) {
                    pensions.ahv_monthly * AHV_PAYMENTS_PER_YEAR * prices
                } else {
                    0.0
                };
                let fund =
                    if year >= pensions.pension_fund_from { pensions.pension_fund_at_retirement * 12.0 } else { 0.0 };
                NeedOfYear { need_factor: prices * 12.0, fixed: 0.0, pensions: ahv + fund }
            })
            .collect();

        // In retirement the tax is the same in every run; the balances are what is left after it.
        let tax_left = if retired { payout_tax_today(plan).map_or(1.0, |t| t.share_left()) } else { 1.0 };
        let is_taxed = |x: &Asset| x.category == AssetCategory::Pillar3a;
        let course = Course {
            balances: plan.assets.iter().map(|x| x.balance * if is_taxed(x) { tax_left } else { 1.0 }).collect(),
            spendable: plan.assets.iter().map(is_spendable).collect(),
            taxed: plan.assets.iter().map(|x| !retired && is_taxed(x)).collect(),
            working,
            retired: retired_steps,
            needs,
            prices: growth_factor(a.inflation, f64::from(start - now)),
            limit,
            yearly_tax: YearlyTax::of(plan),
        };

        let has_money =
            plan.assets.iter().any(|x| is_spendable(x) && (x.balance > 0.0 || x.monthly_contribution > 0.0));
        if need <= 0.0 || !has_money {
            return None;
        }

        let (totals, untouched) =
            (0..runs).map(|run| course.run(plan, |step, year| step.factor(luck(&NUMBERS, run, year)))).unzip();
        Some(Self {
            course,
            untouched,
            totals,
            need,
            pensions_monthly: all_pensions,
            start,
            born,
            until_age,
            end_prices: growth_factor(a.inflation, f64::from(born + until_age - now)),
            retired,
            age_assumed: birth_year.is_none(),
        })
    }

    /// By run: what there would be to spend at the end if nothing were taken out.
    pub(crate) fn untouched_at_end(&self) -> impl Iterator<Item = f64> {
        self.untouched.iter().map(|untouched| untouched.last().copied().unwrap_or_default())
    }

    fn share_of(&self, runs: usize) -> f64 {
        runs as f64 / self.untouched.len() as f64
    }

    /// By run: what is left at the end of the plan in today's money.
    pub(crate) fn left_at_end(&self) -> Vec<f64> {
        let left = |untouched: &Vec<f64>| {
            let taken = |(need, available): (&NeedOfYear, &f64)| {
                let withdrawal = need.withdrawal(self.need);
                if withdrawal > 0.0 { withdrawal / available } else { 0.0 }
            };
            let share = 1.0 - sum(self.course.needs.iter().zip(untouched).map(taken));
            untouched.last().map_or(0.0, |last| (last * share).max(0.0) / self.end_prices)
        };
        self.untouched.iter().map(left).collect()
    }

    pub(crate) fn need(&self) -> f64 {
        self.need
    }

    /// The share of the runs in which the money lasts.
    pub(crate) fn lasts(&self) -> f64 {
        self.lasts_with(self.need)
    }

    pub(crate) fn lasts_with(&self, need: f64) -> f64 {
        self.share_of(self.untouched.iter().filter(|untouched| self.course.runs_out(untouched, need).is_none()).count())
    }

    /// The share with `factor` times the difference `other` makes. `other` is the same plan with
    /// something saved on top that is not taxed: twice as much saved then leaves twice as much.
    pub(crate) fn lasts_towards(&self, other: &Self, factor: f64) -> f64 {
        let lasts = |(untouched, more): (&Vec<f64>, &Vec<f64>)| {
            let between: Vec<f64> = untouched.iter().zip(more).map(|(a, b)| a + (b - a) * factor).collect();
            self.course.runs_out(&between, self.need).is_none()
        };
        self.share_of(self.untouched.iter().zip(&other.untouched).filter(|pair| lasts(*pair)).count())
    }

    /// The most that can be lived on per month in one run. At least the need exactly if the
    /// money lasts in it, so that counting these amounts gives the likelihood.
    fn affordable(&self, untouched: &[f64]) -> f64 {
        let lasts = |need: f64| self.course.runs_out(untouched, need).is_none();
        let (mut inside, mut outside) = (0.0, self.need);
        while lasts(outside) && outside < 1e9 {
            inside = outside;
            outside *= 2.0;
        }
        while outside - inside > 0.5 {
            let middle = f64::midpoint(inside, outside);
            if lasts(middle) { inside = middle } else { outside = middle }
        }
        inside
    }

    pub(crate) fn careful_monthly(&self) -> f64 {
        highest(self.need, |need| self.lasts_with(need) >= CAREFUL)
    }

    pub(crate) fn likelihood(mut self) -> Likelihood {
        // In which year of retirement the money runs out, by run.
        let mut short = vec![0_usize; self.course.needs.len()];
        for untouched in &self.untouched {
            if let Some(year) = self.course.runs_out(untouched, self.need) {
                short[year] += 1;
            }
        }
        let mut lasting = self.untouched.len();
        let by_age = (self.start - self.born..)
            .zip(short)
            .map(|(age, short)| {
                lasting -= short;
                (age, self.share_of(lasting))
            })
            .collect();
        self.totals.sort_by(f64::total_cmp);
        let totals = &self.totals;
        let runs = totals.len();
        Likelihood {
            lasts: self.share_of(lasting),
            until_age: self.until_age,
            by_age,
            need_monthly: self.need,
            pensions_monthly: self.pensions_monthly,
            careful_monthly: self.careful_monthly(),
            at_retirement: (!self.retired).then(|| Range {
                low: totals[runs / 10],
                middle: f64::midpoint(totals[runs / 2 - 1], totals[runs / 2]),
                high: totals[runs - 1 - runs / 10],
            }),
            retirement_age: (!self.retired).then_some(self.start - self.born),
            age_assumed: self.age_assumed,
        }
    }
}

/// The highest amount that `holds`, rounded down to ten francs.
fn highest(start: f64, holds: impl Fn(f64) -> bool) -> f64 {
    let step = 10.0;
    let (mut inside, mut outside) = (0_u64, ((start / step) as u64).max(1));
    while holds(outside as f64 * step) {
        inside = outside;
        outside *= 2;
        // Money that never runs out, whatever is spent, does not exist; only in case.
        if outside > 100_000_000 {
            break;
        }
    }
    while outside - inside > 1 {
        let middle = u64::midpoint(inside, outside);
        if holds(middle as f64 * step) { inside = middle } else { outside = middle }
    }
    inside as f64 * step
}

impl Course {
    /// One run, with the factor of a step in a year: the wealth at retirement in today's money, and what there would be to spend at
    /// the start of each year of retirement if nothing were taken out.
    ///
    /// That is enough to know for any need whether the money lasts: withdrawals are taken from
    /// all assets in proportion, so what is left after them is a share of these amounts.
    fn run(&self, plan: &FinancialPlan, factor_of: impl Fn(&Step, usize) -> f64) -> (f64, Vec<f64>) {
        let mut balances = self.balances.clone();
        for (year, steps) in self.working.iter().enumerate() {
            if let Some(limit) = self.limit.as_ref().filter(|_| year > 0) {
                limit.apply(&mut balances, &self.spendable);
            }
            for (balance, step) in balances.iter_mut().zip(steps) {
                let factor = factor_of(step, year).max(step.at_least);
                *balance = *balance * factor + step.paid_in;
            }
            // The current year stays as it is, like in the projection.
            if let Some(tax) = self.yearly_tax.as_ref().filter(|_| year > 0) {
                tax.take(&mut balances, year as i32);
            }
        }
        let total = sum(balances.iter().copied()) / self.prices;

        let pillar3a = sum(balances.iter().zip(&self.taxed).filter(|(_, taxed)| **taxed).map(|(b, _)| *b));
        if let Some(tax) = PayoutTax::of(&plan.assumptions, pillar3a / self.prices) {
            let left = tax.share_left();
            balances.iter_mut().zip(&self.taxed).filter(|(_, taxed)| **taxed).for_each(|(b, _)| *b *= left);
        }

        let untouched = self
            .retired
            .iter()
            .enumerate()
            .map(|(year, steps)| {
                let available = sum(balances.iter().zip(&self.spendable).filter(|(_, s)| **s).map(|(b, _)| *b));
                let year = self.working.len() + year;
                if let Some(limit) = self.limit.as_ref().filter(|_| year > 0) {
                    limit.apply(&mut balances, &self.spendable);
                }
                balances.iter_mut().zip(steps).for_each(|(balance, step)| *balance *= factor_of(step, year));
                available
            })
            .collect();
        (total, untouched)
    }

    /// The year of retirement the money does not cover any more.
    fn runs_out(&self, untouched: &[f64], need_monthly: f64) -> Option<usize> {
        let mut taken = 0.0;
        self.needs.iter().zip(untouched).position(|(need, available)| {
            let withdrawal = need.withdrawal(need_monthly);
            if withdrawal > 0.0 {
                taken += withdrawal / available;
            }
            withdrawal > 0.0 && taken > 1.0 + TOLERANCE
        })
    }
}

impl Step {
    fn factor(&self, luck: Luck) -> f64 {
        let noise = if self.is_crypto { luck.crypto } else { luck.markets };
        let own = if self.volatility == 0.0 { self.growth } else { self.growth * (self.volatility * noise).exp() };
        self.moved.map_or(own, |m| {
            (1.0 - m.share) * own + m.share * (1.0 + m.expected_return) * (m.volatility * luck.markets).exp()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crypto_fluctuates_fully_and_follows_the_markets_in_part() {
        let years: Vec<Luck> =
            (0..RUNS).flat_map(|run| (0..MAX_YEARS).map(move |year| luck(&NUMBERS, run, year))).collect();
        let average = |of: fn(&Luck) -> f64| sum(years.iter().map(of)) / years.len() as f64;
        assert!((average(|l| l.markets * l.markets) - 1.0).abs() < 0.02);
        assert!((average(|l| l.crypto * l.crypto) - 1.0).abs() < 0.02);
        assert!((average(|l| l.markets * l.crypto) - CRYPTO_WITH_MARKETS).abs() < 0.02);
    }
}
