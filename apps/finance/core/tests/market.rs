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
fn units_and_price_make_the_balance() {
    let mut btc = asset("btc", "Bitcoin", AssetCategory::Free, 5_000.0, 0.0, 0.1);
    btc.units = Some(0.25);
    value_units(&mut btc);
    assert_eq!(btc.balance, 5_000.0);
    btc.unit_price = Some(42_699.73);
    value_units(&mut btc);
    assert_eq!(btc.balance, 10_675.0);
    btc.units = Some(f64::NAN);
    value_units(&mut btc);
    assert_eq!(btc.balance, 10_675.0);
}

#[test]
fn units_are_checked_and_left_out_of_the_file_if_not_entered() {
    let mut plan = common::test_plan();
    assert!(!serde_json::to_string(&plan).unwrap().contains("units"));
    plan.assets[0].units = Some(0.5);
    assert!(serde_json::to_string(&plan).unwrap().contains("\"units\":0.5"));
    assert!(validate_plan(&plan).is_ok());
    for wrong in [-1.0, f64::NAN] {
        plan.assets[0].units = Some(wrong);
        assert!(validate_plan(&plan).is_err());
    }
}

#[test]
fn every_fund_fills_in_a_valid_investment() {
    for (i, fund) in FUNDS.iter().enumerate() {
        assert!(FUNDS[..i].iter().all(|f| f.isin != fund.isin && f.name != fund.name), "{}", fund.name);
        assert!(fund.isin.len() == 12 && coin_of(fund.name).is_none() && !is_crypto_name(fund.name));
        let mut plan = common::test_plan();
        let before = plan.assets[0].expected_return;
        fund.apply(&mut plan.assets[0]);
        assert!(validate_plan(&plan).is_ok(), "{}", fund.name);
        assert_eq!(Fund::of(&plan.assets[0]), Some(fund));
        assert_eq!(Fund::from_isin(fund.isin), Some(fund));
        assert_eq!(plan.assets[0].expected_return, before);
    }
    let mut asset = asset("a", "ETF", AssetCategory::Free, 1.0, 0.0, 0.06);
    Fund::from_isin("CH0008899764").unwrap().apply(&mut asset);
    assert_eq!((asset.costs, asset.risk), (Some(0.0035), Some(Risk::Stocks)));
}
