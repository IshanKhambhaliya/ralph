//! Swissquote's public bid/ask feed, the one behind its website. Keyless and unofficial; gold,
//! silver, platinum and palladium only.

use chrono::DateTime;

use super::Price;
use super::http::{self, Error};

pub const SOURCE: &str = "Swissquote";

/// The feed lists several spread profiles per platform; "prime" is the one every platform carries.
const PROFILE: &str = "prime";

pub fn price(code: &str) -> Result<Price, Error> {
    let url = format!("https://forex-data-feed.swissquote.com/public-quotes/bboquotes/instrument/{code}/USD");
    let json = http::get_json(&url)?;
    let platform = json.get(0).ok_or_else(|| Error::Parse(format!("no quotes for {code}")))?;
    let profiles = platform["spreadProfilePrices"].as_array().ok_or_else(|| Error::Parse("no spread profiles".into()))?;
    let quote = profiles
        .iter()
        .find(|p| p["spreadProfile"].as_str() == Some(PROFILE))
        .or(profiles.first())
        .ok_or_else(|| Error::Parse("empty spread profiles".into()))?;
    let (Some(bid), Some(ask)) = (quote["bid"].as_f64(), quote["ask"].as_f64()) else {
        return Err(Error::Parse(format!("no bid/ask in {quote}")));
    };
    Ok(Price {
        source: SOURCE,
        kind: "bid / ask",
        price: bid,
        ask: Some(ask),
        change_percent: None,
        high: None,
        low: None,
        time: platform["ts"].as_i64().and_then(DateTime::from_timestamp_millis),
    })
}
