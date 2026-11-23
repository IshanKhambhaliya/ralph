//! Taiwan (TWSE, TPEx). Tickers are numeric codes, e.g. `2330` (TSMC).

mod twse;

use super::global::yahoo;
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "taiwan", name: "Taiwan (TWSE, TPEx)", example: "2330", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    // Yahoo needs the board: `.TW` for TWSE, `.TWO` for TPEx. TWSE's feed asks both at once.
    first_ok(&[
        (twse::SOURCE, &|| twse::quote(&s)),
        ("Yahoo Finance (TWSE)", &|| yahoo::quote(&format!("{s}.TW"))),
        ("Yahoo Finance (TPEx)", &|| yahoo::quote(&format!("{s}.TWO"))),
    ])
}
