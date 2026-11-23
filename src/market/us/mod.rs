//! United States (NYSE, Nasdaq). The only market with real-time data on free plans.
//! Real-time: Finnhub and Alpaca (IEX feed), both need a free key. Keyless: Tencent, Yahoo.

mod alpaca;

use super::global::{finnhub, tencent, twelve_data, yahoo};
use super::{Error, Market, Quote, first_ok, normalize};

pub const MARKET: Market = Market { id: "us", name: "United States (NYSE, Nasdaq)", example: "AAPL", fetch };

fn fetch(symbol: &str) -> Result<Quote, Error> {
    let s = normalize(symbol);
    first_ok(&[
        (finnhub::SOURCE, &|| finnhub::quote(&s)),
        (alpaca::SOURCE, &|| alpaca::quote(&s)),
        (tencent::SOURCE, &|| tencent::quote(&format!("us{s}"), &s, "USD", "New York")),
        (yahoo::SOURCE, &|| yahoo::quote(&s)),
        (twelve_data::SOURCE, &|| twelve_data::quote(&s, None)),
    ])
}
