//! South Korea (KOSPI, KOSDAQ). Tickers are 6-digit codes, e.g. `005930` (Samsung).
//!
//! KIS (Korea Investment & Securities) has a free real-time WebSocket API but needs a brokerage
//! account; it is not wired up.

mod naver;

use super::global::yahoo;
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "korea", name: "South Korea (KOSPI, KOSDAQ)", example: "005930", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    // Yahoo needs the board: `.KS` for KOSPI, `.KQ` for KOSDAQ. Naver does not.
    first_ok(&[
        (naver::SOURCE, &|| naver::quote(&s)),
        ("Yahoo Finance (KOSPI)", &|| yahoo::quote(&format!("{s}.KS"))),
        ("Yahoo Finance (KOSDAQ)", &|| yahoo::quote(&format!("{s}.KQ"))),
    ])
}
