//! The yearly tax on wealth, if the plan is to pay it out of the wealth.
//!
//! - The amounts are cantonal and municipal tax of 2026 in the capital of each canton, for a
//!   single person without children and without church tax, from the calculator of the Federal
//!   Tax Administration (swisstaxcalculator.estv.admin.ch, operation
//!   `API_calculateManySimpleTaxes` with `TaxGroupID` 88 for all cantonal capitals). The
//!   deductions are part of them. Between two amounts the tax is interpolated; checked against
//!   the calculator, that is off by less than 0.1 % of the wealth. New rates replace the table.
//! - The pillar 3a is free of it until it is drawn. Debts and other property are not in the plan.
//! - It is paid out of what is freely invested, and out of cash only if there is nothing else.
//! - Only until retirement: what someone lives on in retirement includes the taxes already.
//! - The brackets follow the prices, as for [`crate::capital_tax`].

use crate::capital_tax::Canton;
use crate::math::{growth_factor, safe_divide, sum};
use crate::plan::{AssetCategory, FinancialPlan};
use crate::projection::{Projection, RowKind};

/// The wealth the amounts in [`TAXES`] belong to.
const WEALTH: [f64; 15] = [
    50_000.0,
    75_000.0,
    100_000.0,
    150_000.0,
    200_000.0,
    300_000.0,
    400_000.0,
    500_000.0,
    750_000.0,
    1_000_000.0,
    1_500_000.0,
    2_000_000.0,
    3_000_000.0,
    5_000_000.0,
    10_000_000.0,
];

/// The tax on each of the amounts in [`WEALTH`], by canton.
#[rustfmt::skip]
const TAXES: [(&str, [f64; WEALTH.len()]); 26] = [
    ("AG", [0.0, 0.0, 0.0, 27.0, 97.0, 274.0, 496.0, 754.0, 1527.0, 2323.0, 3915.0, 5507.0, 8691.0, 15059.0, 30979.0]),
    ("AR", [0.0, 0.0, 92.0, 278.0, 462.0, 832.0, 1231.0, 1637.0, 2655.0, 3673.0, 5707.0, 7743.0, 11813.0, 19953.0, 40303.0]),
    ("AI", [0.0, 57.0, 114.0, 228.0, 342.0, 570.0, 798.0, 1026.0, 1596.0, 2166.0, 3306.0, 4446.0, 6726.0, 11286.0, 22686.0]),
    ("BL", [0.0, 0.0, 18.0, 109.0, 200.0, 559.0, 1038.0, 1556.0, 2917.0, 4278.0, 7001.0, 9723.0, 15168.0, 26058.0, 53283.0]),
    ("BS", [0.0, 0.0, 28.0, 84.0, 282.0, 760.0, 1210.0, 2262.0, 3888.0, 5758.0, 9708.0, 13658.0, 21558.0, 37358.0, 76858.0]),
    ("BE", [0.0, 0.0, 147.0, 305.0, 463.0, 817.0, 1178.0, 1596.0, 2724.0, 4027.0, 6799.0, 9734.0, 15604.0, 27630.0, 56437.0]),
    ("FR", [0.0, 18.0, 54.0, 225.0, 452.0, 918.0, 1368.0, 1926.0, 3357.0, 4932.0, 7830.0, 10440.0, 15660.0, 26100.0, 52200.0]),
    ("GE", [0.0, 0.0, 35.0, 179.0, 324.0, 699.0, 1142.0, 1638.0, 3019.0, 4546.0, 7999.0, 11943.0, 20329.0, 37360.0, 80246.0]),
    ("GL", [0.0, 0.0, 79.0, 261.0, 442.0, 804.0, 1166.0, 1528.0, 2434.0, 3338.0, 5149.0, 6959.0, 10580.0, 17822.0, 35927.0]),
    ("GR", [0.0, 10.0, 51.0, 133.0, 237.0, 501.0, 800.0, 1133.0, 2084.0, 2849.0, 4379.0, 5909.0, 8969.0, 15089.0, 30389.0]),
    ("JU", [0.0, 0.0, 168.0, 298.0, 476.0, 832.0, 1188.0, 1566.0, 2694.0, 3914.0, 6527.0, 9275.0, 14975.0, 26375.0, 54875.0]),
    ("LU", [0.0, 26.0, 80.0, 190.0, 298.0, 516.0, 732.0, 950.0, 1494.0, 2038.0, 3126.0, 4212.0, 6388.0, 10738.0, 21612.0]),
    ("NE", [0.0, 142.0, 284.0, 567.0, 851.0, 1607.0, 2457.0, 3402.0, 5103.0, 6804.0, 10206.0, 13608.0, 20412.0, 34020.0, 68040.0]),
    ("NW", [19.0, 50.0, 80.0, 143.0, 205.0, 329.0, 452.0, 576.0, 887.0, 1197.0, 1817.0, 2436.0, 3677.0, 6157.0, 12356.0]),
    ("OW", [35.0, 72.0, 107.0, 178.0, 249.0, 391.0, 534.0, 676.0, 1031.0, 1387.0, 2098.0, 2809.0, 4231.0, 7075.0, 14185.0]),
    ("SH", [0.0, 36.0, 71.0, 143.0, 215.0, 358.0, 500.0, 803.0, 1558.0, 2647.0, 4992.0, 7132.0, 10789.0, 18103.0, 36388.0]),
    ("SZ", [0.0, 0.0, 0.0, 43.0, 129.0, 300.0, 471.0, 642.0, 1069.0, 1497.0, 2352.0, 3207.0, 4917.0, 8337.0, 16887.0]),
    ("SO", [0.0, 25.0, 65.0, 168.0, 297.0, 519.0, 735.0, 951.0, 1491.0, 2031.0, 3491.0, 5003.0, 8229.0, 13872.0, 27912.0]),
    ("SG", [0.0, 0.0, 104.0, 310.0, 516.0, 930.0, 1342.0, 1756.0, 2789.0, 3821.0, 5887.0, 7952.0, 12083.0, 20345.0, 41000.0]),
    ("TI", [0.0, 0.0, 0.0, 0.0, 386.0, 791.0, 1274.0, 1756.0, 3011.0, 4458.0, 7238.0, 9650.0, 14475.0, 24125.0, 48250.0]),
    ("TG", [0.0, 0.0, 0.0, 138.0, 276.0, 552.0, 829.0, 1105.0, 1794.0, 2485.0, 3866.0, 5246.0, 8007.0, 13529.0, 27334.0]),
    ("UR", [0.0, 0.0, 0.0, 86.0, 183.0, 378.0, 573.0, 768.0, 1256.0, 1743.0, 2718.0, 3693.0, 5643.0, 9543.0, 19293.0]),
    ("VD", [0.0, 110.0, 175.0, 372.0, 609.0, 1174.0, 1815.0, 2552.0, 4412.0, 6391.0, 10349.0, 14307.0, 22222.0, 38053.0, 77632.0]),
    ("VS", [11.0, 82.0, 197.0, 419.0, 619.0, 1071.0, 1566.0, 2102.0, 3524.0, 5014.0, 8402.0, 12317.0, 18617.0, 31217.0, 62717.0]),
    ("ZG", [0.0, 0.0, 0.0, 0.0, 0.0, 53.0, 108.0, 187.0, 484.0, 917.0, 2022.0, 3127.0, 5337.0, 9757.0, 20807.0]),
    ("ZH", [0.0, 0.0, 20.0, 74.0, 128.0, 234.0, 425.0, 639.0, 1199.0, 2002.0, 3746.0, 5886.0, 10872.0, 23387.0, 55487.0]),
];

/// The amounts of a canton; without one the average of all.
fn taxes(canton: Option<&Canton>) -> [f64; WEALTH.len()] {
    match canton.and_then(|c| TAXES.iter().find(|(key, _)| *key == c.key)) {
        Some((_, taxes)) => *taxes,
        None => std::array::from_fn(|i| sum(TAXES.iter().map(|(_, taxes)| taxes[i])) / TAXES.len() as f64),
    }
}

fn interpolated(taxes: &[f64; WEALTH.len()], wealth: f64) -> f64 {
    if wealth <= 0.0 {
        return 0.0;
    }
    let upper = WEALTH.iter().position(|w| wealth <= *w).unwrap_or(WEALTH.len() - 1);
    let (from, tax_from) = if upper == 0 { (0.0, 0.0) } else { (WEALTH[upper - 1], taxes[upper - 1]) };
    tax_from + (wealth - from) * (taxes[upper] - tax_from) / (WEALTH[upper] - from)
}

/// The tax of a year on `wealth` (without the pillar 3a), in today's money.
pub fn wealth_tax(wealth: f64, canton: Option<&Canton>) -> f64 {
    interpolated(&taxes(canton), wealth)
}

/// The tax on the balances of today; None if the plan does not pay it out of the wealth.
pub fn wealth_tax_today(plan: &FinancialPlan) -> Option<f64> {
    let taxed = plan.assets.iter().filter(|x| x.category != AssetCategory::Pillar3a);
    plan.assumptions.pays_wealth_tax().then(|| wealth_tax(sum(taxed.map(|x| x.balance)), plan.assumptions.canton()))
}

/// The tax on wealth of a year up to retirement, in the francs of that year.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WealthTaxYear {
    pub year: i32,
    pub tax: f64,
    /// In today's money.
    pub tax_real: f64,
    /// What it is paid on: all but the pillar 3a.
    pub taxed: f64,
}

/// The tax on the wealth at the end of every year from the current one until retirement, whether
/// it is paid out of the wealth or out of the salary.
pub fn yearly_wealth_tax(plan: &FinancialPlan, projection: &Projection) -> Vec<WealthTaxYear> {
    let a = &plan.assumptions;
    let taxes = taxes(a.canton());
    let pillar3a = || plan.assets.iter().filter(|x| x.category == AssetCategory::Pillar3a);
    let rows = projection.rows.iter().filter(|row| row.kind != RowKind::Actual);
    rows.map(|row| {
        // What was deducted already was taxed, too.
        let taxed = row.total + row.wealth_tax - sum(pillar3a().filter_map(|x| row.balances.get(&x.id).copied()));
        let prices = growth_factor(a.inflation, f64::from(row.year - a.current_year()));
        let tax_real = interpolated(&taxes, taxed / prices);
        WealthTaxYear { year: row.year, tax: tax_real * prices, tax_real, taxed }
    })
    .collect()
}

/// The tax of a plan that pays it out of the wealth, for going through many years.
pub(crate) struct YearlyTax {
    taxes: [f64; WEALTH.len()],
    categories: Vec<AssetCategory>,
    inflation: f64,
}

impl YearlyTax {
    /// None if the plan does not pay it out of the wealth.
    pub(crate) fn of(plan: &FinancialPlan) -> Option<Self> {
        let a = &plan.assumptions;
        a.pays_wealth_tax().then(|| Self {
            taxes: taxes(a.canton()),
            categories: plan.assets.iter().map(|x| x.category).collect(),
            inflation: a.inflation,
        })
    }

    /// The tax on the balances (in the order of the assets) at the end of the year `years` from
    /// now: the amount, the category that pays it, and the share of its balances that is left.
    pub(crate) fn on(&self, balances: impl Iterator<Item = f64> + Clone, years: i32) -> (f64, AssetCategory, f64) {
        let all = |category: AssetCategory| {
            sum(balances.clone().zip(&self.categories).filter(|(_, c)| **c == category).map(|(b, _)| b))
        };
        let (free, cash) = (all(AssetCategory::Free), all(AssetCategory::Cash));
        let prices = growth_factor(self.inflation, f64::from(years));
        let tax = interpolated(&self.taxes, (free + cash) / prices) * prices;
        let (payer, available) = if free > 0.0 { (AssetCategory::Free, free) } else { (AssetCategory::Cash, cash) };
        if available <= 0.0 {
            return (0.0, payer, 1.0);
        }
        let tax = tax.min(available);
        (tax, payer, 1.0 - tax / available)
    }

    /// Takes the tax out of the balances.
    pub(crate) fn take(&self, balances: &mut [f64], years: i32) {
        let (_, payer, left) = self.on(balances.iter().copied(), years);
        balances.iter_mut().zip(&self.categories).filter(|(_, c)| **c == payer).for_each(|(b, _)| *b *= left);
    }

    /// The share of `more` that is taxed away in a year if it comes on top of `wealth`, both in
    /// the money of `years` from now.
    pub(crate) fn share_of_more(&self, wealth: f64, more: f64, years: i32) -> f64 {
        let prices = growth_factor(self.inflation, f64::from(years));
        let tax = |wealth: f64| interpolated(&self.taxes, wealth / prices) * prices;
        safe_divide(tax(wealth + more) - tax(wealth), more)
    }
}
