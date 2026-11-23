//! Hong Kong (HKEX). Tickers are numeric codes, e.g. `700` or `0700`.
//!
//! Futu OpenAPI (free real-time quota) is not used: it talks to a local OpenD gateway process, not HTTP.

use super::global::{tencent, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "hk", name: "Hong Kong (HKEX)", example: "700", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    let digits = s.trim_start_matches('0');
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::NotFound(format!("{s} (expected a numeric HKEX code like 700)")));
    }
    // Tencent pads codes to 5 digits, Yahoo to 4.
    first_ok(&[
        (tencent::SOURCE, &|| tencent::quote(&format!("hk{digits:0>5}"), &s, "HKD", "Hong Kong")),
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{digits:0>4}.HK"))),
    ])
}
