//! What an investment can take over instead of it being typed: the price of a coin, and funds
//! with their costs.

use crate::plan::{Asset, Risk};
use spaces_core::lang::tr;

/// Names and symbols of the coins with a price in francs at Coinbase. «Bitcoin Cash» is found first.
const COINS: [(&str, &[&str]); 11] = [
    ("BTC", &["bitcoin", "btc", "xbt"]),
    ("ETH", &["ethereum", "ether", "eth"]),
    ("BCH", &["bch"]),
    ("SOL", &["solana"]),
    ("XRP", &["xrp", "ripple"]),
    ("ADA", &["cardano"]),
    ("LTC", &["litecoin", "ltc"]),
    ("DOGE", &["dogecoin", "doge"]),
    ("DOT", &["polkadot"]),
    ("LINK", &["chainlink"]),
    ("BNB", &["bnb"]),
];

/// Words of products whose units are not coins.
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
    let mut found = COINS.iter().filter(|(_, names)| words.iter().any(|word| names.contains(word)));
    let (symbol, _) = found.next()?;
    found.next().is_none().then_some(*symbol)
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

/// Sets the balance to what the units are worth, if both are known.
pub fn value_units(asset: &mut Asset) {
    if let (Some(units), Some(price)) = (asset.units, asset.unit_price) {
        let value = (units * price).round();
        if value.is_finite() && value >= 0.0 {
            asset.balance = value;
        }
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

/// When the costs in [`FUNDS`] were last checked: month and year.
pub fn funds_checked() -> &'static str {
    tr("Januar 2027", "January 2027")
}

/// Common ETFs of people in Switzerland. Name, ISIN and costs from justetf.com; to be checked
/// now and then, with [`funds_checked`].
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
    pub fn from_isin(isin: &str) -> Option<&'static Fund> {
        FUNDS.iter().find(|fund| fund.isin == isin)
    }

    /// The fund an investment is named after.
    pub fn of(asset: &Asset) -> Option<&'static Fund> {
        FUNDS.iter().find(|fund| fund.name == asset.name.trim())
    }

    /// Name, costs and risk of the investment become those of the fund. The expected return
    /// stays: it is the person's own assumption.
    pub fn apply(&self, asset: &mut Asset) {
        asset.name = self.name.to_owned();
        asset.costs = Some((self.ter * 100.0).round() / 10_000.0);
        asset.risk = Some(if self.kind == FundKind::Bonds { Risk::Mixed } else { Risk::Stocks });
        asset.unit_price = None;
        asset.units = None;
    }
}
