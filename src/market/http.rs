use std::sync::OnceLock;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;

use super::Error;

/// Several free endpoints refuse requests that do not look like a browser.
const USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

/// Longest error body we echo back; enough to read the reason, short enough for one screen.
const BODY_EXCERPT: usize = 200;

fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            // Read error bodies ourselves so the user sees the server's reason, not just a code.
            .http_status_as_error(false)
            .build()
            .into()
    })
}

/// GETs `url` and returns the raw body bytes, turning non-2xx answers into `Error::Status`.
pub fn get_bytes(url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>, Error> {
    let (status, body) = get_response(url, headers)?;
    if !(200..300).contains(&status) {
        return Err(Error::Status { code: status, body: excerpt(&body) });
    }
    Ok(body)
}

/// GETs `url` and returns status and body whatever the status, for sources that explain errors in the body.
pub fn get_response(url: &str, headers: &[(&str, &str)]) -> Result<(u16, Vec<u8>), Error> {
    let mut request = agent().get(url).header("User-Agent", USER_AGENT);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut response = request.call().map_err(|e| Error::Http(e.to_string()))?;
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_vec().map_err(|e| Error::Http(e.to_string()))?;
    Ok((status, body))
}

/// The start of a body, for error messages.
pub fn excerpt(body: &[u8]) -> String {
    String::from_utf8_lossy(body).trim().chars().take(BODY_EXCERPT).collect()
}

pub fn get_json(url: &str, headers: &[(&str, &str)]) -> Result<Value, Error> {
    let body = get_bytes(url, headers)?;
    serde_json::from_slice(&body).map_err(|e| Error::Parse(format!("not JSON ({e})")))
}

/// Value of an API-key environment variable, or `MissingKey` naming it.
pub fn api_key(var: &'static str) -> Result<String, Error> {
    match std::env::var(var) {
        Ok(key) if !key.trim().is_empty() => Ok(key.trim().to_string()),
        _ => Err(Error::MissingKey(var)),
    }
}

/// Reads a number that sources send either as JSON number or as text, possibly with thousands separators.
pub fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.replace(',', "").trim_end_matches('%').parse().ok(),
        _ => None,
    }
}

pub fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// Percent-encodes a ticker for a URL query or path; tickers can contain `.`, `^`, `&` and `=`.
pub fn encode(symbol: &str) -> String {
    symbol
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
