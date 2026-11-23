//! Sources that cover more than one market. Market folders call these with their own ticker spelling.
//!
//! Keyless: Yahoo Finance (every market, unofficial, rate-limits hard), Tencent (China, Hong Kong, US).
//! Free key: Finnhub (US), Twelve Data, Alpha Vantage, EODHD.

pub mod alpha_vantage;
pub mod eodhd;
pub mod finnhub;
pub mod tencent;
pub mod twelve_data;
pub mod yahoo;

/// Formats a Unix timestamp (seconds) as `YYYY-MM-DD HH:MM UTC`.
pub fn utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", rem / 3600, rem % 3600 / 60)
}

/// Days since 1970-01-01 to (year, month, day); Howard Hinnant's `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::utc;

    #[test]
    fn formats_unix_time() {
        assert_eq!(utc(0), "1970-01-01 00:00 UTC");
        assert_eq!(utc(951_782_400), "2000-02-29 00:00 UTC");
        assert_eq!(utc(1_795_451_872), "2026-11-23 16:37 UTC");
    }
}
