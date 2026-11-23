use std::fmt;

pub enum Error {
    /// Network failure before any response arrived.
    Http(String),
    /// The server answered with a non-2xx status.
    Status { code: u16, body: String },
    /// The response arrived but did not have the shape we expected.
    Parse(String),
    /// The source answered but has no data for this symbol.
    NotFound(String),
    /// The source needs an API key and its environment variable is not set.
    MissingKey(&'static str),
    /// The source rejected the request (bad key, rate limit, plan limit, ...).
    Rejected(String),
    /// Every source for a market failed; one entry per source, in the order tried.
    AllFailed(Vec<(&'static str, Error)>),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Http(msg) => write!(f, "network error: {msg}"),
            Error::Status { code, body } => write!(f, "HTTP {code}: {body}"),
            Error::Parse(msg) => write!(f, "unexpected response: {msg}"),
            Error::NotFound(symbol) => write!(f, "no data for {symbol}"),
            Error::MissingKey(var) => write!(f, "skipped, set {var} to enable"),
            Error::Rejected(msg) => write!(f, "rejected: {msg}"),
            Error::AllFailed(failures) => {
                write!(f, "every source failed:")?;
                for (source, err) in failures {
                    write!(f, "\n  {source}: {err}")?;
                }
                Ok(())
            }
        }
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
