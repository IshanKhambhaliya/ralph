//! Alpaca market data, latest trade on the free IEX feed (real-time, one exchange's trades).
//! Free key pair from alpaca.markets; the free plan streams at most 30 symbols.

use crate::market::http::{self, number, text};
use crate::market::{Error, Quote};

pub const SOURCE: &str = "Alpaca (IEX)";
const KEY_ID: &str = "ALPACA_API_KEY_ID";
const SECRET: &str = "ALPACA_API_SECRET_KEY";

pub fn quote(symbol: &str) -> Result<Quote, Error> {
    let key_id = http::api_key(KEY_ID)?;
    let secret = http::api_key(SECRET)?;
    let url = format!("https://data.alpaca.markets/v2/stocks/{}/trades/latest?feed=iex", http::encode(symbol));
    let json = http::get_json(&url, &[("APCA-API-KEY-ID", &key_id), ("APCA-API-SECRET-KEY", &secret)])?;
    if let Some(msg) = text(&json["message"]) {
        return Err(Error::Rejected(msg));
    }
    let trade = &json["trade"];
    let price = number(&trade["p"]).ok_or_else(|| Error::NotFound(symbol.to_string()))?;
    Ok(Quote {
        symbol: symbol.to_string(),
        name: None,
        price,
        change_percent: None,
        currency: Some("USD".to_string()),
        time: text(&trade["t"]),
        source: SOURCE,
    })
}
