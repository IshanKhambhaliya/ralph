//! gold-api.com: free, keyless spot prices for XAU, XAG, XPT, XPD and HG (copper, USD/lb).

use chrono::{DateTime, Utc};

use super::Price;
use super::http::{self, Error};

pub const SOURCE: &str = "gold-api.com";

pub fn price(code: &str) -> Result<Price, Error> {
    let json = http::get_json(&format!("https://api.gold-api.com/price/{code}"))?;
    if let Some(msg) = json["error"].as_str() {
        return Err(Error::Parse(msg.to_string()));
    }
    let price = json["price"].as_f64().ok_or_else(|| Error::Parse(format!("no price in {json}")))?;
    Ok(Price {
        source: SOURCE,
        kind: "spot",
        price,
        ask: None,
        change_percent: None,
        high: None,
        low: None,
        time: json["updatedAt"].as_str().and_then(|t| t.parse::<DateTime<Utc>>().ok()),
    })
}
