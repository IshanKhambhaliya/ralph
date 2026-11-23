//! Finnhub quote endpoint. Free key from finnhub.io; the free plan is real-time for US stocks only.

use crate::market::http::{self, number};
use crate::market::{Error, Quote};

use super::utc;

pub const SOURCE: &str = "Finnhub";
pub const KEY: &str = "FINNHUB_API_KEY";

pub fn quote(symbol: &str) -> Result<Quote, Error> {
    let key = http::api_key(KEY)?;
    let url = format!("https://finnhub.io/api/v1/quote?symbol={}&token={key}", http::encode(symbol));
    let json = http::get_json(&url, &[])?;
    if let Some(msg) = json["error"].as_str() {
        return Err(Error::Rejected(msg.to_string()));
    }
    // Unknown symbols come back as all zeros rather than an error.
    let time = json["t"].as_i64().unwrap_or(0);
    let price = number(&json["c"]).filter(|_| time != 0).ok_or_else(|| Error::NotFound(symbol.to_string()))?;
    Ok(Quote {
        symbol: symbol.to_string(),
        name: None,
        price,
        change_percent: number(&json["dp"]),
        currency: Some("USD".to_string()),
        time: Some(utc(time)),
        source: SOURCE,
    })
}
