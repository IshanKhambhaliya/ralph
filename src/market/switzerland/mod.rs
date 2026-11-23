//! Switzerland (SIX Swiss Exchange). Tickers are SIX codes, e.g. `NESN`.

use super::global::{eodhd, twelve_data, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "swiss", name: "Switzerland (SIX)", example: "NESN", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.SW"))),
        (twelve_data::SOURCE, &|| twelve_data::quote(&s, Some("XSWX"))),
        (eodhd::SOURCE, &|| eodhd::quote(&format!("{s}.SW"))),
    ])
}
