//! Saudi Arabia (Tadawul). Tickers are 4-digit codes, e.g. `2222` (Aramco).

use super::global::{eodhd, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "saudi", name: "Saudi Arabia (Tadawul)", example: "2222", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.SR"))),
        (eodhd::SOURCE, &|| eodhd::quote(&format!("{s}.SR"))),
    ])
}
