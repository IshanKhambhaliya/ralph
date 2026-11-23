use std::fmt;
use std::sync::OnceLock;
use std::time::Duration;

use ureq::Agent;

/// Same browser-like agent the quotes code uses; several of these feeds refuse obvious scripts.
const USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

/// Longest error body we echo back; enough to read the reason, short enough for one screen.
const BODY_EXCERPT: usize = 160;

#[derive(Debug)]
pub enum Error {
    Http(String),
    Status { code: u16, body: String },
    Parse(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Http(msg) => write!(f, "network error: {msg}"),
            Error::Status { code, body } => write!(f, "HTTP {code}: {body}"),
            Error::Parse(msg) => write!(f, "unexpected response: {msg}"),
        }
    }
}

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

/// GETs `url` and returns the body bytes, turning non-2xx answers into `Error::Status`.
pub fn get(url: &str) -> Result<Vec<u8>, Error> {
    let mut response = agent().get(url).header("User-Agent", USER_AGENT).call().map_err(|e| Error::Http(e.to_string()))?;
    let status = response.status().as_u16();
    // RSS feeds run past ureq's 10 MB default only if something is badly wrong; 5 MB is plenty.
    let body = response
        .body_mut()
        .with_config()
        .limit(5 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| Error::Http(e.to_string()))?;
    if !(200..300).contains(&status) {
        let text = String::from_utf8_lossy(&body);
        let excerpt: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(BODY_EXCERPT).collect();
        return Err(Error::Status { code: status, body: excerpt });
    }
    Ok(body)
}

pub fn get_json(url: &str) -> Result<serde_json::Value, Error> {
    serde_json::from_slice(&get(url)?).map_err(|e| Error::Parse(format!("not JSON ({e})")))
}
