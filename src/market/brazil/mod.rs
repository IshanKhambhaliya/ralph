//! Brazil (B3). Tickers are B3 codes, e.g. `PETR4`.

mod brapi;

use super::global::yahoo;
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "brazil", name: "Brazil (B3)", example: "PETR4", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (brapi::SOURCE, &|| brapi::quote(&s)),
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.SA"))),
    ])
}
