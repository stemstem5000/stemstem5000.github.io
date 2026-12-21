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
