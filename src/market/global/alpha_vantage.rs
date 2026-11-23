//! Alpha Vantage GLOBAL_QUOTE. Free key from alphavantage.co (25 calls/day); data is end-of-day or delayed.
//! Non-US tickers take an exchange suffix: `.BSE` (India), `.LON` (London), `.TRT` (Toronto), `.DEX` (Xetra).

use crate::market::http::{self, number, text};
use crate::market::{Error, Quote};

pub const SOURCE: &str = "Alpha Vantage";
pub const KEY: &str = "ALPHA_VANTAGE_API_KEY";

pub fn quote(symbol: &str) -> Result<Quote, Error> {
    let key = http::api_key(KEY)?;
    let url = format!(
        "https://www.alphavantage.co/query?function=GLOBAL_QUOTE&symbol={}&apikey={key}",
        http::encode(symbol)
    );
    let json = http::get_json(&url, &[])?;
    // Rate limits and bad keys arrive with HTTP 200 under one of these keys.
    for field in ["Error Message", "Note", "Information"] {
        if let Some(msg) = text(&json[field]) {
            return Err(Error::Rejected(msg));
        }
    }
    let q = &json["Global Quote"];
    let price = number(&q["05. price"]).ok_or_else(|| Error::NotFound(symbol.to_string()))?;
    Ok(Quote {
        symbol: text(&q["01. symbol"]).unwrap_or_else(|| symbol.to_string()),
        name: None,
        price,
        change_percent: number(&q["10. change percent"]),
        currency: None,
        time: text(&q["07. latest trading day"]),
        source: SOURCE,
    })
}
