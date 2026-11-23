//! World stock exchanges: where they are and when their regular sessions run.
//!
//! Hours are regular trading sessions in exchange-local time, so daylight saving is handled by the
//! time zone. Not modelled: public holidays, half days, pre/after-market and auction phases.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use chrono_tz::Tz;

use Weekday::{Fri, Mon, Sun, Thu, Tue, Wed};

const MON_FRI: &[Weekday] = &[Mon, Tue, Wed, Thu, Fri];
const SUN_THU: &[Weekday] = &[Sun, Mon, Tue, Wed, Thu];

/// Open and close as (hour, minute) in exchange-local time.
pub type Session = ((u32, u32), (u32, u32));

pub struct Exchange {
    pub code: &'static str,
    pub name: &'static str,
    pub city: &'static str,
    pub tz: Tz,
    pub lat: f64,
    pub lon: f64,
    pub sessions: &'static [Session],
    pub days: &'static [Weekday],
    /// Id of the `/quote` market that covers this exchange, if any.
    pub quote_market: Option<&'static str>,
}

/// Ordered west to east, so scrolling the list spins the globe in one direction.
pub const EXCHANGES: &[Exchange] = &[
    Exchange { code: "BMV", name: "Bolsa Mexicana de Valores", city: "Mexico City", tz: chrono_tz::America::Mexico_City, lat: 19.43, lon: -99.13, sessions: &[((8, 30), (15, 0))], days: MON_FRI, quote_market: None },
    Exchange { code: "TSX", name: "Toronto Stock Exchange", city: "Toronto", tz: chrono_tz::America::Toronto, lat: 43.65, lon: -79.38, sessions: &[((9, 30), (16, 0))], days: MON_FRI, quote_market: Some("canada") },
    Exchange { code: "NYSE", name: "New York Stock Exchange", city: "New York", tz: chrono_tz::America::New_York, lat: 40.71, lon: -74.01, sessions: &[((9, 30), (16, 0))], days: MON_FRI, quote_market: Some("us") },
    Exchange { code: "NASDAQ", name: "Nasdaq", city: "New York", tz: chrono_tz::America::New_York, lat: 40.76, lon: -73.99, sessions: &[((9, 30), (16, 0))], days: MON_FRI, quote_market: Some("us") },
    Exchange { code: "LSE", name: "London Stock Exchange", city: "London", tz: chrono_tz::Europe::London, lat: 51.52, lon: -0.10, sessions: &[((8, 0), (16, 30))], days: MON_FRI, quote_market: Some("uk") },
    Exchange { code: "EPA", name: "Euronext Paris", city: "Paris", tz: chrono_tz::Europe::Paris, lat: 48.87, lon: 2.34, sessions: &[((9, 0), (17, 30))], days: MON_FRI, quote_market: Some("europe") },
    Exchange { code: "SIX", name: "SIX Swiss Exchange", city: "Zurich", tz: chrono_tz::Europe::Zurich, lat: 47.38, lon: 8.54, sessions: &[((9, 0), (17, 30))], days: MON_FRI, quote_market: Some("swiss") },
    Exchange { code: "XETRA", name: "Deutsche Börse Xetra", city: "Frankfurt", tz: chrono_tz::Europe::Berlin, lat: 50.11, lon: 8.68, sessions: &[((9, 0), (17, 30))], days: MON_FRI, quote_market: Some("europe") },
    Exchange { code: "JSE", name: "Johannesburg Stock Exchange", city: "Johannesburg", tz: chrono_tz::Africa::Johannesburg, lat: -26.11, lon: 28.06, sessions: &[((9, 0), (17, 0))], days: MON_FRI, quote_market: None },
    Exchange { code: "TADAWUL", name: "Saudi Exchange", city: "Riyadh", tz: chrono_tz::Asia::Riyadh, lat: 24.71, lon: 46.68, sessions: &[((10, 0), (15, 0))], days: SUN_THU, quote_market: Some("saudi") },
    Exchange { code: "NSE", name: "National Stock Exchange of India", city: "Mumbai", tz: chrono_tz::Asia::Kolkata, lat: 19.06, lon: 72.86, sessions: &[((9, 15), (15, 30))], days: MON_FRI, quote_market: Some("india") },
    Exchange { code: "BSE", name: "BSE (Bombay Stock Exchange)", city: "Mumbai", tz: chrono_tz::Asia::Kolkata, lat: 18.93, lon: 72.83, sessions: &[((9, 15), (15, 30))], days: MON_FRI, quote_market: Some("india") },
    Exchange { code: "SGX", name: "Singapore Exchange", city: "Singapore", tz: chrono_tz::Asia::Singapore, lat: 1.28, lon: 103.85, sessions: &[((9, 0), (12, 0)), ((13, 0), (17, 0))], days: MON_FRI, quote_market: None },
    Exchange { code: "SZSE", name: "Shenzhen Stock Exchange", city: "Shenzhen", tz: chrono_tz::Asia::Shanghai, lat: 22.54, lon: 114.06, sessions: &[((9, 30), (11, 30)), ((13, 0), (15, 0))], days: MON_FRI, quote_market: Some("china") },
    Exchange { code: "HKEX", name: "Hong Kong Exchanges", city: "Hong Kong", tz: chrono_tz::Asia::Hong_Kong, lat: 22.28, lon: 114.16, sessions: &[((9, 30), (12, 0)), ((13, 0), (16, 0))], days: MON_FRI, quote_market: Some("hk") },
    Exchange { code: "SSE", name: "Shanghai Stock Exchange", city: "Shanghai", tz: chrono_tz::Asia::Shanghai, lat: 31.23, lon: 121.47, sessions: &[((9, 30), (11, 30)), ((13, 0), (15, 0))], days: MON_FRI, quote_market: Some("china") },
    Exchange { code: "TWSE", name: "Taiwan Stock Exchange", city: "Taipei", tz: chrono_tz::Asia::Taipei, lat: 25.03, lon: 121.56, sessions: &[((9, 0), (13, 30))], days: MON_FRI, quote_market: Some("taiwan") },
    Exchange { code: "KRX", name: "Korea Exchange", city: "Seoul", tz: chrono_tz::Asia::Seoul, lat: 37.57, lon: 126.98, sessions: &[((9, 0), (15, 30))], days: MON_FRI, quote_market: Some("korea") },
    Exchange { code: "TSE", name: "Tokyo Stock Exchange", city: "Tokyo", tz: chrono_tz::Asia::Tokyo, lat: 35.68, lon: 139.77, sessions: &[((9, 0), (11, 30)), ((12, 30), (15, 30))], days: MON_FRI, quote_market: Some("japan") },
    Exchange { code: "ASX", name: "Australian Securities Exchange", city: "Sydney", tz: chrono_tz::Australia::Sydney, lat: -33.87, lon: 151.21, sessions: &[((10, 0), (16, 0))], days: MON_FRI, quote_market: Some("australia") },
    Exchange { code: "NZX", name: "New Zealand Exchange", city: "Wellington", tz: chrono_tz::Pacific::Auckland, lat: -41.29, lon: 174.78, sessions: &[((10, 0), (16, 45))], days: MON_FRI, quote_market: None },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Open { closes: DateTime<Utc> },
    /// Between two sessions of the same day (lunch break).
    Break { reopens: DateTime<Utc> },
    Closed { opens: DateTime<Utc> },
}

impl Exchange {
    /// The day's sessions as UTC instants, or none if the exchange doesn't trade that weekday.
    pub fn sessions_on(&self, date: NaiveDate) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
        if !self.days.contains(&date.weekday()) {
            return Vec::new();
        }
        let at = |(h, m): (u32, u32)| {
            let local = date.and_time(NaiveTime::from_hms_opt(h, m, 0).expect("valid session time"));
            // `earliest` resolves DST overlaps; a session time inside a DST gap would be skipped.
            self.tz.from_local_datetime(&local).earliest().map(|t| t.with_timezone(&Utc))
        };
        self.sessions
            .iter()
            .filter_map(|&(open, close)| Some((at(open)?, at(close)?)))
            .collect()
    }

    pub fn status(&self, now: DateTime<Utc>) -> Status {
        let today = now.with_timezone(&self.tz).date_naive();
        let mut opened_today = false;
        for offset in 0..8 {
            let date = today + Duration::days(offset);
            for (open, close) in self.sessions_on(date) {
                if now < open {
                    return if offset == 0 && opened_today {
                        Status::Break { reopens: open }
                    } else {
                        Status::Closed { opens: open }
                    };
                }
                if now < close {
                    return Status::Open { closes: close };
                }
                opened_today |= offset == 0;
            }
        }
        unreachable!("every exchange trades at least once a week")
    }

    /// The exchange-local date of the session that is running now or comes next.
    pub fn current_or_next_day(&self, now: DateTime<Utc>) -> NaiveDate {
        let at = match self.status(now) {
            Status::Open { closes: t } | Status::Break { reopens: t } | Status::Closed { opens: t } => t,
        };
        at.with_timezone(&self.tz).date_naive()
    }
}

/// "2h 05m", "45m", "3d 4h".
pub fn countdown(d: Duration) -> String {
    let mins = d.num_minutes().max(0);
    let (days, hours, mins) = (mins / 1440, mins / 60 % 24, mins % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins:02}m")
    } else {
        format!("{mins}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn find(code: &str) -> &'static Exchange {
        EXCHANGES.iter().find(|e| e.code == code).unwrap()
    }

    #[test]
    fn nyse_follows_us_daylight_saving() {
        let nyse = find("NYSE");
        // Summer (EDT, UTC-4): opens 13:30 UTC. Winter (EST, UTC-5): opens 14:30 UTC.
        assert_eq!(nyse.status(utc("2026-07-15T13:29:00Z")), Status::Closed { opens: utc("2026-07-15T13:30:00Z") });
        assert_eq!(nyse.status(utc("2026-07-15T13:30:00Z")), Status::Open { closes: utc("2026-07-15T20:00:00Z") });
        assert_eq!(nyse.status(utc("2026-12-15T14:00:00Z")), Status::Closed { opens: utc("2026-12-15T14:30:00Z") });
    }

    #[test]
    fn tokyo_lunch_break() {
        let tse = find("TSE");
        // 11:45 JST = 02:45 UTC.
        assert_eq!(tse.status(utc("2026-11-24T02:45:00Z")), Status::Break { reopens: utc("2026-11-24T03:30:00Z") });
    }

    #[test]
    fn weekend_rolls_to_next_trading_day() {
        // Saturday 2026-11-21 → Monday 09:15 IST = 03:45 UTC.
        assert_eq!(find("NSE").status(utc("2026-11-21T10:00:00Z")), Status::Closed { opens: utc("2026-11-23T03:45:00Z") });
        // Tadawul trades Sunday: Saturday → Sunday 10:00 AST = 07:00 UTC.
        assert_eq!(find("TADAWUL").status(utc("2026-11-21T10:00:00Z")), Status::Closed { opens: utc("2026-11-22T07:00:00Z") });
    }

    #[test]
    fn after_close_points_to_tomorrow() {
        // Monday in November, London is on GMT: open until 16:30, then closed until Tuesday 08:00.
        let lse = find("LSE");
        assert_eq!(lse.status(utc("2026-11-23T16:00:00Z")), Status::Open { closes: utc("2026-11-23T16:30:00Z") });
        assert_eq!(lse.status(utc("2026-11-23T17:00:00Z")), Status::Closed { opens: utc("2026-11-24T08:00:00Z") });
    }

    #[test]
    fn countdown_formats() {
        assert_eq!(countdown(Duration::minutes(45)), "45m");
        assert_eq!(countdown(Duration::minutes(125)), "2h 05m");
        assert_eq!(countdown(Duration::minutes(3 * 1440 + 4 * 60)), "3d 4h");
    }
}
