//! Japan (Tokyo Stock Exchange). Tickers are 4-character codes, e.g. `7203`.
//!
//! JPX's official J-Quants API is not used: its free plan is 12 weeks delayed, so it has no live price.

use super::global::{eodhd, twelve_data, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "japan", name: "Japan (TSE)", example: "7203", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.T"))),
        (twelve_data::SOURCE, &|| twelve_data::quote(&s, Some("XJPX"))),
        (eodhd::SOURCE, &|| eodhd::quote(&format!("{s}.TSE"))),
    ])
}
