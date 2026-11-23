//! Just enough RSS 2.0 reading for headline feeds: `<item>` blocks with title, date and source.
//! Not a general XML parser; it handles CDATA and the entities news feeds actually use.

pub struct Item {
    pub title: String,
    pub pub_date: Option<String>,
    /// Google News puts the publisher here; plain feeds leave it out.
    pub source: Option<String>,
}

pub fn items(xml: &str) -> Vec<Item> {
    let mut items = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<item>").or_else(|| rest.find("<item ")) {
        let after = &rest[start..];
        let Some(end) = after.find("</item>") else { break };
        let block = &after[..end];
        if let Some(title) = tag(block, "title").map(clean).filter(|t| !t.is_empty()) {
            items.push(Item {
                title,
                pub_date: tag(block, "pubDate").map(clean),
                source: tag(block, "source").map(clean),
            });
        }
        rest = &after[end + "</item>".len()..];
    }
    items
}

/// Raw content of the first `<name ...>content</name>` in `block`.
fn tag<'a>(block: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}");
    let mut from = 0;
    while let Some(i) = block[from..].find(&open) {
        let start = from + i + open.len();
        // `<title` must not match `<titleImage`: the name has to end here.
        match block[start..].chars().next() {
            Some('>' | ' ' | '\t' | '\n' | '\r') => {
                let content = start + block[start..].find('>')? + 1;
                let end = content + block[content..].find(&format!("</{name}>"))?;
                return Some(&block[content..end]);
            }
            _ => from = start,
        }
    }
    None
}

/// Unwraps CDATA, decodes entities and collapses whitespace.
fn clean(raw: &str) -> String {
    let raw = raw.trim();
    let text = match raw.strip_prefix("<![CDATA[").and_then(|r| r.strip_suffix("]]>")) {
        Some(inner) => inner.to_string(),
        None => decode(raw),
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest.find(';').filter(|&end| end <= 10).and_then(|end| {
            let ch = match &rest[1..end] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                e if e.starts_with("#x") || e.starts_with("#X") => char::from_u32(u32::from_str_radix(&e[2..], 16).ok()?)?,
                e if e.starts_with('#') => char::from_u32(e[1..].parse().ok()?)?,
                _ => return None,
            };
            Some((ch, end))
        });
        match decoded {
            Some((ch, end)) => {
                out.push(ch);
                rest = &rest[end + 1..];
            }
            // Not an entity we know: keep the `&` as written.
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::items;

    #[test]
    fn reads_google_news_item() {
        let xml = r#"<rss><channel><title>feed</title><item><title>Gold Rebounds &amp; Rallies - WSJ</title>
            <link>https://news.google.com/rss/articles/abc?oc=5</link><pubDate>Mon, 23 Nov 2026 15:51:23 GMT</pubDate>
            <source url="https://www.wsj.com">WSJ</source></item></channel></rss>"#;
        let items = items(xml);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Gold Rebounds & Rallies - WSJ");
        assert_eq!(items[0].source.as_deref(), Some("WSJ"));
        assert_eq!(items[0].pub_date.as_deref(), Some("Mon, 23 Nov 2026 15:51:23 GMT"));
    }

    #[test]
    fn reads_cdata_and_numeric_entities() {
        let xml = "<item>\n<title><![CDATA[Silver Price Forecast: XAG/USD rebounds]]></title>\n</item>\
                   <item><title>Copper rout threatens Chile&#8217;s budget</title><category>x</category></item>";
        let titles: Vec<String> = items(xml).into_iter().map(|i| i.title).collect();
        assert_eq!(titles, ["Silver Price Forecast: XAG/USD rebounds", "Copper rout threatens Chile\u{2019}s budget"]);
    }

    #[test]
    fn keeps_unknown_ampersands_and_skips_untitled_items() {
        let xml = "<item><title>AT&T &bogus; gold</title></item><item><link>x</link></item>";
        let items = items(xml);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "AT&T &bogus; gold");
    }
}
