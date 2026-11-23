//! EODHD real-time endpoint. Free key from eodhd.com (20 calls/day); quotes are delayed 15-20 minutes.
//! Tickers are `CODE.EXCHANGE`, e.g. `RELIANCE.NSE`, `HSBA.LSE`, `7203.TSE`.

use crate::market::http::{self, number};
use crate::market::{Error, Quote};

use super::utc;

pub const SOURCE: &str = "EODHD";
pub const KEY: &str = "EODHD_API_KEY";

pub fn quote(symbol: &str) -> Result<Quote, Error> {
    let key = http::api_key(KEY)?;
    let url = format!("https://eodhd.com/api/real-time/{}?api_token={key}&fmt=json", http::encode(symbol));
    let json = http::get_json(&url, &[])?;
    // Unknown tickers come back with "NA" in every field.
    let price = number(&json["close"]).ok_or_else(|| Error::NotFound(symbol.to_string()))?;
    Ok(Quote {
        symbol: symbol.to_string(),
        name: None,
        price,
        change_percent: number(&json["change_p"]),
        currency: None,
        time: json["timestamp"].as_i64().map(utc),
        source: SOURCE,
    })
}
