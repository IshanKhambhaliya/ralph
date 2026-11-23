//! Tencent Finance quote feed (qt.gtimg.cn). Keyless; covers mainland China (`sh`/`sz`/`bj`),
//! Hong Kong (`hk`) and US (`us`) listings. Answers in GBK-encoded, `~`-separated text.

use crate::market::http;
use crate::market::{Error, Quote};

pub const SOURCE: &str = "Tencent Finance";

// Field positions in the `~`-separated record.
const NAME: usize = 1;
const PRICE: usize = 3;
const PREVIOUS_CLOSE: usize = 4;
const TIME: usize = 30;
const CHANGE_PERCENT: usize = 32;

/// `code` is Tencent's own spelling, e.g. `sh600519`, `hk00700`, `usAAPL`.
/// `currency` and `zone` label the result, since the feed does not say them for every market.
pub fn quote(code: &str, symbol: &str, currency: &str, zone: &str) -> Result<Quote, Error> {
    let url = format!("https://qt.gtimg.cn/q={}", http::encode(code));
    let bytes = http::get_bytes(&url, &[])?;
    let (body, _, _) = encoding_rs::GBK.decode(&bytes);

    // A hit looks like `v_sh600519="1~name~600519~price~...";`, a miss like `v_pv_none_match="1";`.
    let record = body
        .split_once('"')
        .and_then(|(_, rest)| rest.rsplit_once('"'))
        .map(|(record, _)| record)
        .ok_or_else(|| Error::Parse(format!("no quoted record in {:?}", body.trim())))?;
    let fields: Vec<&str> = record.split('~').collect();
    if fields.len() <= CHANGE_PERCENT {
        return Err(Error::NotFound(symbol.to_string()));
    }

    let price: f64 = fields[PRICE].parse().map_err(|_| Error::Parse(format!("price {:?}", fields[PRICE])))?;
    // A zero price means no trade yet (or a suspended listing); refuse rather than pass off a stale close.
    if price == 0.0 {
        let close = fields[PREVIOUS_CLOSE];
        return Err(Error::Rejected(format!("{symbol} has no trade yet (previous close {close})")));
    }
    Ok(Quote {
        symbol: symbol.to_string(),
        name: Some(fields[NAME].trim().to_string()).filter(|n| !n.is_empty()),
        price,
        change_percent: fields[CHANGE_PERCENT].parse().ok(),
        currency: Some(currency.to_string()),
        time: Some(format!("{} {zone}", fields[TIME])),
        source: SOURCE,
    })
}
