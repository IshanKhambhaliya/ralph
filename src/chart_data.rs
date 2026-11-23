//! Price history for `/chart`, from Yahoo Finance's chart endpoint.
//!
//! Lives outside `src/market` (owned by the quotes workstream), which only fetches the latest price.
//! Yahoo is keyless but unofficial: it rate-limits (HTTP 429) and its data may be delayed.

use std::time::Duration;

use chrono_tz::Tz;
use serde_json::Value;

pub const SOURCE: &str = "Yahoo Finance";

/// Same browser-like agent the quotes code uses; Yahoo refuses obvious scripts.
const USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Range {
    Day,
    Week,
    Month,
    HalfYear,
    Year,
    FiveYears,
    Max,
}

impl Range {
    pub const ALL: [Range; 7] =
        [Range::Day, Range::Week, Range::Month, Range::HalfYear, Range::Year, Range::FiveYears, Range::Max];

    pub fn label(self) -> &'static str {
        match self {
            Range::Day => "1D",
            Range::Week => "5D",
            Range::Month => "1M",
            Range::HalfYear => "6M",
            Range::Year => "1Y",
            Range::FiveYears => "5Y",
            Range::Max => "MAX",
        }
    }

    /// Yahoo's `range` and `interval` parameters.
    fn query(self) -> (&'static str, &'static str) {
        match self {
            Range::Day => ("1d", "5m"),
            Range::Week => ("5d", "15m"),
            Range::Month => ("1mo", "1d"),
            Range::HalfYear => ("6mo", "1d"),
            Range::Year => ("1y", "1d"),
            Range::FiveYears => ("5y", "1wk"),
            Range::Max => ("max", "1mo"),
        }
    }

    pub fn intraday(self) -> bool {
        matches!(self, Range::Day | Range::Week)
    }

    pub fn parse(s: &str) -> Option<Range> {
        let s = s.to_ascii_uppercase();
        Range::ALL.into_iter().find(|r| r.label() == s || (s == "1W" && *r == Range::Week))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candle {
    /// Unix seconds at the start of the bar.
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

pub struct Series {
    pub symbol: String,
    pub name: Option<String>,
    pub exchange: Option<String>,
    pub currency: Option<String>,
    /// The exchange's zone, so axis times read like the exchange's own clock.
    pub tz: Option<Tz>,
    pub price: Option<f64>,
    pub price_time: Option<i64>,
    /// Close before the first bar; the change shown is measured from here.
    pub base: Option<f64>,
    pub candles: Vec<Candle>,
}

impl Series {
    pub fn last(&self) -> Option<f64> {
        self.price.or_else(|| self.candles.last().map(|c| c.close))
    }

    pub fn change(&self) -> Option<(f64, f64)> {
        let base = self.base.filter(|b| *b != 0.0).or_else(|| self.candles.first().map(|c| c.open))?;
        let last = self.last()?;
        Some((last - base, (last - base) / base * 100.0))
    }
}

/// Fetches `symbol` (a Yahoo ticker: `AAPL`, `RELIANCE.NS`, `7203.T`, `^GSPC`) over `range`.
/// Tries Yahoo's second host when the first refuses, and reports both failures if neither answers.
pub fn fetch(symbol: &str, range: Range) -> Result<Series, String> {
    let (r, interval) = range.query();
    let path = format!("v8/finance/chart/{}?range={r}&interval={interval}&includePrePost=false", encode(symbol));
    let mut failures = Vec::new();
    for host in ["query1", "query2"] {
        match get_json(&format!("https://{host}.finance.yahoo.com/{path}")) {
            Ok(json) => return parse(symbol, &json),
            // A clear "no such symbol" is the answer; asking the other host would only repeat it.
            Err(Failure { passing: false, message }) => return Err(format!("{SOURCE}: {message}")),
            Err(Failure { message, .. }) => failures.push(format!("{host}: {message}")),
        }
    }
    Err(format!("{SOURCE} failed on both hosts ({})", failures.join("; ")))
}

struct Failure {
    /// Network trouble, rate limits and server errors may pass; another host or a retry can help.
    passing: bool,
    message: String,
}

fn get_json(url: &str) -> Result<Value, Failure> {
    let passing = |message: String| Failure { passing: true, message };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent.get(url).header("User-Agent", USER_AGENT).call().map_err(|e| passing(format!("network error: {e}")))?;
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_string().map_err(|e| passing(format!("network error: {e}")))?;
    // Yahoo puts its reason (e.g. unknown symbol) in a JSON body even on 404, so read that first.
    let json: Option<Value> = serde_json::from_str(&body).ok();
    if !(200..300).contains(&status) {
        let reason = json
            .as_ref()
            .and_then(|j| j["chart"]["error"]["description"].as_str().map(String::from))
            .unwrap_or_else(|| body.trim().chars().take(120).collect());
        let passing = status == 429 || status >= 500;
        return Err(Failure { passing, message: format!("HTTP {status}: {reason}") });
    }
    json.ok_or_else(|| passing("response was not JSON".into()))
}

fn parse(symbol: &str, json: &Value) -> Result<Series, String> {
    let chart = &json["chart"];
    if let Some(desc) = chart["error"]["description"].as_str() {
        return Err(format!("{SOURCE}: {desc}"));
    }
    let result = &chart["result"][0];
    let meta = &result["meta"];
    let text = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);

    let times = result["timestamp"].as_array().cloned().unwrap_or_default();
    let quote = &result["indicators"]["quote"][0];
    let column = |key: &str, i: usize| quote[key][i].as_f64();
    // Yahoo leaves nulls for bars with no trades; those are dropped, not guessed.
    let candles: Vec<Candle> = times
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            Some(Candle {
                time: t.as_i64()?,
                open: column("open", i)?,
                high: column("high", i)?,
                low: column("low", i)?,
                close: column("close", i)?,
                volume: column("volume", i).unwrap_or(0.0),
            })
        })
        .collect();
    if candles.is_empty() {
        return Err(format!("{SOURCE} returned no price history for {symbol}"));
    }

    Ok(Series {
        symbol: text(&meta["symbol"]).unwrap_or_else(|| symbol.to_uppercase()),
        name: text(&meta["longName"]).or_else(|| text(&meta["shortName"])),
        exchange: text(&meta["fullExchangeName"]).or_else(|| text(&meta["exchangeName"])),
        currency: text(&meta["currency"]),
        tz: text(&meta["exchangeTimezoneName"]).and_then(|z| z.parse().ok()),
        price: meta["regularMarketPrice"].as_f64(),
        price_time: meta["regularMarketTime"].as_i64(),
        base: meta["chartPreviousClose"].as_f64().or_else(|| meta["previousClose"].as_f64()),
        candles,
    })
}

/// Percent-encodes a ticker for the URL path; tickers can contain `^`, `=` and `&`.
fn encode(symbol: &str) -> String {
    symbol
        .trim()
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yahoo_shape_and_drops_null_bars() {
        let json: Value = serde_json::from_str(
            r#"{"chart":{"error":null,"result":[{
                "meta":{"symbol":"AAPL","longName":"Apple Inc.","currency":"USD",
                        "exchangeTimezoneName":"America/New_York","regularMarketPrice":12.0,"chartPreviousClose":10.0},
                "timestamp":[100,200,300],
                "indicators":{"quote":[{"open":[10,null,11],"high":[11,null,12.5],"low":[9.5,null,10.5],
                                        "close":[10.5,null,12],"volume":[1000,null,null]}]}}]}}"#,
        )
        .unwrap();
        let s = parse("aapl", &json).unwrap();
        assert_eq!(s.candles.len(), 2);
        assert_eq!(s.candles[1], Candle { time: 300, open: 11.0, high: 12.5, low: 10.5, close: 12.0, volume: 0.0 });
        assert_eq!(s.tz, Some(chrono_tz::America::New_York));
        let (abs, pct) = s.change().unwrap();
        assert!((abs - 2.0).abs() < 1e-9 && (pct - 20.0).abs() < 1e-9);
    }

    #[test]
    fn reports_yahoo_errors() {
        let json: Value =
            serde_json::from_str(r#"{"chart":{"result":null,"error":{"code":"Not Found","description":"No data found, symbol may be delisted"}}}"#)
                .unwrap();
        let err = parse("XXXX", &json).err().expect("an error");
        assert!(err.contains("delisted"));
    }

    #[test]
    fn range_parsing() {
        assert_eq!(Range::parse("1y"), Some(Range::Year));
        assert_eq!(Range::parse("max"), Some(Range::Max));
        assert_eq!(Range::parse("1w"), Some(Range::Week));
        assert_eq!(Range::parse("2y"), None);
    }
}
