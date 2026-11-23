//! Naver Finance polling API, the feed behind finance.naver.com. Keyless and unofficial;
//! it reports `delayTime: 0` for KRX listings.

use crate::market::http::{self, number, text};
use crate::market::{Error, Quote};

pub const SOURCE: &str = "Naver Finance";

pub fn quote(code: &str) -> Result<Quote, Error> {
    let url = format!("https://polling.finance.naver.com/api/realtime/domestic/stock/{}", http::encode(code));
    let json = http::get_json(&url, &[])?;
    let item = &json["datas"][0];
    let price = number(&item["closePrice"]).ok_or_else(|| Error::NotFound(code.to_string()))?;
    Ok(Quote {
        symbol: code.to_string(),
        name: text(&item["stockName"]),
        price,
        change_percent: number(&item["fluctuationsRatio"]),
        currency: Some("KRW".to_string()),
        time: text(&item["localTradedAt"]),
        source: SOURCE,
    })
}
