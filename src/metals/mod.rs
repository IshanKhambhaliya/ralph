//! Precious and industrial metal prices plus related news, all from keyless public sources.
//!
//! Prices: gold-api.com (spot), Tencent Finance (London spot or US futures, with change %),
//! Swissquote (live bid/ask). Every source is asked; each answer or failure is shown, labelled.
//! News: Google News search, FXStreet and Mining.com RSS, filtered to the metal.

mod gold_api;
mod http;
pub mod news;
pub mod report;
mod rss;
mod swissquote;
mod tencent;

use std::thread;

use chrono::{DateTime, Utc};

pub use http::Error;

pub struct Metal {
    /// Slash command, e.g. `/gold`.
    pub command: &'static str,
    pub name: &'static str,
    /// ISO 4217-style metal code (XAU, XAG, ...), or the COMEX code for copper.
    pub code: &'static str,
    pub unit: &'static str,
    /// Tencent's code and what that instrument is; spot and futures differ by a few dollars.
    tencent: (&'static str, &'static str),
    /// Swissquote has no copper.
    swissquote: Option<&'static str>,
    /// Whole words that mark a headline as being about this metal.
    keywords: &'static [&'static str],
}

pub const METALS: &[Metal] = &[
    Metal {
        command: "/gold",
        name: "Gold",
        code: "XAU",
        unit: "USD per troy ounce",
        tencent: ("hf_XAU", "London spot"),
        swissquote: Some("XAU"),
        keywords: &["gold", "xau", "bullion"],
    },
    Metal {
        command: "/silver",
        name: "Silver",
        code: "XAG",
        unit: "USD per troy ounce",
        tencent: ("hf_XAG", "London spot"),
        swissquote: Some("XAG"),
        keywords: &["silver", "xag"],
    },
    Metal {
        command: "/platinum",
        name: "Platinum",
        code: "XPT",
        unit: "USD per troy ounce",
        tencent: ("hf_XPT", "NYMEX futures"),
        swissquote: Some("XPT"),
        keywords: &["platinum", "xpt"],
    },
    Metal {
        command: "/palladium",
        name: "Palladium",
        code: "XPD",
        unit: "USD per troy ounce",
        tencent: ("hf_XPD", "NYMEX futures"),
        swissquote: Some("XPD"),
        keywords: &["palladium", "xpd"],
    },
    Metal {
        command: "/copper",
        name: "Copper",
        code: "HG",
        unit: "USD per pound",
        tencent: ("hf_HG", "COMEX futures"),
        swissquote: None,
        keywords: &["copper"],
    },
];

pub fn find(command: &str) -> Option<&'static Metal> {
    METALS.iter().find(|m| m.command.eq_ignore_ascii_case(command))
}

/// One source's price for a metal.
pub struct Price {
    pub source: &'static str,
    /// What the number is: "spot", "London spot", "NYMEX futures", "bid / ask".
    pub kind: &'static str,
    pub price: f64,
    /// Set for bid/ask sources, where `price` is the bid.
    pub ask: Option<f64>,
    /// Against the previous day's close.
    pub change_percent: Option<f64>,
    pub high: Option<f64>,
    pub low: Option<f64>,
    pub time: Option<DateTime<Utc>>,
}

/// Asks every source at once. Results keep source order; failures are kept, not dropped.
pub fn prices(metal: &Metal) -> Vec<(&'static str, Result<Price, Error>)> {
    thread::scope(|s| {
        let gold_api = s.spawn(|| gold_api::price(metal.code));
        let tencent = s.spawn(|| tencent::prices(&[metal.tencent]).remove(0));
        let swissquote = metal.swissquote.map(|code| s.spawn(move || swissquote::price(code)));
        let mut results = vec![
            (gold_api::SOURCE, joined(gold_api.join())),
            (tencent::SOURCE, joined(tencent.join())),
        ];
        if let Some(handle) = swissquote {
            results.push((swissquote::SOURCE, joined(handle.join())));
        }
        results
    })
}

/// One price per metal for `/metals`: Tencent for all five in one request (it has change %),
/// then gold-api.com for any metal Tencent could not answer. The error names both failures.
pub fn board() -> Vec<(&'static Metal, Result<Price, String>)> {
    let instruments: Vec<_> = METALS.iter().map(|m| m.tencent).collect();
    let tencent = tencent::prices(&instruments);
    METALS
        .iter()
        .zip(tencent)
        .map(|(metal, result)| {
            let result = result.or_else(|tencent_err| {
                gold_api::price(metal.code)
                    .map_err(|gold_err| format!("{}: {tencent_err}; {}: {gold_err}", tencent::SOURCE, gold_api::SOURCE))
            });
            (metal, result)
        })
        .collect()
}

/// A panicked fetch thread is a bug, but it should read as a failed source, not take Ralf down.
fn joined(result: thread::Result<Result<Price, Error>>) -> Result<Price, Error> {
    result.unwrap_or_else(|_| Err(Error::Parse("fetch thread panicked".into())))
}
