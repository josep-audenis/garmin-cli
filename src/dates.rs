use jiff::{
    Span, Timestamp, ToSpan, ZonedDateTime,
    civil::{Date, DateTime},
    tz::Offset,
};

use crate::error::Error;

const TOO_EARLY: &str = "the first day is too far back";

#[derive(Debug, clap::Args)]
#[group(id = "dates")]
pub struct Args {
    /// Period that ends today, such as 7d, 12w, 6m or 1y
    #[arg(long, value_name = "PERIOD", value_parser = parse_period, conflicts_with_all = ["from", "to"])]
    last: Option<Span>,
    /// First day, as YYYY-MM-DD
    #[arg(long, value_name = "DATE")]
    from: Option<Date>,
    /// Last day, as YYYY-MM-DD. The default is today
    #[arg(long, value_name = "DATE", requires = "from")]
    to: Option<Date>,
}

impl Args {
    /// First and last day, both included. `None` if the user gave no dates.
    pub fn range(&self) -> Result<Option<(Date, Date)>, Error> {
        self.range_at(ZonedDateTime::now().date())
    }

    /// Like [`Args::range`], with the last `days` days as the default.
    pub fn range_or_last(&self, days: i64) -> Result<(Date, Date), Error> {
        let today = ZonedDateTime::now().date();
        let range = self.range_at(today)?;
        Ok(range.unwrap_or((today.saturating_sub((days - 1).days()), today)))
    }

    fn range_at(&self, today: Date) -> Result<Option<(Date, Date)>, Error> {
        let (from, to) = match (self.last, self.from) {
            (Some(period), _) => {
                let from = today
                    .checked_sub(period)
                    .and_then(|day_before| day_before.tomorrow())
                    .map_err(|_| Error::Dates(TOO_EARLY))?;
                (from, today)
            }
            (None, Some(from)) => (from, self.to.unwrap_or(today)),
            (None, None) => return Ok(None),
        };
        // Garmin's date format has no negative years.
        if from.year() < 1 {
            return Err(Error::Dates(TOO_EARLY));
        }
        if from > to {
            return Err(Error::Dates("the first day is after the last day"));
        }
        Ok(Some((from, to)))
    }
}

fn parse_period(text: &str) -> Result<Span, &'static str> {
    const EXPECTED: &str = "expected a number and a unit: 7d, 12w, 6m or 1y";
    let (number, unit) = text
        .split_at_checked(text.len().wrapping_sub(1))
        .ok_or(EXPECTED)?;
    let number: i32 = number.parse().map_err(|_| EXPECTED)?;
    if !(1..=9999).contains(&number) {
        return Err(EXPECTED);
    }
    match unit {
        "d" => Ok(number.days()),
        "w" => Ok(number.weeks()),
        "m" => Ok(number.months()),
        "y" => Ok(number.years()),
        _ => Err(EXPECTED),
    }
}

/// RFC 3339. Garmin sends local time and GMT without an offset, so the offset is their difference.
/// Without a usable GMT time, the result has no offset.
pub fn with_offset(local: &str, gmt: Option<&str>) -> String {
    let parse = |text: &str| text.parse::<DateTime>().ok();
    let Some(local_time) = parse(local) else {
        return local.to_owned();
    };
    let time = gmt.and_then(parse).and_then(|gmt| {
        let seconds = local_time.duration_since(gmt).as_secs();
        let offset = Offset::from_seconds(seconds.try_into().ok()?).ok()?;
        let time = offset.to_timestamp(local_time).ok()?;
        Some(time.display_with_offset(offset).to_string())
    });
    time.unwrap_or_else(|| local_time.to_string())
}

/// Like [`with_offset`], for times in milliseconds since 1970. The local one is shifted by the offset.
pub fn millis_with_offset(local: i64, gmt: Option<i64>) -> Option<String> {
    // Reading the shifted time as GMT gives the local date and time.
    let civil = |millis| {
        let time = Timestamp::from_millisecond(millis).ok()?;
        Some(Offset::UTC.to_datetime(time).to_string())
    };
    Some(with_offset(&civil(local)?, gmt.and_then(civil).as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn last(period: &str, today: Date) -> Option<(Date, Date)> {
        let args = Args {
            last: Some(parse_period(period).unwrap()),
            from: None,
            to: None,
        };
        args.range_at(today).unwrap()
    }

    #[test]
    fn periods_include_today() {
        let today = date(2026, 12, 12);
        for (period, from) in [
            ("1d", date(2026, 12, 12)),
            ("7d", date(2026, 12, 6)),
            ("2w", date(2026, 11, 29)),
            ("1m", date(2026, 11, 13)),
            ("1y", date(2025, 12, 13)),
        ] {
            assert_eq!(last(period, today), Some((from, today)), "{period}");
        }
    }

    #[test]
    fn periods_handle_short_months_and_leap_years() {
        for (period, today, from) in [
            ("1m", date(2026, 3, 31), date(2026, 3, 1)),
            ("1y", date(2028, 2, 29), date(2027, 3, 1)),
            ("2d", date(2028, 3, 1), date(2028, 2, 29)),
            ("2d", date(2027, 1, 1), date(2026, 12, 31)),
        ] {
            assert_eq!(last(period, today), Some((from, today)), "{period}");
        }
    }

    #[test]
    fn bad_periods_are_rejected() {
        for text in [
            "", "d", "7", "0d", "-7d", "7h", "7 d", "1.5w", "10000d", "7é",
        ] {
            assert!(parse_period(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn explicit_dates() {
        let today = date(2026, 12, 12);
        let range = |from, to| {
            let args = Args {
                last: None,
                from,
                to,
            };
            args.range_at(today)
        };
        let (early, late) = (date(2026, 1, 1), date(2026, 1, 31));
        assert_eq!(range(Some(early), Some(late)).unwrap(), Some((early, late)));
        assert_eq!(range(Some(early), None).unwrap(), Some((early, today)));
        assert_eq!(range(None, None).unwrap(), None);
        assert!(range(Some(late), Some(early)).is_err());
        assert!(range(Some(date(2027, 1, 1)), None).is_err());
    }

    #[test]
    fn start_times_get_their_offset() {
        let local = "2026-12-12 07:30:00";
        for (gmt, expected) in [
            (Some("2026-12-12 06:30:00"), "2026-12-12T07:30:00+01:00"),
            (Some("2026-12-12 02:00:00"), "2026-12-12T07:30:00+05:30"),
            (Some("2026-12-12 15:30:00"), "2026-12-12T07:30:00-08:00"),
            (Some("2026-12-12 07:30:00"), "2026-12-12T07:30:00+00:00"),
            (Some("2020-01-01 00:00:00"), "2026-12-12T07:30:00"),
            (Some("?"), "2026-12-12T07:30:00"),
            (None, "2026-12-12T07:30:00"),
        ] {
            assert_eq!(with_offset(local, gmt), expected, "{gmt:?}");
        }
    }

    #[test]
    fn times_in_milliseconds_get_their_offset() {
        // 2026-01-15 12:00:00 GMT
        let gmt = 1_768_478_400_000;
        let hour = 3_600_000;
        for (local, gmt, expected) in [
            (gmt + hour, Some(gmt), "2026-01-15T13:00:00+01:00"),
            (gmt - 5 * hour, Some(gmt), "2026-01-15T07:00:00-05:00"),
            (gmt, Some(gmt), "2026-01-15T12:00:00+00:00"),
            (gmt, None, "2026-01-15T12:00:00"),
        ] {
            assert_eq!(millis_with_offset(local, gmt).as_deref(), Some(expected));
        }
        assert_eq!(millis_with_offset(i64::MAX, None), None);
    }

    #[test]
    fn start_times_can_be_iso_8601() {
        assert_eq!(
            with_offset("2026-07-12T07:30:00.0", Some("2026-07-12T05:30:00.0")),
            "2026-07-12T07:30:00+02:00"
        );
    }
}
