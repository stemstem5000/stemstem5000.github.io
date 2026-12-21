//! Amounts the Bundesrat sets, usually every two years: the pillar 3a maximum and
//! the AHV pensions. New ones are added at the end of [`YEARLY_LIMITS`].

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YearlyLimits {
    /// First year they apply to.
    pub from_year: i32,
    /// Most an employee with a Pensionskasse may pay into the pillar 3a per year.
    pub pillar3a_max: f64,
    /// Lowest full single AHV pension per month.
    pub ahv_min_monthly: f64,
}

impl YearlyLimits {
    /// Highest full single AHV pension per month: by law twice the lowest.
    pub fn ahv_max_monthly(&self) -> f64 {
        2.0 * self.ahv_min_monthly
    }

    /// Most a self-employed person without a Pensionskasse may pay into the pillar 3a per
    /// year: 20 % of the net income, at most 40 % of 72 lowest AHV pensions.
    /// Without an income only the upper limit is known.
    pub fn pillar3a_max_without_pension_fund(&self, yearly_net_income: f64) -> f64 {
        let highest = (0.4 * 72.0 * self.ahv_min_monthly).round();
        if yearly_net_income > 0.0 { highest.min(0.2 * yearly_net_income) } else { highest }
    }

    /// Most that may be paid into the pillar 3a per year, by whether there is a Pensionskasse.
    pub fn pillar3a_max_for(&self, without_pension_fund: bool, yearly_net_income: f64) -> f64 {
        if without_pension_fund { self.pillar3a_max_without_pension_fund(yearly_net_income) } else { self.pillar3a_max }
    }
}

/// Oldest first.
pub const YEARLY_LIMITS: [YearlyLimits; 2] = [
    YearlyLimits { from_year: 2025, pillar3a_max: 7258.0, ahv_min_monthly: 1260.0 },
    YearlyLimits { from_year: 2027, pillar3a_max: 7373.0, ahv_min_monthly: 1280.0 },
];

/// The amounts for `year`; beyond the known years the nearest known ones.
pub fn limits_of(year: i32) -> YearlyLimits {
    YEARLY_LIMITS.into_iter().rev().find(|l| l.from_year <= year).unwrap_or(YEARLY_LIMITS[0])
}
