# Ralph

A finance terminal that runs in your shell. You type slash commands at a prompt, like you would in Claude Code, and get back stock quotes, charts, metal prices and news, plus a live board of the world's exchanges on a spinning braille globe.

Everything comes from free sources. You don't need an account or an API key to start.

## What it does

| Command | |
|---|---|
| `/market` | Full-screen board of world exchanges: open, lunch break or closed, local times, countdown to the next open or close, and a globe with day and night. |
| `/quote <market> <symbol>` | Latest price, e.g. `/quote india RELIANCE`, `/quote japan 7203`, `/quote us AAPL`. |
| `/markets` | The 14 markets and an example symbol for each. |
| `/chart <symbol> [1d\|5d\|1m\|6m\|1y\|5y\|max]` | Price chart in the terminal. Uses Yahoo symbols: `AAPL`, `RELIANCE.NS`, `^GSPC`. |
| `/metals` | Gold, silver, platinum, palladium and copper on one screen. |
| `/gold`, `/silver`, `/platinum`, `/palladium`, `/copper` | The price from every source side by side. Add `news` for recent headlines, e.g. `/gold news`. |
| `/theme [name]` | Alien Green (default), Kindergarten or Pure Black. |
| `/help`, `/clear`, `/exit` | |

Markets: United States, India, China, Japan, Hong Kong, United Kingdom, Europe (Euronext, Xetra), South Korea, Taiwan, Canada, Australia, Brazil, Saudi Arabia, Switzerland.

Plain text that isn't a command gets an error for now. No AI model is connected yet.

## Install

You need Rust (edition 2024, so 1.85 or newer).

```sh
git clone https://github.com/IshanKhambhaliya/ralph.git
cd ralph
cargo install --path .
ralph
```

Your theme choice is saved in `~/.config/ralph/config` (or under `$XDG_CONFIG_HOME`).

## Where the data comes from

Each market tries its sources in order and uses the first that answers. If they all fail, Ralph shows every source and why it failed. It never shows yesterday's price as today's, and it never fills in a gap with a guess.

- **No key:** Yahoo Finance, Tencent, Naver (Korea), TWSE (Taiwan), brapi.dev (Brazil), gold-api.com, Swissquote, and the Google News, FXStreet and Mining.com RSS feeds.
- **Optional free keys:** set any of these and Ralph adds that source to the fallback chain.
  - `FINNHUB_API_KEY`
  - `TWELVE_DATA_API_KEY`
  - `ALPHA_VANTAGE_API_KEY`
  - `EODHD_API_KEY`
  - `ALPACA_API_KEY_ID` and `ALPACA_API_SECRET_KEY`
  - `BRAPI_TOKEN`

  The keyed sources are written but haven't yet been tested with real keys.

Every metal price is labelled with what it is: spot, futures (NYMEX/COMEX), or bid/ask. Copper is in USD per pound.

## Limits

- **Personal use only.** Most of these are unofficial or public-website feeds, not licensed market data. Don't build a product on them.
- **Prices may be delayed.** Depending on the source and exchange, prices may be real-time or delayed by 15 minutes or more.
- **Yahoo rate limits.** Yahoo often answers with HTTP 429. When it does, `/chart` fails and says so. Charts have no second source yet.
- **Holidays.** The `/market` board knows regular trading hours but not public holidays.

## Development

```sh
cargo test                                         # offline tests
cargo test live_quotes -- --ignored --nocapture    # hits every market over the network
cargo test live_history -- --ignored --nocapture   # hits the chart source
```

`src/market/` has one folder per market, plus `global/` for sources that cover many markets. `src/metals/` holds metal prices and news. The UI lives in the other files under `src/`. `.claude/skills/` has notes for working on each part, including a script that checks every data source.

The land map for the globe is built from [Natural Earth](https://www.naturalearthdata.com/) (public domain) by `tools/gen_land_mask.py`.

## License

[PolyForm Noncommercial 1.0.0](LICENSE.md). The source is open: read it, run it, change it and share it for personal, hobby, research, education or nonprofit use. Commercial use needs separate permission, so open an issue to ask.

The data sources have their own terms. This license covers Ralph's code, not the data it fetches.
