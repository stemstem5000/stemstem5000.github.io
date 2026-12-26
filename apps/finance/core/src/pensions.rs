//! Pensions from AHV and Pensionskasse (PK): the figures the user entered, or an
//! estimate from the salary where they are missing.
//!
//! All amounts are per month. The calculation compares them in today's money.
//!
//! - AHV: in today's money, like the Rentenvorausberechnung of the Ausgleichskasse,
//!   because the AHV adjusts its pensions to prices and wages. The estimate uses the
//!   pension formula of the AHV with the values of the plan's year, applied to today's salary
//!   as if it had been earned over a full career. From December 2026 the AHV pays a
//!   13th pension once a year, so a year has 13 AHV pensions.
//! - PK: the PK-Ausweis states the expected pension in francs of the year of
//!   retirement (nominal), mostly assuming today's salary until then. An entered
//!   amount is converted to today's money with the inflation until retirement. The
//!   estimate, a share of today's salary, stands for such a PK-Ausweis figure and is
//!   converted the same way.
//!
//! Who retires before 65 gets the AHV pension from 65 on, not cut; the wealth pays for the
//! years until then (see [`crate::bridge`]). The estimate of the PK pension is lower by a
//! flat share for every year before 65: contributions and interest are missing, and the
//! conversion rate is lower. An entered PK pension is taken as it is.
//!
//! Both estimates start from a full career at today's salary. Unless the plan states a full
//! career (`full_career`), they are lowered by a flat share, to be on the safe side: most
//! careers have some gaps or a lower salary early on.

use crate::math::growth_factor;
use crate::plan::{AHV_AGE, Assumptions};
use crate::yearly_limits::limits_of;

/// AHV pensions per year, with the 13th AHV pension (from December 2026).
pub const AHV_PAYMENTS_PER_YEAR: f64 = 13.0;
/// PK pensions per year.
pub const PENSION_FUND_PAYMENTS_PER_YEAR: f64 = 12.0;
/// Estimated PK pension as share of today's net salary (per month, averaged over the year),
/// in francs of the year of retirement like the PK-Ausweis.
pub const ESTIMATED_PENSION_FUND_SHARE: f64 = 0.25;
/// Share of the full-career estimates that is counted by default: it assumes gaps or a lower
/// salary until recently. A rule of thumb: 4 of 44 AHV years missing and 70 % of today's salary up
/// to age 40 cost about 14 %.
pub const ESTIMATE_SHARE: f64 = 0.85;

/// What each year of retirement before 65 leaves of the estimated PK pension. Banks and
/// Pensionskassen name a cut of 5 to 7 % per year as a rule of thumb.
pub const PENSION_FUND_PER_EARLY_YEAR: f64 = 0.94;

/// Factor for the estimated pensions: in full only with a full career.
pub fn estimate_share(full_career: bool) -> f64 {
    if full_career { 1.0 } else { ESTIMATE_SHARE }
}
/// Net salary as share of the gross salary (AHV/IV/EO, ALV, PK and other deductions).
const NET_SHARE_OF_GROSS: f64 = 0.87;

/// The net salary per month averaged over the year, e.g. with a 13th month's salary.
pub fn average_monthly_salary(a: &Assumptions) -> f64 {
    a.monthly_net_salary * a.salary_payments_per_year / 12.0
}

/// The AHV pension per month for an average yearly income (gross), by the AHV formula of `year`:
/// up to 36 minimum pensions of income 74 % of the minimum plus 13/600 of the income,
/// above that 104 % of the minimum plus 8/600, between the minimum and the maximum pension.
pub fn ahv_pension_for_income(yearly_income: f64, year: i32) -> f64 {
    let limits = limits_of(year);
    let min = limits.ahv_min_monthly;
    let pension = if yearly_income <= 36.0 * min {
        0.74 * min + 13.0 / 600.0 * yearly_income
    } else {
        1.04 * min + 8.0 / 600.0 * yearly_income
    };
    pension.clamp(min, limits.ahv_max_monthly())
}

/// AHV pension estimated from today's net salary.
pub fn estimated_ahv_monthly(a: &Assumptions) -> f64 {
    ahv_pension_for_net_salary(a.monthly_net_salary, a.salary_payments_per_year, a.current_year())
        * estimate_share(a.full_career)
}

/// AHV pension estimated from a net salary per month, paid `payments` times a year.
pub fn ahv_pension_for_net_salary(monthly_net_salary: f64, payments: f64, year: i32) -> f64 {
    let yearly_gross = (monthly_net_salary * payments / NET_SHARE_OF_GROSS).max(0.0);
    ahv_pension_for_income(if yearly_gross.is_finite() { yearly_gross } else { 0.0 }, year)
}

/// PK pension estimated from today's net salary, in francs of the year of retirement
/// like the PK-Ausweis. Nothing for the self-employed without a Pensionskasse.
pub fn estimated_pension_fund_monthly(a: &Assumptions) -> f64 {
    if a.without_pension_fund {
        return 0.0;
    }
    let early_years = a.retirement_age().map_or(0, |age| (AHV_AGE - age).clamp(0, AHV_AGE));
    pension_fund_for_net_salary(a.monthly_net_salary, a.salary_payments_per_year)
        * estimate_share(a.full_career)
        * PENSION_FUND_PER_EARLY_YEAR.powi(early_years)
}

/// PK pension estimated from a net salary per month, paid `payments` times a year.
pub fn pension_fund_for_net_salary(monthly_net_salary: f64, payments: f64) -> f64 {
    let estimate = monthly_net_salary * payments / 12.0 * ESTIMATED_PENSION_FUND_SHARE;
    if estimate.is_finite() { estimate.max(0.0) } else { 0.0 }
}

/// Factor by which prices rise until the PK pays, mostly the year of retirement.
fn inflation_until_pension_fund(a: &Assumptions) -> f64 {
    let years = f64::from((a.pension_fund_start_year() - a.current_year()).max(0));
    let factor = growth_factor(a.inflation, years);
    if factor.is_finite() && factor > 0.0 { factor } else { 1.0 }
}

/// The pensions the calculation uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Pensions {
    /// AHV pension per month (one of 13 a year).
    pub ahv_monthly: f64,
    pub ahv_estimated: bool,
    /// PK pension per month (one of 12 a year), in today's money.
    pub pension_fund_monthly: f64,
    /// The same PK pension in francs of the year of retirement, as on the PK-Ausweis.
    pub pension_fund_at_retirement: f64,
    pub pension_fund_estimated: bool,
    /// The first year it is paid.
    pub pension_fund_from: i32,
}

impl Pensions {
    pub fn of(a: &Assumptions) -> Self {
        let inflation = inflation_until_pension_fund(a);
        let pension_fund_at_retirement = a.pension_fund_monthly.unwrap_or_else(|| estimated_pension_fund_monthly(a));
        Pensions {
            ahv_monthly: a.ahv_monthly.unwrap_or_else(|| estimated_ahv_monthly(a)),
            ahv_estimated: a.ahv_monthly.is_none(),
            pension_fund_monthly: pension_fund_at_retirement / inflation,
            pension_fund_at_retirement,
            pension_fund_estimated: a.pension_fund_monthly.is_none(),
            pension_fund_from: a.pension_fund_start_year(),
        }
    }

    /// Both pensions in a year.
    pub fn yearly(&self) -> f64 {
        self.ahv_monthly * AHV_PAYMENTS_PER_YEAR + self.pension_fund_monthly * PENSION_FUND_PAYMENTS_PER_YEAR
    }

    /// Both pensions per month, averaged over the year (the 13th AHV pension spread out).
    pub fn average_monthly(&self) -> f64 {
        self.yearly() / 12.0
    }

    pub fn any_estimated(&self) -> bool {
        self.ahv_estimated || self.pension_fund_estimated
    }
}
