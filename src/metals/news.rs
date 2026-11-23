//! Headlines about one metal, merged from keyless RSS feeds and sorted newest first.

use std::thread;

use chrono::{DateTime, Utc};

use super::http::{self, Error};
use super::rss;
use super::Metal;

/// Headlines shown per request; enough to scan, few enough to fit a screen.
pub const LIMIT: usize = 8;

pub struct Headline {
    pub title: String,
    pub publisher: String,
    pub published: Option<DateTime<Utc>>,
}

/// Every feed is filtered to headlines that name the metal: FXStreet and Mining.com carry every topic,
/// and Google's search also returns loosely related pages (another metal's price, general markets).
struct Feed {
    name: &'static str,
    url: fn(&Metal) -> String,
}

const FEEDS: &[Feed] = &[
    Feed { name: "Google News", url: google_url },
    Feed { name: "FXStreet", url: |_| "https://www.fxstreet.com/rss/news".into() },
    Feed { name: "Mining.com", url: |_| "https://www.mining.com/feed/".into() },
];

/// Google News search: "<metal> price" over the past week.
fn google_url(metal: &Metal) -> String {
    format!(
        "https://news.google.com/rss/search?q={}+price+when:7d&hl=en-US&gl=US&ceid=US:en",
        metal.name.to_lowercase()
    )
}

/// Up to `LIMIT` headlines, plus every feed that failed and why.
pub fn headlines(metal: &Metal) -> (Vec<Headline>, Vec<(&'static str, Error)>) {
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = FEEDS.iter().map(|feed| (feed, s.spawn(|| fetch(feed, metal)))).collect();
        handles
            .into_iter()
            .map(|(feed, h)| (feed.name, h.join().unwrap_or_else(|_| Err(Error::Parse("fetch thread panicked".into())))))
            .collect()
    });

    let mut all = Vec::new();
    let mut failures = Vec::new();
    for (name, result) in results {
        match result {
            Ok(headlines) => all.extend(headlines),
            Err(err) => failures.push((name, err)),
        }
    }
    (newest_unique(all), failures)
}

fn fetch(feed: &Feed, metal: &Metal) -> Result<Vec<Headline>, Error> {
    let body = http::get(&(feed.url)(metal))?;
    let xml = String::from_utf8_lossy(&body);
    let items = rss::items(&xml);
    if items.is_empty() {
        return Err(Error::Parse("no <item> entries in the feed".into()));
    }
    Ok(items
        .into_iter()
        .filter(|item| mentions(&item.title, metal.keywords))
        .map(|item| {
            let publisher = item.source.unwrap_or_else(|| feed.name.to_string());
            // Google appends " - Publisher" to every title; the publisher is shown separately.
            let title = match item.title.strip_suffix(&format!(" - {publisher}")) {
                Some(stripped) => stripped.to_string(),
                None => item.title,
            };
            let published = item
                .pub_date
                .and_then(|d| DateTime::parse_from_rfc2822(&d).ok())
                .map(|d| d.with_timezone(&Utc));
            Headline { title, publisher, published }
        })
        .collect())
}

/// Whole-word match, so "gold" finds "Gold's rally" and "XAU/USD" but not "Goldman Sachs".
fn mentions(title: &str, keywords: &[&str]) -> bool {
    title
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| keywords.iter().any(|k| word.eq_ignore_ascii_case(k)))
}

/// Newest first (undated last), the same story from two feeds kept once, cut to `LIMIT`.
fn newest_unique(mut all: Vec<Headline>) -> Vec<Headline> {
    all.sort_by_key(|h| std::cmp::Reverse(h.published));
    let mut seen = std::collections::HashSet::new();
    all.retain(|h| {
        let key: String = h.title.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        seen.insert(key)
    });
    all.truncate(LIMIT);
    all
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::{Headline, mentions, newest_unique};

    #[test]
    fn matches_whole_words_only() {
        let gold = &["gold", "xau"];
        assert!(mentions("Gold's rally stalls", gold));
        assert!(mentions("XAU/USD rebounds over 3%", gold));
        assert!(!mentions("Goldman Sachs raises targets", gold));
    }

    #[test]
    fn sorts_newest_first_and_drops_repeats() {
        let h = |title: &str, hour: Option<u32>| Headline {
            title: title.into(),
            publisher: "x".into(),
            published: hour.map(|h| Utc.with_ymd_and_hms(2026, 11, 23, h, 0, 0).unwrap()),
        };
        let out = newest_unique(vec![h("Old", Some(1)), h("Undated", None), h("New", Some(9)), h("new.", Some(2))]);
        let titles: Vec<&str> = out.iter().map(|h| h.title.as_str()).collect();
        assert_eq!(titles, ["New", "Old", "Undated"]);
    }
}
