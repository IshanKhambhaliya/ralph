//! brapi.dev quote API for B3. A few tickers (PETR4, VALE3, ITUB4, MGLU3) work without a token;
//! the rest need a free token from brapi.dev in `BRAPI_TOKEN`.

use crate::market::http::{self, number, text};
use crate::market::{Error, Quote};

pub const SOURCE: &str = "brapi.dev";
const KEY: &str = "BRAPI_TOKEN";

pub fn quote(symbol: &str) -> Result<Quote, Error> {
    let mut url = format!("https://brapi.dev/api/quote/{}", http::encode(symbol));
    // The token is optional here, so a missing one is not an error by itself.
    let token = http::api_key(KEY);
    if let Ok(token) = &token {
        url.push_str(&format!("?token={token}"));
    }
    let json = match http::get_json(&url, &[]) {
        Err(Error::Status { code: 401, .. }) if token.is_err() => return Err(Error::MissingKey(KEY)),
        result => result?,
    };
    if json["error"].as_bool() == Some(true) {
        return Err(Error::Rejected(text(&json["message"]).unwrap_or_else(|| json.to_string())));
    }
    let item = &json["results"][0];
    let price = number(&item["regularMarketPrice"]).ok_or_else(|| Error::NotFound(symbol.to_string()))?;
    Ok(Quote {
        symbol: text(&item["symbol"]).unwrap_or_else(|| symbol.to_string()),
        name: text(&item["longName"]).or_else(|| text(&item["shortName"])),
        price,
        change_percent: number(&item["regularMarketChangePercent"]),
        currency: text(&item["currency"]),
        time: text(&item["regularMarketTime"]),
        source: SOURCE,
    })
}
