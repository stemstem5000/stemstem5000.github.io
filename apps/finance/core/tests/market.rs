mod common;

use common::asset;
use finanzapp_core::market::*;
use finanzapp_core::*;

#[test]
fn coins_are_found_by_name_but_not_funds_that_hold_them() {
    for (name, coin) in [
        ("Bitcoin", Some("BTC")),
        ("BTC Wallet", Some("BTC")),
        ("Bitcoin Cash", Some("BCH")),
        ("Ethereum (Ledger)", Some("ETH")),
        ("Solana", Some("SOL")),
        ("Bitcoin ETP", None),
        ("21Shares Bitcoin", None),
        ("Bitcoin und Ethereum", None),
        ("Krypto", None),
        ("Methode", None),
        ("", None),
    ] {
        assert_eq!(coin_of(name), coin, "{name}");
    }
}

#[test]
fn the_price_is_read_and_anything_else_refused() {
    let answer = |amount: &str, currency: &str| {
        format!(r#"{{"data":{{"amount":"{amount}","base":"BTC","currency":"{currency}"}}}}"#)
    };
    assert_eq!(parse_price(&answer("42699.73387704", "CHF")), Some(42_699.73));
    assert_eq!(parse_price(&answer("0.04043104749", "CHF")), Some(0.040431));
    for wrong in [answer("42699", "USD"), answer("-1", "CHF"), answer("NaN", "CHF"), answer("x", "CHF")] {
        assert_eq!(parse_price(&wrong), None, "{wrong}");
    }
    assert_eq!(parse_price(r#"{"error":"not found"}"#), None);
    assert_eq!(parse_price("<html>"), None);
}

#[test]
fn everything_in_the_lists_makes_a_valid_investment() {
    let plans = PROVIDERS.iter().flat_map(|p| p.plans.iter().map(|plan| p.pick(plan)));
    let picks: Vec<Pick> = FUNDS
        .iter()
        .map(Fund::pick)
        .chain(COINS.iter().map(Coin::pick))
        .chain(plans)
        .chain([Pick::pillar3a_account(), Pick::own("Mein Fonds", AssetCategory::Free)])
        .collect();
    for (i, pick) in picks.iter().enumerate() {
        assert!(picks[..i].iter().all(|other| other.name != pick.name), "{} twice", pick.name);
        let mut plan = common::test_plan();
        let id = pick.add_to(&mut plan);
        assert!(validate_plan(&plan).is_ok(), "{pick:?}");
        let asset = plan.assets.last().unwrap();
        assert_eq!((asset.id.as_str(), asset.name.as_str()), (id.as_str(), pick.name.as_str()));
        assert!(pick.costs.is_none_or(|costs| (0.0005..0.02).contains(&costs)), "{pick:?}");
        assert_eq!(pick.costs.is_some(), facts_of(&pick.name).is_some(), "{}", pick.name);
        assert_eq!(pick_named(&pick.name), pick.costs.map(|_| pick.clone()), "{}", pick.name);
    }
    assert!(FUNDS.iter().all(|f| f.isin.len() == 12 && coin_of(f.name).is_none() && !is_crypto_name(f.name)));
    for coin in COINS {
        assert_eq!(coin_of(coin.name), Some(coin.symbol));
        assert!(is_crypto_name(coin.name), "{}", coin.name);
    }
}

#[test]
fn choosing_keeps_what_the_person_entered() {
    let mut etf = asset("a", "ETF", AssetCategory::Free, 1_000.0, 50.0, 0.06);
    etf.unit_price = Some(12.0);
    let viac = PROVIDERS.iter().find(|p| p.name == "VIAC").unwrap();
    let plan = viac.plans.iter().find(|p| p.name == "Global 100").unwrap();
    viac.pick(plan).apply(&mut etf);
    assert_eq!((etf.name.as_str(), etf.category), ("VIAC Global 100", AssetCategory::Pillar3a));
    assert_eq!((etf.costs, etf.risk, etf.unit_price), (Some(0.004), Some(Risk::Stocks), None));
    assert_eq!((etf.balance, etf.monthly_contribution, etf.expected_return), (1_000.0, 50.0, 0.06));
    assert_eq!(viac.costs(), (0.40, 0.43));
}
