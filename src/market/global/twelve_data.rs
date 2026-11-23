//! Twelve Data quote endpoint. Free key from twelvedata.com (800 calls/day, 8/minute);
//! non-US exchanges are delayed on the free plan, and some may need a paid plan; the API says which.

use crate::market::http::{self, number, text};
use crate::market::{Error, Quote};

pub const SOURCE: &str = "Twelve Data";
pub const KEY: &str = "TWELVE_DATA_API_KEY";

/// `mic` is the exchange's ISO 10383 code, e.g. `XNSE` (NSE India), `XLON` (London); `None` for US tickers.
pub fn quote(symbol: &str, mic: Option<&str>) -> Result<Quote, Error> {
    let key = http::api_key(KEY)?;
    let mut url = format!("https://api.twelvedata.com/quote?symbol={}&apikey={key}", http::encode(symbol));
    if let Some(mic) = mic {
        url.push_str(&format!("&mic_code={mic}"));
    }
    let json = http::get_json(&url, &[])?;
    // Errors arrive with HTTP 200 and `"status": "error"`.
    if json["status"].as_str() == Some("error") {
        return Err(Error::Rejected(text(&json["message"]).unwrap_or_else(|| json.to_string())));
    }
    let price = number(&json["close"]).ok_or_else(|| Error::NotFound(symbol.to_string()))?;
    Ok(Quote {
        symbol: text(&json["symbol"]).unwrap_or_else(|| symbol.to_string()),
        name: text(&json["name"]),
        price,
        change_percent: number(&json["percent_change"]),
        currency: text(&json["currency"]),
        time: text(&json["datetime"]),
        source: SOURCE,
    })
}
