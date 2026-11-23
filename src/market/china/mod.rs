//! Mainland China A-shares (Shanghai, Shenzhen, Beijing). Tickers are 6-digit codes, e.g. `600519`.

use super::global::{tencent, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "china", name: "China A-shares (SSE, SZSE, BSE)", example: "600519", fetch };

/// Exchange of a 6-digit A-share code, as (Tencent prefix, Yahoo suffix).
fn exchange(code: &str) -> Option<(&'static str, &'static str)> {
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match code.as_bytes()[0] {
        b'6' | b'9' => Some(("sh", "SS")),
        b'0' | b'2' | b'3' => Some(("sz", "SZ")),
        b'4' | b'8' => Some(("bj", "BJ")),
        _ => None,
    }
}

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    let Some((prefix, suffix)) = exchange(&s) else {
        return Err(Error::NotFound(format!("{s} (expected a 6-digit A-share code like 600519)")));
    };
    first_ok(&[
        (tencent::SOURCE, &|| tencent::quote(&format!("{prefix}{s}"), &s, "CNY", "Beijing")),
        (yahoo::SOURCE, &|| yahoo::quote(&format!("{s}.{suffix}"))),
    ])
}

#[cfg(test)]
mod tests {
    use super::exchange;

    #[test]
    fn maps_codes_to_exchanges() {
        assert_eq!(exchange("600519"), Some(("sh", "SS")));
        assert_eq!(exchange("000001"), Some(("sz", "SZ")));
        assert_eq!(exchange("300750"), Some(("sz", "SZ")));
        assert_eq!(exchange("830799"), Some(("bj", "BJ")));
        assert_eq!(exchange("60051"), None);
        assert_eq!(exchange("AAPL"), None);
    }
}
