//! Tencent Finance `hf_` instruments (qt.gtimg.cn): London spot gold/silver and US metal futures.
//! Keyless; one request can carry every metal. Answers in GBK, comma-separated, one line per code:
//! `v_hf_XAU="price,change%,bid,ask,high,low,HH:MM:SS,prev close,open,...,YYYY-MM-DD,name";`

use chrono::{DateTime, NaiveDateTime, Utc};
use chrono_tz::Asia::Shanghai;

use super::Price;
use super::http::{self, Error};

pub const SOURCE: &str = "Tencent";

// Field positions in a record.
const PRICE: usize = 0;
const CHANGE_PERCENT: usize = 1;
const HIGH: usize = 4;
const LOW: usize = 5;
const TIME: usize = 6;
const DATE: usize = 12;

/// Prices for `(code, kind)` pairs, in the same order. A failed request fails every entry.
pub fn prices(instruments: &[(&str, &'static str)]) -> Vec<Result<Price, Error>> {
    let codes: Vec<&str> = instruments.iter().map(|(code, _)| *code).collect();
    let body = match http::get(&format!("https://qt.gtimg.cn/q={}", codes.join(","))) {
        Ok(bytes) => encoding_rs::GBK.decode(&bytes).0.into_owned(),
        Err(err) => {
            let msg = err.to_string();
            return instruments.iter().map(|_| Err(Error::Http(msg.clone()))).collect();
        }
    };
    instruments.iter().map(|(code, kind)| parse(&body, code, kind)).collect()
}

fn parse(body: &str, code: &str, kind: &'static str) -> Result<Price, Error> {
    let prefix = format!("v_{code}=\"");
    let record = body
        .lines()
        .find_map(|line| line.trim().strip_prefix(&prefix))
        .and_then(|rest| rest.split('"').next())
        .ok_or_else(|| Error::Parse(format!("no record for {code}")))?;
    let fields: Vec<&str> = record.split(',').collect();
    let field = |i: usize| fields.get(i).and_then(|f| f.trim().parse::<f64>().ok());

    // Copper is quoted in cents per pound; every other metal (and the other sources) use dollars.
    let scale = if code == "hf_HG" { 0.01 } else { 1.0 };
    let price = field(PRICE).filter(|p| *p > 0.0).ok_or_else(|| Error::Parse(format!("no price for {code}")))? * scale;
    Ok(Price {
        source: SOURCE,
        kind,
        price,
        ask: None,
        change_percent: field(CHANGE_PERCENT),
        high: field(HIGH).map(|h| h * scale),
        low: field(LOW).map(|l| l * scale),
        time: time(fields.get(DATE).copied(), fields.get(TIME).copied()),
    })
}

/// The feed's date and time are Beijing time.
fn time(date: Option<&str>, time: Option<&str>) -> Option<DateTime<Utc>> {
    let naive = NaiveDateTime::parse_from_str(&format!("{} {}", date?, time?), "%Y-%m-%d %H:%M:%S").ok()?;
    Some(naive.and_local_timezone(Shanghai).single()?.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::parse;

    // Captured from qt.gtimg.cn on 2026-11-24 (names dropped; they are GBK in the real feed).
    const BODY: &str = "v_hf_XAU=\"3649.87,3.26,3649.87,3650.22,3689.57,3554.42,02:43:00,3534.64,3559.83,0,0,0,2026-11-24,x\";\n\
                        v_hf_HG=\"573.30,2.88,571.60,571.75,587.75,549.30,02:43:04,557.25,556.00,0,4,3,2026-11-24,x\";";

    #[test]
    fn reads_spot_gold() {
        let p = parse(BODY, "hf_XAU", "London spot").unwrap();
        assert_eq!(p.price, 3649.87);
        assert_eq!(p.change_percent, Some(3.26));
        assert_eq!((p.high, p.low), (Some(3689.57), Some(3554.42)));
        // 02:43 Beijing on the 24th is 18:43 UTC on the 23rd.
        assert_eq!(p.time.unwrap().to_rfc3339(), "2026-11-23T18:43:00+00:00");
    }

    #[test]
    fn converts_copper_cents_to_dollars() {
        let p = parse(BODY, "hf_HG", "COMEX futures").unwrap();
        assert!((p.price - 5.733).abs() < 1e-9);
        assert!((p.high.unwrap() - 5.8775).abs() < 1e-9);
    }

    #[test]
    fn missing_code_is_an_error() {
        assert!(parse(BODY, "hf_XPT", "NYMEX futures").is_err());
        assert!(parse("v_hf_XAU=\"0,0,0\";", "hf_XAU", "London spot").is_err());
    }
}
