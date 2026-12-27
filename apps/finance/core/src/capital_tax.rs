//! The tax on drawing the pillar 3a: once, apart from other income and at a lower rate.
//!
//! The amounts are federal, cantonal and municipal tax of 2026 in the capital of each canton, for
//! a single person of 65 without children and without church tax, from the calculator of the
//! Federal Tax Administration (swisstaxcalculator.estv.admin.ch, operation
//! `API_calculateManyCapitalTaxes` with `TaxGroupID` 88 for all cantonal capitals). Between two
//! amounts the tax is interpolated; checked against the calculator, that is off by at most half
//! a percent of the amount drawn. New rates replace the table.
//!
//! The brackets follow the prices, so the tax is worked out for amounts in today's money.

use crate::math::{safe_divide, sum};
use crate::plan::{AssetCategory, Assumptions, FinancialPlan};
use spaces_core::lang::tr;

/// The amounts drawn that [`Canton::taxes`] belong to.
const DRAWN: [f64; 16] = [
    10_000.0,
    25_000.0,
    50_000.0,
    75_000.0,
    100_000.0,
    150_000.0,
    200_000.0,
    250_000.0,
    300_000.0,
    400_000.0,
    500_000.0,
    750_000.0,
    1_000_000.0,
    1_500_000.0,
    2_000_000.0,
    3_000_000.0,
];

#[derive(Debug, PartialEq)]
pub struct Canton {
    /// As in the file, e.g. `ZH`.
    pub key: &'static str,
    /// In German; for the page see [`Canton::name`].
    name: &'static str,
    /// The tax on each of the amounts in [`DRAWN`].
    taxes: [f64; DRAWN.len()],
}

/// All cantons by name.
#[rustfmt::skip]
pub const CANTONS: [Canton; 26] = [
    Canton { key: "AG", name: "Aargau", taxes: [199.0, 513.0, 1504.0, 2947.0, 4679.0, 8512.0, 12734.0, 17188.0, 21642.0, 30692.0, 39899.0, 62916.0, 85233.0, 129568.0, 173903.0, 262573.0] },
    Canton { key: "AR", name: "Appenzell Ausserrhoden", taxes: [740.0, 1865.0, 3780.0, 5773.0, 7937.0, 12515.0, 17381.0, 22401.0, 27421.0, 37461.0, 49543.0, 80809.0, 111374.0, 172207.0, 233038.0, 354703.0] },
    Canton { key: "AI", name: "Appenzell Innerrhoden", taxes: [76.0, 357.0, 1190.0, 2142.0, 3311.0, 5880.0, 8661.0, 11501.0, 14341.0, 20021.0, 25701.0, 39901.0, 53400.0, 80100.0, 106800.0, 160200.0] },
    Canton { key: "BL", name: "Basel-Landschaft", taxes: [330.0, 840.0, 1730.0, 2698.0, 3837.0, 6365.0, 9181.0, 12151.0, 15121.0, 21061.0, 33601.0, 64951.0, 95600.0, 145875.0, 194500.0, 291750.0] },
    Canton { key: "BS", name: "Basel-Stadt", taxes: [300.0, 765.0, 1830.0, 3473.0, 5287.0, 10165.0, 15331.0, 20651.0, 25971.0, 36611.0, 47251.0, 73851.0, 99750.0, 151250.0, 202750.0, 305750.0] },
    Canton { key: "BE", name: "Bern", taxes: [293.0, 748.0, 1749.0, 3073.0, 4628.0, 8078.0, 12069.0, 16323.0, 20889.0, 30753.0, 41259.0, 68809.0, 96154.0, 151567.0, 208217.0, 321517.0] },
    Canton { key: "FR", name: "Freiburg", taxes: [0.0, 465.0, 980.0, 2023.0, 3237.0, 6815.0, 11581.0, 17401.0, 23221.0, 34861.0, 46501.0, 75601.0, 104000.0, 160500.0, 217000.0, 330000.0] },
    Canton { key: "GE", name: "Genf", taxes: [0.0, 186.0, 1263.0, 2569.0, 4125.0, 7570.0, 11447.0, 15551.0, 19687.0, 28250.0, 37051.0, 59304.0, 81069.0, 124301.0, 167534.0, 253998.0] },
    Canton { key: "GL", name: "Glarus", taxes: [483.0, 1222.0, 2494.0, 3844.0, 5365.0, 8657.0, 12237.0, 15971.0, 19705.0, 27173.0, 34641.0, 53311.0, 71280.0, 106920.0, 142560.0, 213840.0] },
    Canton { key: "GR", name: "Graubünden", taxes: [270.0, 690.0, 1430.0, 2248.0, 3237.0, 5465.0, 7981.0, 10651.0, 13321.0, 22261.0, 28501.0, 44101.0, 59000.0, 88500.0, 118000.0, 177000.0] },
    Canton { key: "JU", name: "Jura", taxes: [523.0, 1322.0, 2693.0, 4316.0, 6174.0, 10835.0, 16038.0, 21396.0, 26753.0, 37468.0, 48183.0, 74971.0, 101057.0, 152932.0, 204807.0, 308557.0] },
    Canton { key: "LU", name: "Luzern", taxes: [146.0, 377.0, 1066.0, 2225.0, 3553.0, 6461.0, 9657.0, 13007.0, 16357.0, 23057.0, 29757.0, 46507.0, 62556.0, 94356.0, 126156.0, 189756.0] },
    Canton { key: "NE", name: "Neuenburg", taxes: [473.0, 1196.0, 2443.0, 3767.0, 5676.0, 10110.0, 15009.0, 19562.0, 24040.0, 33101.0, 42276.0, 65249.0, 87519.0, 131763.0, 176008.0, 264496.0] },
    Canton { key: "NW", name: "Nidwalden", taxes: [249.0, 635.0, 1321.0, 2305.0, 3572.0, 6416.0, 9396.0, 12421.0, 15447.0, 21496.0, 27546.0, 42671.0, 57095.0, 85645.0, 114195.0, 171295.0] },
    Canton { key: "OW", name: "Obwalden", taxes: [512.0, 1295.0, 2640.0, 4062.0, 5656.0, 9094.0, 12819.0, 16699.0, 20579.0, 28338.0, 36097.0, 55495.0, 74192.0, 111288.0, 148384.0, 222576.0] },
    Canton { key: "SH", name: "Schaffhausen", taxes: [28.0, 285.0, 957.0, 1891.0, 3079.0, 5735.0, 8809.0, 11771.0, 14665.0, 20453.0, 26242.0, 40712.0, 54482.0, 81723.0, 108964.0, 163446.0] },
    Canton { key: "SZ", name: "Schwyz", taxes: [72.0, 193.0, 525.0, 1060.0, 1926.0, 4443.0, 7925.0, 12041.0, 16550.0, 24961.0, 31876.0, 49164.0, 65750.0, 98625.0, 131500.0, 197250.0] },
    Canton { key: "SO", name: "Solothurn", taxes: [0.0, 391.0, 1750.0, 3295.0, 5026.0, 9004.0, 13275.0, 17700.0, 22125.0, 30541.0, 38851.0, 59626.0, 79700.0, 119550.0, 159400.0, 239100.0] },
    Canton { key: "SG", name: "St. Gallen", taxes: [535.0, 1352.0, 2753.0, 4233.0, 5883.0, 9434.0, 13273.0, 17266.0, 21259.0, 29245.0, 37231.0, 57196.0, 76460.0, 114690.0, 152920.0, 229380.0] },
    Canton { key: "TI", name: "Tessin", taxes: [386.0, 980.0, 2010.0, 3118.0, 4397.0, 7205.0, 10301.0, 13551.0, 16801.0, 24708.0, 35342.0, 60526.0, 80900.0, 121350.0, 161800.0, 242700.0] },
    Canton { key: "TG", name: "Thurgau", taxes: [603.0, 1521.0, 3092.0, 4741.0, 6561.0, 10451.0, 14629.0, 18961.0, 23293.0, 31957.0, 40621.0, 62281.0, 83240.0, 124860.0, 166480.0, 249720.0] },
    Canton { key: "UR", name: "Uri", taxes: [371.0, 941.0, 1933.0, 3002.0, 4242.0, 6973.0, 9991.0, 13164.0, 16336.0, 22681.0, 29026.0, 44889.0, 60050.0, 90075.0, 120100.0, 180150.0] },
    Canton { key: "VD", name: "Waadt", taxes: [148.0, 627.0, 1671.0, 2950.0, 4589.0, 8402.0, 12710.0, 17361.0, 22190.0, 32068.0, 41947.0, 66643.0, 90638.0, 138331.0, 186023.0, 281408.0] },
    Canton { key: "VS", name: "Wallis", taxes: [420.0, 1065.0, 2180.0, 3373.0, 4737.0, 7715.0, 10991.0, 15335.0, 20145.0, 30915.0, 43921.0, 77101.0, 103000.0, 154500.0, 206000.0, 309000.0] },
    Canton { key: "ZG", name: "Zug", taxes: [130.0, 340.0, 860.0, 1600.0, 2734.0, 5445.0, 8171.0, 11253.0, 14653.0, 21453.0, 28253.0, 45253.0, 61552.0, 93852.0, 126152.0, 190752.0] },
    Canton { key: "ZH", name: "Zürich", taxes: [428.0, 1085.0, 2220.0, 3433.0, 4817.0, 7835.0, 11141.0, 14601.0, 18061.0, 24981.0, 35068.0, 69702.0, 109542.0, 202875.0, 310076.0, 545150.0] },
];

/// Over how many years the pillar 3a can be drawn, for the choice in the plan.
pub const PAYOUT_YEARS: std::ops::RangeInclusive<i32> = 1..=5;

impl Canton {
    /// Its name in the current language.
    pub fn name(&self) -> &'static str {
        let english = match self.key {
            "FR" => "Fribourg",
            "GE" => "Geneva",
            "LU" => "Lucerne",
            "NE" => "Neuchâtel",
            "TI" => "Ticino",
            "VD" => "Vaud",
            "VS" => "Valais",
            _ => self.name,
        };
        tr(self.name, english)
    }

    pub fn from_key(key: &str) -> Option<&'static Canton> {
        CANTONS.iter().find(|c| c.key == key)
    }

    /// The tax on `amount` drawn in one year.
    fn tax(&self, amount: f64) -> f64 {
        let last = DRAWN.len() - 1;
        let upper = DRAWN.iter().position(|drawn| amount <= *drawn).unwrap_or(last);
        let (from, tax_from) = if upper == 0 { (0.0, 0.0) } else { (DRAWN[upper - 1], self.taxes[upper - 1]) };
        let rate = (self.taxes[upper] - tax_from) / (DRAWN[upper] - from);
        tax_from + (amount - from) * rate
    }
}

/// The tax on `amount` drawn in equal parts over `years`; without a canton the average of all.
pub fn capital_tax(amount: f64, canton: Option<&Canton>, years: i32) -> f64 {
    if amount <= 0.0 {
        return 0.0;
    }
    let years = f64::from(years.max(1));
    let part = amount / years;
    let tax = match canton {
        Some(canton) => canton.tax(part),
        None => sum(CANTONS.iter().map(|c| c.tax(part))) / CANTONS.len() as f64,
    };
    tax * years
}

/// The tax on the pillar 3a of a plan, in today's money.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PayoutTax {
    pub capital: f64,
    pub tax: f64,
    /// Drawn over so many years.
    pub years: i32,
}

impl PayoutTax {
    /// None if there is nothing to draw.
    pub fn of(a: &Assumptions, capital: f64) -> Option<Self> {
        let years = a.pillar3a_payout_years();
        (capital > 0.0).then(|| Self { capital, tax: capital_tax(capital, a.canton(), years), years })
    }

    /// What drawing it over `years` would save.
    pub fn saved_over(&self, a: &Assumptions, years: i32) -> f64 {
        self.tax - capital_tax(self.capital, a.canton(), years)
    }

    /// The share of the capital that is left.
    pub fn share_left(&self) -> f64 {
        1.0 - safe_divide(self.tax, self.capital)
    }
}

/// The tax if the pillar 3a were drawn with the balances of today.
pub fn payout_tax_today(plan: &FinancialPlan) -> Option<PayoutTax> {
    let pillar3a = plan.assets.iter().filter(|x| x.category == AssetCategory::Pillar3a);
    PayoutTax::of(&plan.assumptions, sum(pillar3a.map(|x| x.balance)))
}
