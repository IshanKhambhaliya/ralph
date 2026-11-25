---
name: ralph-data
description: How Ralph's market data layer is built and how to change it safely. Use for any data work in this repo: stock quotes (/quote, src/market), price history for /chart (market::history), metal prices and news (/gold, /metals, src/metals), adding a market, metal or data source, choosing free APIs, and checking a source against the live network before saying it works.
---

# Ralph data

Ralph is a Rust terminal finance app (see the `ralph-ui` skill for the UI side). The data layer fetches prices, price history and news from **free** sources and hands typed results to the UI.

Stack:
- `ureq` 3 (blocking, with `http_status_as_error(false)` so we can read error bodies)
- `serde_json`, `encoding_rs` (Tencent answers in GBK), `chrono` / `chrono-tz`
- no async, and no new crates unless you really need them

Put cargo on PATH with `. "$HOME/.cargo/env"`.

## Ground rules

- **Be loud about failures, and never do bluff work.** This is an organisation rule.
  - Never fake, guess or carry forward a price. If a feed says 0 or "-" (no trade yet), return an error. Don't substitute yesterday's close.
  - Every failed source must reach the user with its reason, through `Error::AllFailed` or a separate `Entry::Error`. Never drop a failure silently.
  - Label what a number *is*: spot, futures, bid/ask, delayed, end-of-day. Label units too, e.g. copper is USD/lb (Tencent sends cents, so convert).
- **Free only.** Prefer keyless sources first, then free-key sources, which are skipped with `Error::MissingKey(VAR)` when the env var is unset. Never hard-code a key, and never ship a source that needs payment.
- **Probe before you code, then run it before you claim it works.** `curl` the endpoint first (see `scripts/probe.sh`), and save a real response as a test fixture. Before reporting, run the ignored live test. If a source has never answered (no key, no account), say "written but never run" in your report.
- **Coordination: two agents share this repo.**
  - Yours: `src/market/` (quotes and history) and `src/metals/`.
  - Theirs: UI files (`*_view.rs`, `chart.rs`, `globe.rs`, `theme*.rs`, `ui.rs`) belong to the UI agent (skill `ralph-ui`). Don't edit them. When the UI needs a change because of yours, message the UI agent: `ListAgents`, then `SendMessage`, and state the exact change needed.
  - Shared: `main.rs` and `commands.rs`. Re-read them immediately before editing, and keep your edits to adding command arms and `mod` lines.
  - Commit your own work separately, and only when the user asks.
- **Personal use only.** Yahoo, Tencent, Naver, TWSE MIS, Swissquote and Google News RSS are unofficial or public-website feeds. Say so whenever data could be shown to other people.

## Map of the data code

| Path | What it owns |
|---|---|
| `src/market/mod.rs` | `Quote`, `Market` (id, name, example, `fetch`), `MARKETS`, `find()`, `first_ok()` (tries sources in order and collects failures), ignored `live_quotes` test. |
| `src/market/error.rs` | `Error`: Http / Status / Parse / NotFound / MissingKey / Rejected / AllFailed. Its `Display` is what users read. |
| `src/market/http.rs` | Shared agent (10 s timeout, browser UA). `get_bytes`, `get_json`, `get_response` (status + body when the error is in the body), `api_key`, `number` (handles `"1,234"` and `"1.5%"`), `text`, `encode`. |
| `src/market/history.rs` | `/chart` candles: `Range`, `Candle`, `Series`, `fetch()`. Yahoo only, tries host query1 then query2; ignored `live_history` test. |
| `src/market/global/` | Sources that cover many markets: `yahoo`, `tencent` (CN/HK/US), `finnhub`, `twelve_data`, `alpha_vantage`, `eodhd`, plus `utc()`. |
| `src/market/<market>/mod.rs` | One folder per market: maps the user's ticker to each source's spelling and lists sources in priority order. Native sources sit beside it: `us/alpaca.rs`, `korea/naver.rs`, `taiwan/twse.rs`, `brazil/brapi.rs`. |
| `src/metals/mod.rs` | `Metal` (command, code, unit, Tencent code and kind, Swissquote code, news keywords), `METALS`, `prices()` (all sources in parallel), `board()` (Tencent batch, then gold-api fallback). |
| `src/metals/{gold_api,tencent,swissquote}.rs` | One file per price source. |
| `src/metals/news.rs`, `rss.rs` | `FEEDS`, whole-word metal filter, newest first, de-duplicated, `LIMIT` 8. `rss.rs` is a small RSS 2.0 reader (CDATA, entities); there's no XML crate. |
| `src/metals/report.rs` | Turns results into chat `Entry`s. This is the one place data code formats for the UI, using only `Entry::System` and `Entry::Error`, never colours. |

## Source catalogue (last probed 2026-11-24)

**Working, keyless**

| Source | Endpoint | Covers | Notes |
|---|---|---|---|
| Yahoo chart | `query1/2.finance.yahoo.com/v8/finance/chart/{sym}` | All markets (suffixes `.NS .L .T .HK .DE .PA .TO .AX .SR .SW .SA .KS .TW`), history | **Often HTTP 429.** The crumb endpoint is throttled too. Never the only source if avoidable. |
| Tencent | `qt.gtimg.cn/q=sh600519,hk00700,usAAPL` · `hf_XAU,hf_XAG,hf_XPT,hf_XPD,hf_HG` | CN/HK/US stocks, metals | GBK, `~`-separated for stocks, comma-separated for `hf_`. Miss: `v_pv_none_match`. Times are Beijing time. |
| Naver | `polling.finance.naver.com/api/realtime/domestic/stock/{code}` | KOSPI/KOSDAQ | `delayTime: 0`. Prices are strings with commas. |
| TWSE MIS | `mis.twse.com.tw/stock/api/getStockInfo.jsp?ex_ch=tse_{c}.tw\|otc_{c}.tw` | TWSE + TPEx | `z` is `-` when there's no trade in the interval; then use `pz`. |
| brapi.dev | `brapi.dev/api/quote/{sym}` | B3 | PETR4, VALE3, ITUB4 and MGLU3 work without a token; anything else returns 401, which maps to `MissingKey(BRAPI_TOKEN)`. |
| gold-api.com | `api.gold-api.com/price/{XAU\|XAG\|XPT\|XPD\|HG}[/CUR]` | Metals spot | `/XAU/INR` converts the international spot price; it does **not** include Indian duty or GST. |
| Swissquote | `forex-data-feed.swissquote.com/public-quotes/bboquotes/instrument/{XAU}/USD` | Au, Ag, Pt, Pd bid/ask | No copper. Use the `prime` spread profile. |
| Google News RSS | `news.google.com/rss/search?q=gold+price+when:7d&hl=en-US&gl=US&ceid=US:en` | News | Titles end with ` - Publisher`. Returns loosely related pages, so always keyword-filter. Links are about 200 characters. |
| FXStreet / Mining.com RSS | `fxstreet.com/rss/news`, `mining.com/feed/` | News | All topics, so keyword-filter. |

**Free key** (env var): Finnhub `FINNHUB_API_KEY` (real-time US only), Alpaca `ALPACA_API_KEY_ID` + `ALPACA_API_SECRET_KEY` (IEX feed), Twelve Data `TWELVE_DATA_API_KEY`, Alpha Vantage `ALPHA_VANTAGE_API_KEY` (25/day), EODHD `EODHD_API_KEY` (20/day). As of 2026-11-24 these have **never been run with real keys**. Only the demo-key responses were checked with curl.

**Dead or blocked, don't retry without a reason:**
- NSE site API (Akamai "Access Denied")
- Stooq CSV (page gone)
- Eastmoney push2 (empty / 502)
- metals.live (timeout)
- goldprice.org (403)
- LBMA JSON (Cloudflare)
- Kitco RSS (redirects to HTML)
- GDELT (1 request per 5 s; too slow for interactive use)
- Yahoo RSS (429)

**Not built, needs an account:** Angel One SmartAPI (India real-time; PIN + TOTP), KIS (Korea), Futu OpenD (Hong Kong, a local gateway process). J-Quants was skipped because its free plan is 12 weeks delayed.

## Recipes

**Add a source.**
1. `curl` it: try a hit, an unknown symbol, and the response with no key or a bad key.
2. Write `<source>.rs` with a doc comment saying what it is, whether a key is needed, its limits, and whether it is official.
3. Return `Quote`/`Price` or a specific `Error`. Map the source's quirks (HTTP 200 with an error body, all-zero values for a miss, `"NA"`) to errors.
4. Add a unit test from the real captured response.
5. Add the source to the market's or metal's list in priority order: real-time keyless first, then real-time keyed, then delayed.

**Add a market.**
1. Create `src/market/<id>/mod.rs` with `MARKET` and a `fetch` that normalises the ticker and calls `first_ok` with each source's spelling.
2. Register it in `MARKETS`.
3. Pick its example ticker so that `live_quotes` checks it.

**Add a metal.**
1. Add an entry to `METALS` (Tencent `hf_` code and what it is, Swissquote code or `None`, keywords).
2. Add a command to `commands.rs`. The `main.rs` arm already matches every metal through `metals::find`.

**Hand an API to the UI.** Keep it in `src/market` or `src/metals`. Return `Result<T, Error>`, with types the UI can render without knowing where the data came from. Then message the UI agent the exact import and call change.

## Verify before you say it works

1. `cargo build` with no warnings from your files, `cargo clippy`, and `cargo test`.
2. Live: `cargo test live_quotes -- --ignored --nocapture` and `cargo test live_history -- --ignored --nocapture`. These print one line per market or symbol and fail if any of them fails. Yahoo 429s make these flaky. When that happens, report the 429; don't hide it.
3. Spot-check endpoints with `scripts/probe.sh` (in this skill's folder). It prints the status code and the start of the body for every catalogued source.
4. Check the commands in the real binary with the `ralph-ui` skill's `scripts/screen.py`. Always pass `--config` pointing at a scratch directory, and use `wait:6` or more after network commands.
5. Cross-check numbers across sources (for example gold from three sources within a few dollars). A lone outlier, or a change of 0.00%, needs a second source before you trust it.
6. Report: what returned live data, what failed and why, what was written but never run, and what is delayed rather than real-time.
