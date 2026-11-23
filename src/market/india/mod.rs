//! India (NSE, BSE). Tickers are NSE symbols, e.g. `RELIANCE`.
//!
//! Not wired up, on purpose:
//! - NSE's own site API answers scripted requests with "Access Denied" (checked 2026-11-23).
//! - Angel One SmartAPI is free and real-time but needs a trading account plus PIN/TOTP login;
//!   it has to be added and tested against a real account.

use super::global::{alpha_vantage, eodhd, twelve_data, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "india", name: "India (NSE, BSE)", example: "RELIANCE", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.NS"))),
        (twelve_data::SOURCE, &|| twelve_data::quote(&s, Some("XNSE"))),
        (alpha_vantage::SOURCE, &|| alpha_vantage::quote(&format!("{s}.BSE"))),
        (eodhd::SOURCE, &|| eodhd::quote(&format!("{s}.NSE"))),
    ])
}
