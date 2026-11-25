#!/usr/bin/env bash
# Checks every catalogued free data source: prints HTTP status, response size and the start of the body.
# Usage: probe.sh [filter]   e.g. probe.sh metals   (matches the group or the name)
set -u
UA="Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36"
FILTER="${1:-}"

probe() { # group name url [extra curl args...]
  local group=$1 name=$2 url=$3; shift 3
  [[ -n "$FILTER" && "$group $name" != *"$FILTER"* ]] && return
  local out code
  out=$(curl -sS -m 15 -A "$UA" "$@" -w $'\n%{http_code} %{size_download}B' "$url" 2>&1)
  code=$(tail -n1 <<<"$out")
  printf '%-8s %-14s %s  ' "$group" "$name" "$code"
  # Body without the status line. Tencent answers in GBK; convert only what is not valid UTF-8.
  local body
  body=$(sed '$d' <<<"$out")
  if ! iconv -f UTF-8 -t UTF-8 <<<"$body" >/dev/null 2>&1; then
    body=$(iconv -f GBK -t UTF-8 <<<"$body" 2>/dev/null || printf '%s' "$body")
  fi
  printf '%s\n' "$(tr -s '\n\t ' ' ' <<<"$body" | cut -c1-90)"
}

probe stocks yahoo       "https://query1.finance.yahoo.com/v8/finance/chart/AAPL?interval=1d&range=1d"
probe stocks yahoo-q2    "https://query2.finance.yahoo.com/v8/finance/chart/RELIANCE.NS?interval=1d&range=1d"
probe stocks tencent     "https://qt.gtimg.cn/q=sh600519,hk00700,usAAPL"
probe stocks naver       "https://polling.finance.naver.com/api/realtime/domestic/stock/005930"
probe stocks twse        "https://mis.twse.com.tw/stock/api/getStockInfo.jsp?ex_ch=tse_2330.tw%7Cotc_2330.tw"
probe stocks brapi       "https://brapi.dev/api/quote/PETR4"
probe metals gold-api    "https://api.gold-api.com/price/XAU"
probe metals swissquote  "https://forex-data-feed.swissquote.com/public-quotes/bboquotes/instrument/XAU/USD"
probe metals tencent-hf  "https://qt.gtimg.cn/q=hf_XAU,hf_XAG,hf_XPT,hf_XPD,hf_HG"
probe news   google      "https://news.google.com/rss/search?q=gold+price+when:1d&hl=en-US&gl=US&ceid=US:en"
probe news   fxstreet    "https://www.fxstreet.com/rss/news"
probe news   mining      "https://www.mining.com/feed/"
