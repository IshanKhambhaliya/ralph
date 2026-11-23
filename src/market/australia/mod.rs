//! Australia (ASX). Tickers are ASX codes, e.g. `BHP`.

use super::global::{eodhd, twelve_data, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "australia", name: "Australia (ASX)", example: "BHP", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.AX"))),
        (twelve_data::SOURCE, &|| twelve_data::quote(&s, Some("XASX"))),
        (eodhd::SOURCE, &|| eodhd::quote(&format!("{s}.AU"))),
    ])
}
