//! Yahoo Finance chart endpoint. Keyless and covers nearly every exchange through ticker suffixes
//! (`.NS`, `.L`, `.T`, ...), but it is unofficial: it can rate-limit (HTTP 429) or change without notice.

use crate::market::http::{self, number, text};
use crate::market::{Error, Quote};

use super::utc;

pub const SOURCE: &str = "Yahoo Finance";

pub fn quote(symbol: &str) -> Result<Quote, Error> {
    let url = format!(
        "https://query1.finance.yahoo.com/v8/finance/chart/{}?interval=1d&range=1d",
        http::encode(symbol)
    );
    let json = http::get_json(&url, &[])?;
    let chart = &json["chart"];
    if let Some(desc) = text(&chart["error"]["description"]) {
        return Err(Error::Rejected(desc));
    }
    let meta = &chart["result"][0]["meta"];
    let price = number(&meta["regularMarketPrice"]).ok_or_else(|| Error::NotFound(symbol.to_string()))?;
    let change_percent = number(&meta["regularMarketChangePercent"]).or_else(|| {
        let previous = number(&meta["chartPreviousClose"]).filter(|p| *p != 0.0)?;
        Some((price - previous) / previous * 100.0)
    });
    Ok(Quote {
        symbol: text(&meta["symbol"]).unwrap_or_else(|| symbol.to_string()),
        name: text(&meta["longName"]).or_else(|| text(&meta["shortName"])),
        price,
        change_percent,
        currency: text(&meta["currency"]),
        time: meta["regularMarketTime"].as_i64().map(utc),
        source: SOURCE,
    })
}
