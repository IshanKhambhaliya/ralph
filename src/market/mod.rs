//! Live stock quotes from free data sources, one folder per market.
//!
//! Each market tries its sources in order and returns the first quote that comes back.
//! Sources that need an API key are skipped unless the key's environment variable is set.
//! When every source fails, the error lists each one and why, so nothing fails silently.

mod error;
mod http;

pub mod history;

pub mod global;

pub mod australia;
pub mod brazil;
pub mod canada;
pub mod china;
pub mod europe;
pub mod hong_kong;
pub mod india;
pub mod japan;
pub mod korea;
pub mod saudi;
pub mod switzerland;
pub mod taiwan;
pub mod uk;
pub mod us;

pub use error::Error;

pub struct Quote {
    pub symbol: String,
    pub name: Option<String>,
    pub price: f64,
    pub change_percent: Option<f64>,
    pub currency: Option<String>,
    /// Time of the price as the source reports it; sources disagree on format, so it is kept as text.
    pub time: Option<String>,
    pub source: &'static str,
}

pub struct Market {
    pub id: &'static str,
    pub name: &'static str,
    pub example: &'static str,
    pub fetch: fn(&str) -> Result<Quote, Error>,
}

pub const MARKETS: &[Market] = &[
    us::MARKET,
    india::MARKET,
    china::MARKET,
    japan::MARKET,
    hong_kong::MARKET,
    uk::MARKET,
    europe::MARKET,
    korea::MARKET,
    taiwan::MARKET,
    canada::MARKET,
    australia::MARKET,
    brazil::MARKET,
    saudi::MARKET,
    switzerland::MARKET,
];

pub fn find(id: &str) -> Option<&'static Market> {
    MARKETS.iter().find(|m| m.id.eq_ignore_ascii_case(id))
}

type Attempt<'a> = (&'static str, &'a dyn Fn() -> Result<Quote, Error>);

/// Runs each source in order and returns the first quote. Fails with every source's error if none succeed.
fn first_ok(attempts: &[Attempt]) -> Result<Quote, Error> {
    let mut failures = Vec::new();
    for (source, attempt) in attempts {
        match attempt() {
            Ok(quote) => return Ok(quote),
            Err(err) => failures.push((*source, err)),
        }
    }
    Err(Error::AllFailed(failures))
}

/// Upper-cased, trimmed ticker; every source expects upper case.
fn normalize(symbol: &str) -> String {
    symbol.trim().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::MARKETS;

    /// Hits the network: `cargo test live_quotes -- --ignored --nocapture`.
    /// Prints every market's result and fails if any market returned no quote.
    #[test]
    #[ignore]
    fn live_quotes() {
        let mut failed = Vec::new();
        for market in MARKETS {
            match (market.fetch)(market.example) {
                Ok(q) => println!(
                    "OK   {:<10}{:<10}{:>12} {:<4} {:>8} {:<28} {}",
                    market.id,
                    q.symbol,
                    q.price,
                    q.currency.unwrap_or_default(),
                    q.change_percent.map(|p| format!("{p:+.2}%")).unwrap_or_default(),
                    q.time.unwrap_or_default(),
                    q.source,
                ),
                Err(err) => {
                    println!("FAIL {:<10}{}: {err}", market.id, market.example);
                    failed.push(market.id);
                }
            }
        }
        assert!(failed.is_empty(), "no quote for: {failed:?}");
    }
}
