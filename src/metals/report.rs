//! Turns metal prices and headlines into chat entries. Failures always get their own error entry.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;

use super::news::{self, Headline};
use super::{Error, METALS, Metal, Price};
use crate::market_view::local_tz;
use crate::ui::Entry;

/// `/gold`, `/silver`, ...: every source's price, one row each.
pub fn prices(metal: &Metal, results: Vec<(&'static str, Result<Price, Error>)>) -> Vec<Entry> {
    let tz = local_tz().unwrap_or(Tz::UTC);
    let now = Utc::now();
    let mut rows = Vec::new();
    let mut failures = Vec::new();
    for (source, result) in results {
        match result {
            Ok(p) => rows.push(price_row(&p, tz, now)),
            Err(err) => failures.push(format!("{source}: {err}")),
        }
    }
    let mut entries = Vec::new();
    if !rows.is_empty() {
        let mut text = format!("{} ({}) · {}\n{}", metal.name, metal.code, metal.unit, rows.join("\n"));
        if rows.len() > 1 {
            text.push_str("\nSources differ slightly: spot vs futures, bid vs last trade.");
        }
        text.push_str(&format!("\n{} news for headlines.", metal.command));
        entries.push(Entry::System(text));
    }
    if !failures.is_empty() {
        let lead = if rows.is_empty() { format!("No {} price, every source failed:", metal.name.to_lowercase()) } else { "Some sources failed:".into() };
        entries.push(Entry::Error(format!("{lead}\n{}", failures.join("\n"))));
    }
    entries
}

fn price_row(p: &Price, tz: Tz, now: DateTime<Utc>) -> String {
    let price = match p.ask {
        Some(ask) => format!("{} / {}", amount(p.price), amount(ask)),
        None => amount(p.price),
    };
    let change = p.change_percent.map(|c| format!("{c:+.2}%")).unwrap_or_default();
    let time = p.time.map(|t| clock(t, tz, now)).unwrap_or_else(|| "time unknown".into());
    let range = match (p.high, p.low) {
        (Some(h), Some(l)) => format!("  day {} – {}", amount(l), amount(h)),
        _ => String::new(),
    };
    format!("{:<13}{:<14}{:>20} {:>8}  {}{range}", p.source, p.kind, price, change, time)
}

/// `/metals`: one line per metal.
pub fn board(results: Vec<(&'static Metal, Result<Price, String>)>) -> Vec<Entry> {
    let tz = local_tz().unwrap_or(Tz::UTC);
    let now = Utc::now();
    let mut rows = vec![format!("{:<11}{:>10} {:>8}  {:<20}{:<28}{}", "Metal", "Price", "Change", "Unit", "What · source", "Time")];
    let mut failures = Vec::new();
    for (metal, result) in results {
        match result {
            Ok(p) => rows.push(format!(
                "{:<11}{:>10} {:>8}  {:<20}{:<28}{}",
                metal.name,
                amount(p.price),
                p.change_percent.map(|c| format!("{c:+.2}%")).unwrap_or_else(|| "—".into()),
                metal.unit.replace("USD per troy ounce", "USD/oz").replace("USD per pound", "USD/lb"),
                format!("{} · {}", p.kind, p.source),
                p.time.map(|t| clock(t, tz, now)).unwrap_or_else(|| "time unknown".into()),
            )),
            Err(err) => failures.push(format!("{}: {err}", metal.name)),
        }
    }
    let mut entries = Vec::new();
    if rows.len() > 1 {
        let commands: Vec<&str> = METALS.iter().map(|m| m.command).collect();
        rows.push(format!("Change is against the previous close. {} for every source and news.", commands.join(" ")));
        entries.push(Entry::System(rows.join("\n")));
    }
    if !failures.is_empty() {
        entries.push(Entry::Error(format!("No price for:\n{}", failures.join("\n"))));
    }
    entries
}

/// `/gold news`: newest headlines, then which feeds failed.
pub fn news(metal: &Metal, headlines: Vec<Headline>, failures: Vec<(&'static str, Error)>) -> Vec<Entry> {
    let now = Utc::now();
    let mut entries = Vec::new();
    if headlines.is_empty() {
        if failures.is_empty() {
            entries.push(Entry::System(format!("No {} headlines in the past week.", metal.name.to_lowercase())));
        }
    } else {
        let lines: Vec<String> = headlines
            .iter()
            .map(|h| format!("{:>4}  {} · {}", h.published.map(|t| age(t, now)).unwrap_or_else(|| "?".into()), h.title, h.publisher))
            .collect();
        entries.push(Entry::System(format!(
            "{} news · newest first\n{}\nHeadlines only, links not shown yet. Up to {} from Google News, FXStreet, Mining.com.",
            metal.name,
            lines.join("\n"),
            news::LIMIT,
        )));
    }
    if !failures.is_empty() {
        let lead = if headlines.is_empty() { "No headlines, every feed failed:" } else { "Some feeds failed:" };
        let lines: Vec<String> = failures.iter().map(|(name, err)| format!("{name}: {err}")).collect();
        entries.push(Entry::Error(format!("{lead}\n{}", lines.join("\n"))));
    }
    entries
}

/// Thousands separators; four decimals under 10 (copper per pound), two otherwise.
fn amount(value: f64) -> String {
    let decimals = if value.abs() < 10.0 { 4 } else { 2 };
    let text = format!("{:.*}", decimals, value.abs());
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let sign = if value < 0.0 { "-" } else { "" };
    if frac.is_empty() { format!("{sign}{grouped}") } else { format!("{sign}{grouped}.{frac}") }
}

/// Time in the user's zone; the date is added when it is not today, so a stale price shows it.
fn clock(t: DateTime<Utc>, tz: Tz, now: DateTime<Utc>) -> String {
    let local = t.with_timezone(&tz);
    if local.date_naive() == now.with_timezone(&tz).date_naive() {
        local.format("%H:%M %Z").to_string()
    } else {
        local.format("%d %b %H:%M %Z").to_string()
    }
}

fn age(t: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let minutes = (now - t).num_minutes();
    match minutes {
        ..1 => "now".into(),
        1..60 => format!("{minutes}m"),
        60..2880 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use chrono_tz::Tz;

    use super::{age, amount, clock, prices};
    use crate::metals::{Error, METALS};
    use crate::ui::Entry;

    #[test]
    fn every_failed_source_is_reported_as_an_error() {
        let failed = vec![
            ("gold-api.com", Err(Error::Status { code: 429, body: "Too Many Requests".into() })),
            ("Tencent", Err(Error::Http("timed out".into()))),
        ];
        let entries = prices(&METALS[0], failed);
        let [Entry::Error(text)] = &entries[..] else { panic!("expected exactly one error entry") };
        assert!(text.starts_with("No gold price, every source failed:"));
        assert!(text.contains("gold-api.com: HTTP 429: Too Many Requests"));
        assert!(text.contains("Tencent: network error: timed out"));
    }

    #[test]
    fn formats_amounts() {
        assert_eq!(amount(3647.550049), "3,647.55");
        assert_eq!(amount(338613.37), "338,613.37");
        assert_eq!(amount(43.013), "43.01");
        assert_eq!(amount(5.688426), "5.6884");
        assert_eq!(amount(-1234.5), "-1,234.50");
    }

    #[test]
    fn shows_date_only_when_not_today() {
        let now = Utc.with_ymd_and_hms(2026, 11, 24, 10, 0, 0).unwrap();
        let tz: Tz = "Asia/Kolkata".parse().unwrap();
        assert_eq!(clock(Utc.with_ymd_and_hms(2026, 11, 24, 3, 0, 0).unwrap(), tz, now), "08:30 IST");
        assert_eq!(clock(Utc.with_ymd_and_hms(2026, 11, 23, 3, 0, 0).unwrap(), tz, now), "23 Nov 08:30 IST");
    }

    #[test]
    fn formats_ages() {
        let now = Utc.with_ymd_and_hms(2026, 11, 24, 10, 0, 0).unwrap();
        let ago = |m: i64| age(now - chrono::Duration::minutes(m), now);
        assert_eq!([ago(0), ago(-5), ago(45), ago(150), ago(3000)], ["now", "now", "45m", "2h", "2d"]);
    }
}
