//! TWSE "Market Information System" feed (mis.twse.com.tw), the exchange's own keyless
//! real-time quote endpoint. Covers both TWSE (`tse_`) and TPEx (`otc_`) listings.

use crate::market::http::{self, number, text};
use crate::market::{Error, Quote};

pub const SOURCE: &str = "TWSE";

pub fn quote(code: &str) -> Result<Quote, Error> {
    let code = http::encode(code);
    let url = format!("https://mis.twse.com.tw/stock/api/getStockInfo.jsp?ex_ch=tse_{code}.tw%7Cotc_{code}.tw");
    let json = http::get_json(&url, &[])?;
    // One entry per board asked; the board that does not list the code returns an entry with no name.
    let item = json["msgArray"]
        .as_array()
        .and_then(|items| items.iter().find(|i| text(&i["n"]).is_some()))
        .ok_or_else(|| Error::NotFound(code.clone()))?;
    // `z` is the last trade, "-" when nothing traded in the latest interval; `pz` is the trade before it.
    let price = number(&item["z"])
        .or_else(|| number(&item["pz"]))
        .ok_or_else(|| Error::Rejected(format!("{code} has no trade yet today")))?;
    let previous_close = number(&item["y"]).filter(|y| *y != 0.0);
    Ok(Quote {
        symbol: code.clone(),
        name: text(&item["n"]),
        price,
        change_percent: previous_close.map(|y| (price - y) / y * 100.0),
        currency: Some("TWD".to_string()),
        time: match (text(&item["d"]), text(&item["t"])) {
            (Some(d), Some(t)) => Some(format!("{d} {t} Taipei")),
            _ => None,
        },
        source: SOURCE,
    })
}
