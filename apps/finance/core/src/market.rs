//! What an investment can be chosen from instead of typing it: common ETFs, coins with their
//! price, and the plans of the pillar 3a.

use crate::math::safe_divide;
use crate::plan::{Asset, AssetCategory, FinancialPlan, Risk};
use spaces_core::ids::new_id;
use spaces_core::lang::tr;
use spaces_core::trf;

/// Name, symbol and the words that stand for it, of the coins with a price in francs at Coinbase.
pub const COINS: [Coin; 11] = [
    coin("Bitcoin", "BTC", &["bitcoin", "btc", "xbt"]),
    coin("Ethereum", "ETH", &["ethereum", "ether", "eth"]),
    coin("XRP", "XRP", &["xrp", "ripple"]),
    coin("BNB", "BNB", &["bnb"]),
    coin("Solana", "SOL", &["solana"]),
    coin("Dogecoin", "DOGE", &["dogecoin", "doge"]),
    coin("Cardano", "ADA", &["cardano"]),
    coin("Chainlink", "LINK", &["chainlink"]),
    coin("Bitcoin Cash", "BCH", &["bch"]),
    coin("Litecoin", "LTC", &["litecoin", "ltc"]),
    coin("Polkadot", "DOT", &["polkadot"]),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coin {
    pub name: &'static str,
    pub symbol: &'static str,
    words: &'static [&'static str],
}

const fn coin(name: &'static str, symbol: &'static str, words: &'static [&'static str]) -> Coin {
    Coin { name, symbol, words }
}

/// Words of products whose price is not the one of the coin.
const PRODUCTS: [&str; 11] =
    ["etf", "etp", "etn", "etc", "fonds", "fund", "trust", "zertifikat", "tracker", "21shares", "wisdomtree"];

/// The symbol of the coin an investment is named after, e.g. `BTC` for «Bitcoin Wallet». None for
/// several coins at once and for funds that hold them.
pub fn coin_of(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase().replace("bitcoin cash", "bch");
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    if words.iter().any(|word| PRODUCTS.contains(word)) {
        return None;
    }
    let mut found = COINS.iter().filter(|coin| words.iter().any(|word| coin.words.contains(word)));
    let coin = found.next()?;
    found.next().is_none().then_some(coin.symbol)
}

/// The price in the answer of `api.coinbase.com/v2/prices/…-CHF/spot`, rounded to what matters.
pub fn parse_price(answer: &str) -> Option<f64> {
    let answer: serde_json::Value = serde_json::from_str(answer).ok()?;
    let data = &answer["data"];
    let price: f64 = data["amount"].as_str()?.parse().ok()?;
    let decimals = if price >= 1.0 { 100.0 } else { 1_000_000.0 };
    let price = (price * decimals).round() / decimals;
    (data["currency"] == "CHF" && price.is_finite() && price > 0.0).then_some(price)
}

/// What is taken over from a choice into an investment.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub name: String,
    pub category: AssetCategory,
    pub costs: Option<f64>,
    /// None: estimated.
    pub risk: Option<Risk>,
    /// Only for new investments, and careful: the return is the person's own assumption.
    pub suggested_return: f64,
}

/// Suggested for shares, and for a coin or anything unknown.
const SHARES_RETURN: f64 = 0.05;
/// Suggested for bonds in francs.
const BONDS_RETURN: f64 = 0.01;

fn from_percent(percent: f64) -> f64 {
    (percent * 100.0).round() / 10_000.0
}

impl Pick {
    /// An investment that is in no list.
    pub fn own(name: &str, category: AssetCategory) -> Self {
        let suggested_return = if category == AssetCategory::Cash { 0.0 } else { SHARES_RETURN };
        Self { name: name.trim().to_owned(), category, costs: None, risk: None, suggested_return }
    }

    /// An account of the pillar 3a with interest.
    pub fn pillar3a_account() -> Self {
        Self {
            name: crate::scenarios::pillar3a_account_name().to_owned(),
            category: AssetCategory::Pillar3a,
            costs: None,
            risk: Some(Risk::Account),
            suggested_return: 0.0,
        }
    }

    /// Makes an investment the chosen one. Balance, savings and expected return stay.
    pub fn apply(&self, asset: &mut Asset) {
        asset.name.clone_from(&self.name);
        asset.category = self.category;
        asset.costs = self.costs;
        asset.risk = self.risk;
        asset.unit_price = None;
    }

    /// Adds a new investment to the plan and returns its id.
    pub fn add_to(&self, plan: &mut FinancialPlan) -> String {
        let id = new_id("asset");
        let mut asset = Asset {
            id: id.clone(),
            name: String::new(),
            category: self.category,
            balance: 0.0,
            monthly_contribution: 0.0,
            contribution_day: None,
            expected_return: self.suggested_return,
            costs: None,
            unit_price: None,
            risk: None,
        };
        self.apply(&mut asset);
        plan.assets.push(asset);
        id
    }
}

impl Coin {
    pub fn pick(&self) -> Pick {
        Pick::own(self.name, AssetCategory::Free)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FundKind {
    World,
    Usa,
    Switzerland,
    Regions,
    Bonds,
}

impl FundKind {
    pub const ALL: [Self; 5] = [Self::World, Self::Usa, Self::Switzerland, Self::Regions, Self::Bonds];

    pub fn label(self) -> &'static str {
        match self {
            Self::World => tr("Aktien Welt", "Stocks worldwide"),
            Self::Usa => tr("Aktien USA", "Stocks USA"),
            Self::Switzerland => tr("Aktien Schweiz", "Stocks Switzerland"),
            Self::Regions => tr("Aktien andere Regionen", "Stocks other regions"),
            Self::Bonds => tr("Obligationen", "Bonds"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fund {
    /// With the ticker, as the investment is called then.
    pub name: &'static str,
    pub isin: &'static str,
    /// Total expense ratio per year, in percent.
    pub ter: f64,
    pub kind: FundKind,
}

/// When the costs in [`FUNDS`] and [`PROVIDERS`] were last checked: month and year.
pub fn costs_checked() -> &'static str {
    tr("Januar 2027", "January 2027")
}

/// Common ETFs of people in Switzerland. Name, ISIN and costs from justetf.com; to be checked
/// now and then, with [`costs_checked`].
#[rustfmt::skip]
pub const FUNDS: [Fund; 17] = [
    Fund { name: "Vanguard FTSE All-World (VWRL)", isin: "IE00B3RBWM25", ter: 0.14, kind: FundKind::World },
    Fund { name: "Vanguard FTSE All-World Acc (VWRA)", isin: "IE00BK5BQT80", ter: 0.14, kind: FundKind::World },
    Fund { name: "Invesco FTSE All-World (FWRA)", isin: "IE000716YHJ7", ter: 0.15, kind: FundKind::World },
    Fund { name: "SPDR MSCI ACWI IMI (IMID)", isin: "IE00B3YLTY66", ter: 0.17, kind: FundKind::World },
    Fund { name: "iShares MSCI ACWI (SSAC)", isin: "IE00B6R52259", ter: 0.20, kind: FundKind::World },
    Fund { name: "Amundi Prime All Country World (WEBN)", isin: "IE0003XJA0J9", ter: 0.07, kind: FundKind::World },
    Fund { name: "iShares Core MSCI World (SWDA)", isin: "IE00B4L5Y983", ter: 0.20, kind: FundKind::World },
    Fund { name: "Xtrackers MSCI World (XDWD)", isin: "IE00BJ0KDQ92", ter: 0.12, kind: FundKind::World },
    Fund { name: "iShares Core S&P 500 (CSSPX)", isin: "IE00B5BMR087", ter: 0.07, kind: FundKind::Usa },
    Fund { name: "Vanguard S&P 500 (VUSA)", isin: "IE00B3XXRP09", ter: 0.07, kind: FundKind::Usa },
    Fund { name: "Vanguard S&P 500 Acc (VUAA)", isin: "IE00BFMXXD54", ter: 0.07, kind: FundKind::Usa },
    Fund { name: "iShares Nasdaq 100 (CSNDX)", isin: "IE00B53SZB19", ter: 0.30, kind: FundKind::Usa },
    Fund { name: "iShares Core SPI (CHSPI)", isin: "CH0237935652", ter: 0.10, kind: FundKind::Switzerland },
    Fund { name: "iShares SMI (CSSMI)", isin: "CH0008899764", ter: 0.35, kind: FundKind::Switzerland },
    Fund { name: "iShares Core MSCI Europe (IMEA)", isin: "IE00B4K48X80", ter: 0.12, kind: FundKind::Regions },
    Fund { name: "iShares Core MSCI EM IMI (EIMI)", isin: "IE00BKM4GZ66", ter: 0.18, kind: FundKind::Regions },
    Fund { name: "iShares Core CHF Corporate Bond (CHCORP)", isin: "CH0226976816", ter: 0.15, kind: FundKind::Bonds },
];

impl Fund {
    pub fn pick(&self) -> Pick {
        let bonds = self.kind == FundKind::Bonds;
        Pick {
            name: self.name.to_owned(),
            category: AssetCategory::Free,
            costs: Some(from_percent(self.ter)),
            risk: Some(if bonds { Risk::Mixed } else { Risk::Stocks }),
            suggested_return: if bonds { BONDS_RETURN } else { SHARES_RETURN },
        }
    }
}

/// A plan of the pillar 3a with securities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PensionPlan {
    /// Without the provider.
    pub name: &'static str,
    /// The share of stocks, in percent.
    pub stocks: u8,
    /// All costs per year, in percent.
    pub costs: f64,
}

const fn plan(name: &'static str, stocks: u8, costs: f64) -> PensionPlan {
    PensionPlan { name, stocks, costs }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Provider {
    pub name: &'static str,
    pub plans: &'static [PensionPlan],
}

impl Provider {
    pub fn pick(&self, plan: &PensionPlan) -> Pick {
        let stocks = safe_divide(f64::from(plan.stocks), 100.0);
        let suggested = BONDS_RETURN + (SHARES_RETURN - BONDS_RETURN) * stocks;
        Pick {
            name: format!("{} {}", self.name, plan.name),
            category: AssetCategory::Pillar3a,
            costs: Some(from_percent(plan.costs)),
            risk: Some(if plan.stocks >= 70 { Risk::Stocks } else { Risk::Mixed }),
            suggested_return: (suggested * 1_000.0).round() / 1_000.0,
        }
    }

    /// The lowest and the highest costs of its plans, in percent.
    pub fn costs(&self) -> (f64, f64) {
        let costs = self.plans.iter().map(|plan| plan.costs);
        costs.fold((f64::INFINITY, 0.0), |(low, high), c| (low.min(c), high.max(c)))
    }
}

/// Common providers of the pillar 3a with their plans. Shares of stocks and costs from the
/// comparison of evaluno.ch; those of finpension, frankly, findependent and True Wealth also
/// agree with the providers' pages. neon costs less with more money; the highest level is taken.
/// To be checked now and then, with [`costs_checked`].
#[rustfmt::skip]
pub const PROVIDERS: [Provider; 12] = [
    Provider { name: "VIAC", plans: &[
        plan("Global 20", 20, 0.40),
        plan("Global 40", 40, 0.40),
        plan("Global 60", 60, 0.41),
        plan("Global 80", 80, 0.41),
        plan("Global 100", 100, 0.40),
        plan("Schweiz 20", 20, 0.40),
        plan("Schweiz 40", 40, 0.40),
        plan("Schweiz 60", 60, 0.40),
        plan("Schweiz 80", 80, 0.42),
        plan("Schweiz 100", 100, 0.43),
        plan("Global Nachhaltig 20", 20, 0.41),
        plan("Global Nachhaltig 40", 40, 0.41),
        plan("Global Nachhaltig 60", 60, 0.42),
        plan("Global Nachhaltig 80", 80, 0.43),
        plan("Global Nachhaltig 100", 100, 0.43),
    ] },
    Provider { name: "finpension", plans: &[
        plan("Global 0", 0, 0.39),
        plan("Global 20", 20, 0.39),
        plan("Global 40", 40, 0.39),
        plan("Global 60", 60, 0.39),
        plan("Global 80", 80, 0.39),
        plan("Global 100", 100, 0.39),
        plan("Schweiz 0", 0, 0.39),
        plan("Schweiz 20", 20, 0.39),
        plan("Schweiz 40", 40, 0.39),
        plan("Schweiz 60", 60, 0.39),
        plan("Schweiz 80", 80, 0.39),
        plan("Schweiz 100", 100, 0.39),
        plan("Nachhaltig 0", 0, 0.39),
        plan("Nachhaltig 20", 20, 0.39),
        plan("Nachhaltig 40", 40, 0.39),
        plan("Nachhaltig 60", 60, 0.39),
        plan("Nachhaltig 80", 80, 0.39),
        plan("Nachhaltig 100", 100, 0.39),
    ] },
    Provider { name: "frankly", plans: &[
        plan("Light 15 Index", 15, 0.47),
        plan("Gentle 25 Index", 25, 0.47),
        plan("Moderate 45 Index", 45, 0.47),
        plan("Strong 75 Index", 75, 0.47),
        plan("Extreme 95 Index", 95, 0.45),
        plan("Light 15 Responsible", 15, 0.46),
        plan("Gentle 25 Responsible", 25, 0.46),
        plan("Moderate 45 Responsible", 45, 0.46),
        plan("Strong 75 Responsible", 75, 0.44),
        plan("Extreme 95 Responsible", 95, 0.43),
        plan("Light 15 Sustainable", 15, 0.43),
        plan("Gentle 25 Sustainable", 25, 0.43),
        plan("Moderate 45 Sustainable", 45, 0.43),
        plan("Strong 75 Sustainable", 75, 0.43),
        plan("Extreme 95 Sustainable", 95, 0.43),
    ] },
    Provider { name: "True Wealth", plans: &[
        plan("Global 15", 15, 0.13),
        plan("Global 35", 35, 0.14),
        plan("Global 40", 40, 0.14),
        plan("Global 60", 60, 0.15),
        plan("Global 65", 65, 0.15),
        plan("Global 80", 80, 0.14),
        plan("Global 90", 90, 0.13),
        plan("Nachhaltig 15", 15, 0.15),
        plan("Nachhaltig 35", 35, 0.17),
        plan("Nachhaltig 40", 40, 0.17),
        plan("Nachhaltig 60", 60, 0.19),
        plan("Nachhaltig 85", 85, 0.19),
    ] },
    Provider { name: "findependent", plans: &[
        plan("Standard Vorsichtig", 20, 0.29),
        plan("Standard Bedacht", 40, 0.29),
        plan("Standard Ausgeglichen", 60, 0.29),
        plan("Standard Mutig", 80, 0.29),
        plan("Standard Risikofreudig", 99, 0.29),
        plan("Global Vorsichtig", 20, 0.29),
        plan("Global Bedacht", 40, 0.29),
        plan("Global Ausgeglichen", 60, 0.29),
        plan("Global Mutig", 80, 0.29),
        plan("Global Risikofreudig", 99, 0.29),
        plan("Schweiz Vorsichtig", 20, 0.29),
        plan("Schweiz Bedacht", 40, 0.29),
        plan("Schweiz Ausgeglichen", 60, 0.29),
        plan("Schweiz Mutig", 80, 0.29),
        plan("Schweiz Risikofreudig", 99, 0.29),
    ] },
    Provider { name: "neon", plans: &[
        plan("Defensiv", 25, 0.45),
        plan("Ausgewogen", 45, 0.45),
        plan("Dynamisch", 65, 0.45),
        plan("Ambitioniert", 80, 0.45),
        plan("Offensiv", 99, 0.45),
        plan("Defensiv nachhaltig", 25, 0.45),
        plan("Ausgewogen nachhaltig", 45, 0.45),
        plan("Dynamisch nachhaltig", 65, 0.45),
        plan("Ambitioniert nachhaltig", 80, 0.45),
        plan("Offensiv nachhaltig", 99, 0.45),
    ] },
    Provider { name: "Descartes", plans: &[
        plan("Index Responsible 20", 20, 0.62),
        plan("Index Responsible 40", 40, 0.62),
        plan("Index Responsible 60", 60, 0.61),
        plan("Index Responsible 80", 80, 0.65),
        plan("Index Responsible 100", 100, 0.61),
        plan("Minimum Risk ESG 20", 20, 0.64),
        plan("Minimum Risk ESG 40", 40, 0.67),
        plan("Minimum Risk ESG 60", 60, 0.70),
        plan("Minimum Risk ESG 80", 80, 0.73),
        plan("Minimum Risk ESG 100", 100, 0.76),
    ] },
    Provider { name: "Swissquote", plans: &[
        plan("Ausgewogen", 50, 0.60),
        plan("Dynamisch", 75, 0.60),
        plan("Ambitioniert", 100, 0.60),
    ] },
    Provider { name: "PostFinance", plans: &[
        plan("Pension 25", 25, 0.66),
        plan("Pension 50", 50, 0.70),
        plan("Pension 75", 75, 0.74),
        plan("Pension 100", 100, 0.85),
        plan("Pension ESG 25", 25, 1.10),
        plan("Pension ESG 50", 50, 1.20),
        plan("Pension ESG 75", 75, 1.30),
        plan("Pension ESG 100", 100, 1.30),
    ] },
    Provider { name: "Raiffeisen", plans: &[
        plan("Futura Pension Invest Yield", 25, 1.05),
        plan("Futura Pension Invest Balanced", 40, 1.10),
        plan("Futura Pension Invest Growth", 65, 1.20),
        plan("Futura Pension Invest Equity", 90, 1.25),
        plan("Futura II Systematic Invest Yield", 25, 0.67),
        plan("Futura II Systematic Invest Balanced", 45, 0.68),
        plan("Futura II Systematic Invest Growth", 65, 0.74),
        plan("Futura II Systematic Invest Equity", 100, 0.77),
    ] },
    Provider { name: "UBS", plans: &[
        plan("Vitainvest Passive 25 Sustainable", 25, 0.75),
        plan("Vitainvest Passive 50 Sustainable", 50, 0.75),
        plan("Vitainvest Passive 75 Sustainable", 75, 0.75),
        plan("Vitainvest Passive 100 Sustainable", 100, 0.75),
        plan("Vitainvest World 25 Sustainable", 25, 1.43),
        plan("Vitainvest World 50 Sustainable", 50, 1.62),
        plan("Vitainvest World 75 Sustainable", 75, 1.71),
        plan("Vitainvest World 100 Sustainable", 100, 1.62),
        plan("Vitainvest Swiss 25 Sustainable", 25, 1.37),
        plan("Vitainvest Swiss 50 Sustainable", 50, 1.52),
        plan("Vitainvest Swiss 75 Sustainable", 75, 1.62),
    ] },
    Provider { name: "Migros Bank", plans: &[
        plan("Fonds 0 V", 0, 0.95),
        plan("Fonds 25 V", 25, 0.92),
        plan("Fonds 45 V", 45, 0.91),
        plan("Fonds 65 V", 65, 0.90),
        plan("Fonds 85 V", 85, 0.90),
        plan("Fonds Sustainable 0 V", 0, 1.13),
        plan("Fonds Sustainable 25 V", 25, 1.09),
        plan("Fonds Sustainable 45 V", 45, 1.07),
        plan("Fonds Sustainable 65 V", 65, 1.07),
        plan("Fonds Sustainable 85 V", 85, 1.07),
    ] },
];

/// Where the costs of an investment from a list come from: its facts in one line, None for others.
pub fn facts_of(name: &str) -> Option<String> {
    let name = name.trim();
    if let Some(fund) = FUNDS.iter().find(|fund| fund.name == name) {
        return Some(trf!(
            "ISIN {} · TER {:.2}% (Stand {})",
            "ISIN {} · TER {:.2}% (as of {})",
            fund.isin,
            fund.ter,
            costs_checked()
        ));
    }
    let provider = PROVIDERS.iter().find(|p| name.starts_with(p.name))?;
    let plan = provider.plans.iter().find(|plan| provider.pick(plan).name == name)?;
    Some(trf!(
        "{}% Aktien · Kosten {:.2}% (Stand {})",
        "{}% stocks · costs {:.2}% (as of {})",
        plan.stocks,
        plan.costs,
        costs_checked()
    ))
}

/// The choice from the lists with this name.
pub fn pick_named(name: &str) -> Option<Pick> {
    let name = name.trim();
    let funds = FUNDS.iter().map(Fund::pick);
    let plans = PROVIDERS.iter().flat_map(|provider| provider.plans.iter().map(|plan| provider.pick(plan)));
    funds.chain(plans).find(|pick| pick.name == name)
}
