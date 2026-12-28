//! How likely is it that the money lasts? The plan run through many times, with good and bad
//! years in random order (a Monte Carlo simulation). With the same return every year a plan
//! looks safer than it is: losses early in retirement hurt more than the average shows.
//!
//! - Only the returns vary. In every run a year is good or bad for all funds and shares at once
//!   (cautious: nothing makes up for the losses of the rest), and the more an asset
//!   fluctuates ([`Risk::volatility`]), the more it moves. Crypto follows the markets only in
//!   part ([`CRYPTO_WITH_MARKETS`]).
//! - The expected return is the middle: half of the runs do better, half worse. Single stocks
//!   and crypto are different: there it is the average, and most runs do worse. Otherwise a few
//!   runs with enormous gains would make a plan look better the more it speculates.
//! - The random numbers are always the same ones, so the same plan gives the same figures,
//!   and two plans differ only by what is different about them.
//! - Working life goes on into retirement: saving as in [`crate::projection`], then living on
//!   the need as in [`crate::drawdown`]. The PK pension stays the same in francs there, too.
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
use crate::wizard::DEFAULT_RETIREMENT_AGE;

/// Runs of the plan; they come in pairs that mirror each other, which keeps the middle steady.
pub const RUNS: usize = 2_000;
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

/// Random numbers around 0 (normally distributed), a row of [`MAX_YEARS`] for each pair of runs.
static MARKETS: LazyLock<Vec<f64>> = LazyLock::new(|| random_numbers(2_026));
/// The part of the luck of crypto that has nothing to do with the markets.
static CRYPTO_ALONE: LazyLock<Vec<f64>> = LazyLock::new(|| random_numbers(2_009));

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

fn luck(run: usize, year: usize) -> Luck {
    let index = run / 2 * MAX_YEARS + year.min(MAX_YEARS - 1);
    let mirrored = if run.is_multiple_of(2) { 1.0 } else { -1.0 };
    let markets = mirrored * MARKETS[index];
    // What is left for its own luck, so that crypto fluctuates as much as before.
    let own = (1.0 - CRYPTO_WITH_MARKETS * CRYPTO_WITH_MARKETS).sqrt();
    Luck { markets, crypto: CRYPTO_WITH_MARKETS * markets + own * mirrored * CRYPTO_ALONE[index] }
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

/// What the ups and downs of a single stock or crypto cost in the middle, as a factor per
/// year: with it a few large gains and many losses are the expected return on average.
fn cost_of_speculation(volatility: f64) -> f64 {
    let usual = Risk::Stocks.volatility();
    if volatility > usual { ((usual * usual - volatility * volatility) / 2.0).exp() } else { 1.0 }
}

/// The return per year in the middle of the runs: the expected one, but less for single stocks
/// and crypto, whose average comes from a few large gains.
pub fn middle_return(asset: &Asset) -> f64 {
    (1.0 + asset.expected_return) * cost_of_speculation(asset.risk().volatility()) - 1.0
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
    /// Crypto above this share of what can be spent goes into the asset with the index `fund`
    /// at the beginning of every year.
    CryptoAtMost {
        share: f64,
        fund: usize,
    },
}

/// [`Change::CryptoAtMost`] for the assets of a plan.
struct Limit {
    share: f64,
    fund: usize,
    crypto: Vec<bool>,
}

impl Limit {
    fn apply(&self, balances: &mut [f64], spendable: &[bool]) {
        let total = sum(balances.iter().zip(spendable).filter(|(_, s)| **s).map(|(b, _)| *b));
        let crypto = sum(balances.iter().zip(&self.crypto).filter(|(_, c)| **c).map(|(b, _)| *b));
        let excess = crypto - total * self.share;
        if excess > 0.0 {
            let left = 1.0 - excess / crypto;
            balances.iter_mut().zip(&self.crypto).filter(|(_, c)| **c).for_each(|(b, _)| *b *= left);
            balances[self.fund] += excess;
        }
    }
}

/// All runs of a plan, before anything is counted.
pub(crate) struct Simulation {
    course: Course,
    /// By run: what there would be to spend in each year of retirement if nothing were taken out.
    untouched: Vec<Vec<f64>>,
    /// The average of `totals` over endless runs. The runs themselves would not tell it: with
    /// crypto it depends on a few that are too rare. Not for [`Change::CryptoAtMost`].
    pub(crate) average_total: f64,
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
        let limit = if let Change::CryptoAtMost { share, fund } = change {
            // From the pillar 3a nothing can be taken out for it.
            let crypto = |x: &Asset| x.risk() == Risk::Crypto && x.category == AssetCategory::Free;
            Some(Limit { share, fund, crypto: plan.assets.iter().map(crypto).collect() })
        } else {
            None
        };
        let step = |x: &Asset, year: i32| {
            let special = unexpected(x, year);
            let growth = special.unwrap_or(1.0 + x.expected_return);
            // The loss is what happens that year, nothing on top of it.
            let volatility = if special.is_some_and(|g| g < 1.0) { 0.0 } else { x.risk().volatility() };
            Step {
                growth: growth * cost_of_speculation(volatility),
                volatility,
                is_crypto: x.risk() == Risk::Crypto,
                paid_in: 0.0,
                at_least: 0.0,
                moved: moved_in(x, year),
            }
        };
        let working = (now..if retired { now } else { start })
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
        };

        let has_money =
            plan.assets.iter().any(|x| is_spendable(x) && (x.balance > 0.0 || x.monthly_contribution > 0.0));
        if need <= 0.0 || !has_money {
            return None;
        }

        let (totals, untouched) =
            (0..RUNS).map(|run| course.run(plan, |step, year| step.factor(luck(run, year)))).unzip();
        let (average_total, _) = course.run(plan, |step, _| step.average());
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
            average_total,
            retired,
            age_assumed: birth_year.is_none(),
        })
    }

    /// By run: what there would be to spend at the end if nothing were taken out.
    pub(crate) fn untouched_at_end(&self) -> impl Iterator<Item = f64> {
        self.untouched.iter().map(|untouched| untouched.last().copied().unwrap_or_default())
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
        share_of(self.untouched.iter().filter(|untouched| self.course.runs_out(untouched, need).is_none()).count())
    }

    /// The share with `factor` times the difference `other` makes. `other` is the same plan with
    /// something saved on top that is not taxed: twice as much saved then leaves twice as much.
    pub(crate) fn lasts_towards(&self, other: &Self, factor: f64) -> f64 {
        let lasts = |(untouched, more): (&Vec<f64>, &Vec<f64>)| {
            let between: Vec<f64> = untouched.iter().zip(more).map(|(a, b)| a + (b - a) * factor).collect();
            self.course.runs_out(&between, self.need).is_none()
        };
        share_of(self.untouched.iter().zip(&other.untouched).filter(|pair| lasts(*pair)).count())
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
        let mut lasting = RUNS;
        let by_age = (self.start - self.born..)
            .zip(short)
            .map(|(age, short)| {
                lasting -= short;
                (age, share_of(lasting))
            })
            .collect();
        self.totals.sort_by(f64::total_cmp);
        let totals = &self.totals;
        Likelihood {
            lasts: share_of(lasting),
            until_age: self.until_age,
            by_age,
            need_monthly: self.need,
            pensions_monthly: self.pensions_monthly,
            careful_monthly: self.careful_monthly(),
            at_retirement: (!self.retired).then(|| Range {
                low: totals[RUNS / 10],
                middle: f64::midpoint(totals[RUNS / 2 - 1], totals[RUNS / 2]),
                high: totals[RUNS - 1 - RUNS / 10],
            }),
            retirement_age: (!self.retired).then_some(self.start - self.born),
            age_assumed: self.age_assumed,
        }
    }
}

fn share_of(runs: usize) -> f64 {
    runs as f64 / RUNS as f64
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
    /// The average of [`Step::factor`]: with ups and downs it is above the middle.
    fn average(&self) -> f64 {
        let average = |middle: f64, volatility: f64| middle * (volatility * volatility / 2.0).exp();
        let own = average(self.growth, self.volatility);
        self.moved.map_or(own, |m| (1.0 - m.share) * own + m.share * average(1.0 + m.expected_return, m.volatility))
    }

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
        let years: Vec<Luck> = (0..RUNS).flat_map(|run| (0..MAX_YEARS).map(move |year| luck(run, year))).collect();
        let average = |of: fn(&Luck) -> f64| sum(years.iter().map(of)) / years.len() as f64;
        assert!((average(|l| l.markets * l.markets) - 1.0).abs() < 0.02);
        assert!((average(|l| l.crypto * l.crypto) - 1.0).abs() < 0.02);
        assert!((average(|l| l.markets * l.crypto) - CRYPTO_WITH_MARKETS).abs() < 0.02);
    }
}
