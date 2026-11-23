//! United Kingdom (London Stock Exchange). Tickers are LSE codes, e.g. `HSBA`. No free real-time source exists.

use super::global::{alpha_vantage, eodhd, twelve_data, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "uk", name: "United Kingdom (LSE)", example: "HSBA", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.L"))),
        (twelve_data::SOURCE, &|| twelve_data::quote(&s, Some("XLON"))),
        (alpha_vantage::SOURCE, &|| alpha_vantage::quote(&format!("{s}.LON"))),
        (eodhd::SOURCE, &|| eodhd::quote(&format!("{s}.LSE"))),
    ])
}
