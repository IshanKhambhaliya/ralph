//! Canada (Toronto Stock Exchange). Tickers are TSX codes, e.g. `SHOP`.

use super::global::{alpha_vantage, eodhd, twelve_data, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "canada", name: "Canada (TSX)", example: "SHOP", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.TO"))),
        (twelve_data::SOURCE, &|| twelve_data::quote(&s, Some("XTSE"))),
        (alpha_vantage::SOURCE, &|| alpha_vantage::quote(&format!("{s}.TRT"))),
        (eodhd::SOURCE, &|| eodhd::quote(&format!("{s}.TO"))),
    ])
}
