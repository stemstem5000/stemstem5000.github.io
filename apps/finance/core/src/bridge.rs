//! Retirement before 65: the years until the AHV pays, and before 58 those until the money of
//! the Pensionskasse is available, are paid for from the wealth.
//!
//! The aim is to be able to live on the same amount in all years. So the pensions that are
//! still missing are set aside from the wealth at retirement, in today's money and without
//! any return (cautious); the withdrawal rate applies to the rest. If the wealth is not even
//! enough for that, it is spread over the years until 65, and those decide what one can live on.

use crate::math::{safe_divide, sum};
use crate::pensions::{AHV_PAYMENTS_PER_YEAR, Pensions};
use crate::plan::Assumptions;

#[derive(Clone, Debug, PartialEq)]
pub struct Bridge {
    /// The first year with all pensions.
    pub until_year: i32,
    pub years: i32,
    /// Taken from the wealth for the missing pensions, in today's money.
    pub capital: f64,
    /// Whether the wealth is enough for it.
    pub is_enough: bool,
}

/// What one can live on per month, from pensions and wealth.
pub(crate) struct Income<'a> {
    /// The pensions per month in each year before all of them are paid; never falling.
    before: Vec<f64>,
    /// All pensions per month.
    full: f64,
    a: &'a Assumptions,
}

impl<'a> Income<'a> {
    pub(crate) fn new(a: &'a Assumptions, pensions: &Pensions) -> Self {
        let first = a.retirement_year();
        let ahv = pensions.ahv_monthly * AHV_PAYMENTS_PER_YEAR / 12.0;
        let paid = |year: i32| {
            let pension_fund = if year >= a.pension_fund_start_year() { pensions.pension_fund_monthly } else { 0.0 };
            pension_fund + if a.ahv_start_year().is_none_or(|start| year >= start) { ahv } else { 0.0 }
        };
        let complete = a.ahv_start_year().unwrap_or(first).max(a.pension_fund_start_year());
        Self { before: (first..complete).map(paid).collect(), full: pensions.average_monthly(), a }
    }

    /// The wealth needed to live on `monthly` from retirement on.
    pub(crate) fn capital_for(&self, monthly: f64) -> f64 {
        let until_all = 12.0 * sum(self.before.iter().map(|paid| (monthly.min(self.full) - paid).max(0.0)));
        until_all + self.lasting_capital(monthly - self.full)
    }

    /// The wealth that pays `monthly` for good. The years before 65 are no exception: it
    /// comes on top of what replaces the pensions.
    fn lasting_capital(&self, monthly: f64) -> f64 {
        safe_divide(monthly.max(0.0) * 12.0, self.a.withdrawal_rate)
    }

    /// The bridge, if pensions are missing at first.
    pub(crate) fn bridge(&self, capital: f64) -> Option<Bridge> {
        let needed = self.capital_for(self.full);
        (needed > 0.0).then(|| Bridge {
            until_year: self.a.retirement_year() + self.before.len() as i32,
            years: self.before.len() as i32,
            capital: needed,
            is_enough: capital >= needed,
        })
    }

    /// What `capital` allows to live on per month.
    pub(crate) fn from_capital(&self, capital: f64) -> f64 {
        let needed = self.capital_for(self.full);
        if capital >= needed {
            return self.full + (capital - needed) * self.a.withdrawal_rate / 12.0;
        }
        // Filled up from the years with the lowest pensions: as many of them as get the same amount.
        let mut paid = 0.0;
        for (i, pension) in self.before.iter().enumerate() {
            paid += pension;
            let level = (capital / 12.0 + paid) / (i + 1) as f64;
            if self.before.get(i + 1).is_none_or(|next| level <= *next) {
                return level;
            }
        }
        self.full
    }
}
