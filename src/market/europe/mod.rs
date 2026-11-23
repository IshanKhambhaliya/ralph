//! Continental Europe (Euronext, Xetra). Europe spans several exchanges, so tickers carry
//! Yahoo's exchange suffix, e.g. `MC.PA` (Paris) or `SAP.DE` (Xetra). No free real-time source exists.

use super::global::{eodhd, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market {
    id: "europe",
    name: "Europe (Euronext, Xetra): add .PA .AS .BR .LS .MI .DE",
    example: "SAP.DE",
    fetch,
};

/// Yahoo suffix to EODHD exchange code.
const EXCHANGES: &[(&str, &str)] = &[
    ("PA", "PA"),    // Euronext Paris
    ("AS", "AS"),    // Euronext Amsterdam
    ("BR", "BR"),    // Euronext Brussels
    ("LS", "LS"),    // Euronext Lisbon
    ("MI", "MI"),    // Euronext Milan
    ("DE", "XETRA"), // Xetra
];

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    let exchange = s.rsplit_once('.').and_then(|(code, suffix)| {
        EXCHANGES.iter().find(|(yahoo, _)| *yahoo == suffix).map(|(_, eodhd)| (code, *eodhd))
    });
    let Some((code, eodhd_exchange)) = exchange else {
        return Err(Error::NotFound(format!("{s} (add an exchange suffix: .PA .AS .BR .LS .MI .DE)")));
    };
    first_ok(&[
        (yahoo::SOURCE, &|| yahoo::quote(&s)),
        (eodhd::SOURCE, &|| eodhd::quote(&format!("{code}.{eodhd_exchange}"))),
    ])
}
