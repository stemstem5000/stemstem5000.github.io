//! What if things go worse or better than expected? The plan recalculated with one
//! assumption changed at a time. Nothing of it is stored, and the plan stays as entered.

use crate::drawdown::{Drawdown, Trend, draw_down_with};
use crate::emergency_fund::emergency_fund_return;
use crate::likelihood::{Likelihood, likelihood_with};
use crate::plan::{Amounts, Asset, AssetCategory, CalendarDate, FinancialPlan, Risk};
use crate::projection::{Projection, project_wealth_with};
use crate::summary::{PlanSummary, summarize_plan};
use spaces_core::lang::tr;

/// Years a broad stock market takes after a crash to be back where it was. Rounded
/// assumption: with dividends it took about six years after 2007, longer after 2000.
pub const RECOVERY_YEARS: i32 = 6;

/// What a broad world ETF is assumed to bring per year: the savings for crypto go there once
/// it is worthless. About the long-term average of the stock market.
pub const WORLD_ETF_RETURN: f64 = 0.07;

/// What money moved to safety before retirement is assumed to bring per year: about what
/// Swiss savings accounts and bonds of good quality pay when interest rates are low.
pub const SAFE_RETURN: f64 = 0.005;

/// The account that holds everything not in the pillar 3a or in cash, if nothing is invested.
pub fn savings_account_name() -> &'static str {
    tr("Konto", "Account")
}

/// Percentage points the inflation is higher.
pub const HIGHER_INFLATION: f64 = 0.015;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// Saved but not invested: everything free is in one account with the return of the
    /// emergency fund, and the pillar 3a, which cannot be moved, brings the same. Cash stays as it is.
    SavingOnly,
    /// Returns below the expected ones, year after year.
    Bear,
    /// The plan as entered.
    Base,
    /// Returns above the expected ones, year after year.
    Bull,
    HigherInflation,
    /// One year with heavy losses at the worst moment: too late in working life to recover,
    /// and in retirement the expected returns again, without making up for the loss.
    Crash,
    /// Crypto becomes worthless at the worst moment; everything else goes as expected.
    CryptoWorthless,
}

impl Scenario {
    /// How the returns turn out over the years, compared with not investing at all.
    pub const CASES: [Scenario; 4] = [Self::SavingOnly, Self::Bear, Self::Base, Self::Bull];
    /// The cases a single event can happen in.
    pub const EVENT_CASES: [Scenario; 3] = [Self::Bear, Self::Base, Self::Bull];

    /// Single things going wrong, with the returns of a case otherwise; the end of crypto
    /// only for a plan with crypto in it.
    pub fn stress_tests(plan: &FinancialPlan) -> Vec<Scenario> {
        let has_crypto =
            plan.assets.iter().any(|a| a.risk() == Risk::Crypto && (a.balance > 0.0 || a.monthly_contribution > 0.0));
        [Self::HigherInflation, Self::Crash].into_iter().chain(has_crypto.then_some(Self::CryptoWorthless)).collect()
    }

    /// The share an asset loses in the year things go wrong; None: that year is like any other.
    pub fn loss(self, asset: &Asset) -> Option<f64> {
        match self {
            Scenario::Crash => Some(asset.risk().crash_loss()),
            Scenario::CryptoWorthless => (asset.risk() == Risk::Crypto).then_some(1.0),
            _ => None,
        }
    }

    /// The return per year of an asset, apart from the year of a crash. `account_return` is
    /// what an account brings, see [`emergency_fund_return`].
    pub fn expected_return(self, asset: &Asset, account_return: f64) -> f64 {
        let base = asset.expected_return;
        let spread = asset.risk().return_spread();
        match self {
            Scenario::SavingOnly if asset.category != AssetCategory::Cash => account_return,
            // An account does not go below zero; a loss that is planned stays.
            Scenario::Bear if base > 0.0 => (base - spread).max(0.0),
            Scenario::Bull => base + spread,
            _ => base,
        }
    }

    /// What a broad world ETF brings in this case.
    pub fn world_etf_return(self) -> f64 {
        let spread = Risk::Stocks.return_spread();
        match self {
            Scenario::Bear => WORLD_ETF_RETURN - spread,
            Scenario::Bull => WORLD_ETF_RETURN + spread,
            _ => WORLD_ETF_RETURN,
        }
    }
}

/// How a scenario ends. All amounts in today's money.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Working {
        /// Share of the need that pensions and wealth cover.
        coverage: f64,
        /// Per month; negative: the pension gap.
        surplus_monthly: f64,
    },
    Retired {
        /// The age at which the money no longer covers the need, if it does not last.
        runs_out_age: Option<i32>,
        until_age: i32,
        max_monthly: f64,
        trend: Trend,
        /// The age the money lasts to, also beyond `until_age`; None: longer than anyone needs.
        lasts_until_age: Option<i32>,
        /// The wealth left at `until_age`.
        left: f64,
        max_withdrawal: f64,
    },
}

impl From<&Drawdown> for Outcome {
    fn from(d: &Drawdown) -> Self {
        Outcome::Retired {
            runs_out_age: d.runs_out_age,
            until_age: d.until_age,
            max_monthly: d.max_monthly,
            trend: d.trend,
            lasts_until_age: d.lasts_until_age,
            left: d.available_at_end,
            max_withdrawal: d.max_withdrawal(),
        }
    }
}

impl Outcome {
    /// Whether the money is enough.
    pub fn is_enough(self) -> bool {
        match self {
            Outcome::Working { surplus_monthly, .. } => surplus_monthly >= 0.0,
            Outcome::Retired { runs_out_age, .. } => runs_out_age.is_none(),
        }
    }
}

/// How the wealth develops year by year; for working life or retirement, whichever
/// the plan is in.
#[derive(Clone, Debug, PartialEq)]
pub enum Course {
    Working(Projection),
    Retired(Drawdown),
}

/// The plan with the assumptions of a scenario, apart from the crash.
fn plan_under(plan: &FinancialPlan, scenario: Scenario) -> FinancialPlan {
    let mut plan = plan.clone();
    let account_return = emergency_fund_return(&plan.assets);
    for asset in &mut plan.assets {
        // Chosen first: the estimate depends on the return.
        asset.risk = Some(asset.risk());
        asset.expected_return = scenario.expected_return(asset, account_return);
    }
    if scenario == Scenario::HigherInflation {
        plan.assumptions.inflation += HIGHER_INFLATION;
    }
    plan
}

/// The free assets that are one account when nothing is invested. It is shown under the id of
/// the first one, so it keeps a colour and never meets the id of another asset.
///
/// Only what is shown is put together: calculated one by one, contributions keep their day of
/// the month, and at the same return the sum is the same.
struct SavingsAccount {
    id: String,
    others: Vec<String>,
}

impl SavingsAccount {
    fn of(plan: &FinancialPlan, case: Scenario) -> Option<Self> {
        if case != Scenario::SavingOnly {
            return None;
        }
        let mut free = plan.assets.iter().filter(|a| a.category == AssetCategory::Free).map(|a| a.id.clone());
        Some(Self { id: free.next()?, others: free.collect() })
    }

    fn put_together(&self, amounts: &mut Amounts) {
        let moved: f64 = self.others.iter().filter_map(|id| amounts.shift_remove(id)).sum();
        if let Some(amount) = amounts.get_mut(&self.id) {
            *amount += moved;
        }
    }
}

/// The assets as they are in one of [`Scenario::CASES`], with its returns: those of the plan,
/// or without investing a single account in place of the free ones.
pub fn case_assets(plan: &FinancialPlan, case: Scenario) -> Vec<Asset> {
    let mut assets = plan_under(plan, case).assets;
    if let Some(account) = SavingsAccount::of(plan, case) {
        let moved: Vec<Asset> = assets.extract_if(.., |a| account.others.contains(&a.id)).collect();
        if let Some(asset) = assets.iter_mut().find(|a| a.id == account.id) {
            asset.name = savings_account_name().to_owned();
            asset.balance += moved.iter().map(|a| a.balance).sum::<f64>();
            asset.monthly_contribution += moved.iter().map(|a| a.monthly_contribution).sum::<f64>();
            asset.contribution_day = None;
            asset.unit_price = None;
            asset.risk = Some(Risk::Account);
        }
    }
    assets
}

/// A loss in working life in a year of choice. After a crash broad investments are back where
/// they were after [`RECOVERY_YEARS`]; single stocks and crypto are not: nobody can count on that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shock {
    /// [`Scenario::Crash`] or [`Scenario::CryptoWorthless`].
    pub scenario: Scenario,
    /// How the returns turn out otherwise, one of [`Scenario::EVENT_CASES`].
    pub case: Scenario,
    pub year: i32,
}

impl Shock {
    /// The factor on the balance of an asset in a year that is not as expected.
    fn growth(self, asset: &Asset, year: i32) -> Option<f64> {
        let left = 1.0 - self.scenario.loss(asset)?;
        let expected = 1.0 + asset.expected_return;
        match year - self.year {
            ..0 => None,
            0 => Some(left),
            // What would have gone into crypto goes into a world ETF from then on.
            _ if self.scenario == Scenario::CryptoWorthless => Some(1.0 + self.case.world_etf_return()),
            1..=RECOVERY_YEARS if matches!(asset.risk(), Risk::Mixed | Risk::Stocks) => {
                Some((1.0 / left).powf(1.0 / f64::from(RECOVERY_YEARS)).max(expected))
            }
            _ => None,
        }
    }
}

/// Moments to compare a shock at: next year, halfway, five years before the last year
/// before retirement, and that year. Fewer if they coincide.
pub fn shock_years(plan: &FinancialPlan) -> Vec<i32> {
    let (first, last) = (plan.assumptions.current_year() + 1, plan.assumptions.retirement_year() - 1);
    let mut years: Vec<i32> = [first, i32::midpoint(first, last), last - 5, last]
        .into_iter()
        .filter(|y| (first..=last).contains(y))
        .collect();
    years.sort_unstable();
    years.dedup();
    years
}

/// How a (validated) plan of working life ends with a shock.
pub fn run_shock(plan: &FinancialPlan, shock: Shock, as_of: CalendarDate) -> Outcome {
    let plan = plan_under(&plan_under(plan, shock.case), shock.scenario);
    let projection = project_wealth_with(&plan, as_of, &|asset, year| shock.growth(asset, year));
    working_outcome(&plan, &projection)
}

fn working_outcome(plan: &FinancialPlan, projection: &Projection) -> Outcome {
    let pension = summarize_plan(plan, projection).pension;
    Outcome::Working { coverage: pension.coverage, surplus_monthly: pension.surplus_monthly }
}

fn course_of(plan: &FinancialPlan, scenario: Scenario, as_of: CalendarDate) -> Course {
    let loss = |asset: &Asset| scenario.loss(asset);
    match draw_down_with(plan, as_of, &loss) {
        Some(drawdown) => Course::Retired(drawdown),
        None => {
            // The worst moment: the most money is invested and no time is left to recover.
            let shock = Shock { scenario, case: Scenario::Base, year: plan.assumptions.retirement_year() - 1 };
            Course::Working(project_wealth_with(plan, as_of, &|asset, year| shock.growth(asset, year)))
        }
    }
}

/// The years of a (validated) plan under a scenario, with the assets of [`case_assets`].
pub fn scenario_course(plan: &FinancialPlan, scenario: Scenario, as_of: CalendarDate) -> Course {
    let mut course = course_of(&plan_under(plan, scenario), scenario, as_of);
    if let Some(account) = SavingsAccount::of(plan, scenario) {
        match &mut course {
            Course::Working(projection) => {
                for row in &mut projection.rows {
                    account.put_together(&mut row.balances);
                    account.put_together(&mut row.value_at_retirement);
                }
            }
            Course::Retired(drawdown) => {
                drawdown.rows.iter_mut().for_each(|row| account.put_together(&mut row.balances));
            }
        }
    }
    course
}

/// The key figures of a (validated) plan of working life in one of [`Scenario::CASES`], with
/// the assets of [`case_assets`].
pub fn case_summary(plan: &FinancialPlan, case: Scenario, as_of: CalendarDate) -> PlanSummary {
    let account = SavingsAccount::of(plan, case);
    let plan = plan_under(plan, case);
    let mut summary = summarize_plan(&plan, &project_wealth_with(&plan, as_of, &|_, _| None));
    if let Some(account) = account {
        let moved: Vec<_> = summary.assets.extract_if(.., |a| account.others.contains(&a.asset_id)).collect();
        if let Some(asset) = summary.assets.iter_mut().find(|a| a.asset_id == account.id) {
            asset.name = savings_account_name().to_owned();
            asset.unit_price_at_retirement = None;
            for other in moved {
                asset.current_balance += other.current_balance;
                asset.year_end_estimate += other.year_end_estimate;
                asset.value_at_retirement += other.value_at_retirement;
                asset.annual_contribution += other.annual_contribution;
                asset.share_of_contributions += other.share_of_contributions;
                asset.share_of_current_wealth += other.share_of_current_wealth;
                asset.share_at_retirement += other.share_at_retirement;
            }
        }
    }
    summary
}

/// How a (validated) plan ends under a scenario.
pub fn run_scenario(plan: &FinancialPlan, scenario: Scenario, as_of: CalendarDate) -> Outcome {
    let plan = plan_under(plan, scenario);
    match course_of(&plan, scenario, as_of) {
        Course::Retired(d) => Outcome::from(&d),
        Course::Working(projection) => working_outcome(&plan, &projection),
    }
}

/// How a (validated) plan ends if a single thing goes wrong at the worst moment while the
/// returns otherwise turn out as in `case`.
pub fn run_event(plan: &FinancialPlan, case: Scenario, event: Scenario, as_of: CalendarDate) -> Outcome {
    run_scenario(&plan_under(plan, case), event, as_of)
}

/// How likely the money lasts in a (validated) plan with a single event, as in [`run_event`] or,
/// in working life, [`run_shock`]; `event` is None for the case without one. `year` is when a
/// loss comes in working life; in retirement it comes next year.
pub fn chance_of_event(
    plan: &FinancialPlan,
    case: Scenario,
    event: Option<Scenario>,
    year: i32,
    as_of: CalendarDate,
) -> Option<Likelihood> {
    let plan = plan_under(plan, case);
    let Some(scenario) = event else { return likelihood_with(&plan, as_of, &|_, _| None) };
    let plan = plan_under(&plan, scenario);
    if plan.assumptions.is_retired() {
        let next = plan.assumptions.current_year() + 1;
        let loss = |asset: &Asset, year: i32| if year == next { Some(1.0 - scenario.loss(asset)?) } else { None };
        return likelihood_with(&plan, as_of, &loss);
    }
    let shock = Shock { scenario, case, year };
    likelihood_with(&plan, as_of, &|asset, year| shock.growth(asset, year))
}

/// Moving a part of what fluctuates to safety step by step before retirement: the same
/// step every year, so that `share` of it is safe in the last year.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    pub share: f64,
    /// Over how many years, the last one being the last before retirement.
    pub years: i32,
}

impl Shift {
    /// The share that is safe during `year`.
    fn safe_share(self, year: i32, last_year: i32) -> f64 {
        let steps = self.years - (last_year - year);
        self.share * (f64::from(steps) / f64::from(self.years.max(1))).clamp(0.0, 1.0)
    }
}

/// What moving to safety does to the end of working life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShiftOutcome {
    /// Everything goes as expected.
    pub usual: Outcome,
    /// A crash in the last year before retirement.
    pub crash: Outcome,
}

/// The periods to choose from for [`Shift::years`]: five or ten years, or what is left until
/// retirement if that is less. Empty in retirement, without a full year before it, and
/// without anything that fluctuates.
pub fn shift_periods(plan: &FinancialPlan) -> Vec<i32> {
    let a = &plan.assumptions;
    let left = a.retirement_year() - 1 - a.current_year();
    let fluctuates = |x: &Asset| x.risk() != Risk::Account && (x.balance > 0.0 || x.monthly_contribution > 0.0);
    if a.is_retired() || left < 1 || !plan.assets.iter().any(fluctuates) {
        return Vec::new();
    }
    let mut periods = [5, 10].map(|years: i32| years.min(left)).to_vec();
    periods.dedup();
    periods
}

/// How a (validated) plan of working life ends when a part is moved to safety before
/// retirement, with and without a crash in the last year.
pub fn run_shift(plan: &FinancialPlan, shift: Shift, as_of: CalendarDate) -> ShiftOutcome {
    let plan = plan_under(plan, Scenario::Base);
    let last_year = plan.assumptions.retirement_year() - 1;
    let end = |crash: bool| {
        let growth = |asset: &Asset, year: i32| {
            if asset.risk() == Risk::Account || year == plan.assumptions.current_year() {
                return None;
            }
            let exposed = if crash && year == last_year { -asset.risk().crash_loss() } else { asset.expected_return };
            let safe = shift.safe_share(year, last_year);
            Some(1.0 + safe * SAFE_RETURN + (1.0 - safe) * exposed)
        };
        working_outcome(&plan, &project_wealth_with(&plan, as_of, &growth))
    };
    ShiftOutcome { usual: end(false), crash: end(true) }
}
