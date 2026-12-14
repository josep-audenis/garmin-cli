//! One function per endpoint. They own its limits, such as page sizes.

use jiff::{ToSpan, civil::Date};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;

use super::{
    Client, Error,
    models::{
        Activity, ActivityDetail, DailyHeartRate, DailySummary, DailyWeight, FitnessAge,
        HeartRateZones, Hrv, MaxMet, SimpleActivityType, Sleep,
    },
};

/// The documented default, and the largest size known to work.
const ACTIVITIES_PER_PAGE: usize = 99;

/// Documented limits on the days in one request.
pub const SUMMARY_DAYS: i32 = 365;
pub const SLEEP_DAYS: i32 = 31;
/// Not documented. This many worked on 2026-12-12; more was not tried.
pub const HRV_DAYS: i32 = 180;
/// Not documented. This many worked on 2026-12-14; more was not tried.
pub const VO2MAX_DAYS: i32 = 365;
/// Not documented. This many worked on 2026-12-14; more was not tried.
pub const WEIGHT_DAYS: i32 = 365;

/// Garmin's activity types without a parent, on 2026-12-12. The other 139 are below one of these.
/// `garmin activities types` shows the current list: those with no main sport belong here.
const MAIN_SPORTS: [&str; 16] = [
    "cycling",
    "diving",
    "fitness_equipment",
    "hiking",
    "multi_sport",
    "other",
    "para_sports",
    "racket_sports",
    "running",
    "safety",
    "steps",
    "swimming",
    "team_sports",
    "walking",
    "water_sports",
    "winter_sports",
];

#[derive(Default)]
pub struct ActivityFilter<'a> {
    /// First and last day, both included.
    pub range: Option<(Date, Date)>,
    pub sport: Option<&'a str>,
    /// Text in the name or description.
    pub search: Option<&'a str>,
    pub limit: Option<usize>,
}

impl Client {
    /// Newest first. Sends one request per 99 activities.
    pub fn activities(&self, filter: &ActivityFilter) -> Result<Vec<Activity>, Error> {
        self.activity_pages(filter)
    }

    /// Like [`Client::activities`], as Garmin's JSON, to keep.
    pub fn activities_json(&self, filter: &ActivityFilter) -> Result<Vec<Value>, Error> {
        self.activity_pages(filter)
    }

    fn activity_pages<T: DeserializeOwned>(
        &self,
        filter: &ActivityFilter,
    ) -> Result<Vec<T>, Error> {
        let limit = filter.limit.unwrap_or(usize::MAX);
        let mut activities = Vec::new();
        loop {
            let size = ACTIVITIES_PER_PAGE.min(limit - activities.len());
            let mut query = vec![
                ("start".to_owned(), activities.len().to_string()),
                ("limit".to_owned(), size.to_string()),
            ];
            if let Some((from, to)) = filter.range {
                query.push(("startDate".to_owned(), from.to_string()));
                query.push(("endDate".to_owned(), to.to_string()));
            }
            if let Some(sport) = filter.sport {
                // Garmin answers 400 if a sport is in the wrong parameter.
                let parameter = if MAIN_SPORTS.contains(&sport) {
                    "activityType"
                } else {
                    "activitySubType"
                };
                query.push((parameter.to_owned(), sport.to_owned()));
            }
            if let Some(text) = filter.search {
                query.push(("search".to_owned(), text.to_owned()));
            }
            let path = "/activitylist-service/activities/search/activities";
            let page: Result<Option<Vec<T>>, Error> = self.get_json(path, &query);
            let mut page = match (page, filter.sport) {
                (Err(Error::Status { status: 400, .. }), Some(sport)) if activities.is_empty() => {
                    return Err(Error::Sport(sport.to_owned()));
                }
                (page, _) => page?.unwrap_or_default(),
            };
            let last = page.len() < size;
            page.truncate(size);
            activities.append(&mut page);
            if last || activities.len() == limit {
                return Ok(activities);
            }
        }
    }

    /// Every activity type Garmin knows, with its main sport.
    pub fn activity_types(&self) -> Result<Vec<SimpleActivityType>, Error> {
        self.activity_type_list()
    }

    pub fn activity_types_json(&self) -> Result<Vec<Value>, Error> {
        self.activity_type_list()
    }

    fn activity_type_list<T: DeserializeOwned>(&self) -> Result<Vec<T>, Error> {
        let path = "/activity-service/activity/activityTypes/simple";
        Ok(self.get_json(path, &[])?.unwrap_or_default())
    }

    /// The activity's original file, in a ZIP.
    pub fn download(&self, id: u64) -> Result<Vec<u8>, Error> {
        self.get(&format!("/download-service/files/activity/{id}"), &[])
    }

    pub fn activity(&self, id: u64) -> Result<Option<ActivityDetail>, Error> {
        self.get_json(&format!("/activity-service/activity/{id}"), &[])
    }

    pub fn daily_summaries(&self, range: (Date, Date)) -> Result<Vec<DailySummary>, Error> {
        self.daily_summary_pages(range)
    }

    /// The JSON of [`Client::daily_summaries`], and of the others below, is what sync keeps.
    pub fn daily_summaries_json(&self, range: (Date, Date)) -> Result<Vec<Value>, Error> {
        self.daily_summary_pages(range)
    }

    fn daily_summary_pages<T: DeserializeOwned>(
        &self,
        range: (Date, Date),
    ) -> Result<Vec<T>, Error> {
        #[derive(Deserialize)]
        struct Page<T> {
            data: Option<Vec<T>>,
        }
        in_windows(range, SUMMARY_DAYS, |from, to| {
            let path = "/usersummary-service/v2/dailysummaries";
            let page: Option<Page<T>> = self.get_json(path, &dates(from, to))?;
            Ok(page.and_then(|page| page.data))
        })
    }

    pub fn sleep(&self, range: (Date, Date)) -> Result<Vec<Sleep>, Error> {
        self.sleep_pages(range)
    }

    pub fn sleep_json(&self, range: (Date, Date)) -> Result<Vec<Value>, Error> {
        self.sleep_pages(range)
    }

    fn sleep_pages<T: DeserializeOwned>(&self, range: (Date, Date)) -> Result<Vec<T>, Error> {
        in_windows(range, SLEEP_DAYS, |from, to| {
            let path = "/sleep-service/sleep/dailySleepSummariesByDate";
            self.get_json(path, &dates(from, to))
        })
    }

    pub fn hrv(&self, range: (Date, Date)) -> Result<Vec<Hrv>, Error> {
        self.hrv_pages(range)
    }

    pub fn hrv_json(&self, range: (Date, Date)) -> Result<Vec<Value>, Error> {
        self.hrv_pages(range)
    }

    fn hrv_pages<T: DeserializeOwned>(&self, range: (Date, Date)) -> Result<Vec<T>, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Page<T> {
            hrv_summaries: Option<Vec<T>>,
        }
        in_windows(range, HRV_DAYS, |from, to| {
            let path = format!("/hrv-service/hrv/daily/{from}/{to}");
            let page: Option<Page<T>> = self.get_json(&path, &[])?;
            Ok(page.and_then(|page| page.hrv_summaries))
        })
    }

    pub fn vo2max(&self, range: (Date, Date)) -> Result<Vec<MaxMet>, Error> {
        self.vo2max_pages(range)
    }

    pub fn vo2max_json(&self, range: (Date, Date)) -> Result<Vec<Value>, Error> {
        self.vo2max_pages(range)
    }

    fn vo2max_pages<T: DeserializeOwned>(&self, range: (Date, Date)) -> Result<Vec<T>, Error> {
        in_windows(range, VO2MAX_DAYS, |from, to| {
            let path = format!("/metrics-service/metrics/maxmet/daily/{from}/{to}");
            self.get_json(&path, &[])
        })
    }

    /// Newest first, one per day with a weigh-in.
    pub fn weight(&self, range: (Date, Date)) -> Result<Vec<DailyWeight>, Error> {
        self.weight_pages(range)
    }

    pub fn weight_json(&self, range: (Date, Date)) -> Result<Vec<Value>, Error> {
        self.weight_pages(range)
    }

    fn weight_pages<T: DeserializeOwned>(&self, range: (Date, Date)) -> Result<Vec<T>, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Page<T> {
            daily_weight_summaries: Option<Vec<T>>,
        }
        in_windows(range, WEIGHT_DAYS, |from, to| {
            let path = format!("/weight-service/weight/range/{from}/{to}");
            let page: Option<Page<T>> = self.get_json(&path, &[])?;
            Ok(page.and_then(|page| page.daily_weight_summaries))
        })
    }

    /// Heart rate samples of one day.
    pub fn heart_rate(&self, date: Date) -> Result<Option<DailyHeartRate>, Error> {
        let query = [("date".to_owned(), date.to_string())];
        self.get_json("/wellness-service/wellness/dailyHeartRate", &query)
    }

    /// One entry per sport with its own zones.
    pub fn heart_rate_zones(&self) -> Result<Vec<HeartRateZones>, Error> {
        Ok(self
            .get_json("/biometric-service/heartRateZones/v2", &[])?
            .unwrap_or_default())
    }

    /// The latest Fitness Age on or before `date`.
    pub fn fitness_age(&self, date: Date) -> Result<Option<FitnessAge>, Error> {
        self.get_json(&format!("/fitnessage-service/fitnessage/v2/{date}"), &[])
    }

    /// `None` if the body is empty, which is how Garmin says that there is no data.
    fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(String, String)],
    ) -> Result<Option<T>, Error> {
        let body = self.get(path, query)?;
        if body.is_empty() {
            return Ok(None);
        }
        serde_json::from_slice(&body)
            .map(Some)
            .map_err(|source| Error::Unexpected {
                path: path.to_owned(),
                source,
            })
    }
}

fn dates(from: Date, to: Date) -> [(String, String); 2] {
    [
        ("startDate".to_owned(), from.to_string()),
        ("endDate".to_owned(), to.to_string()),
    ]
}

/// Covers the range with the fewest requests of at most `days` days each, oldest first.
fn in_windows<T>(
    range: (Date, Date),
    days: i32,
    mut fetch: impl FnMut(Date, Date) -> Result<Option<Vec<T>>, Error>,
) -> Result<Vec<T>, Error> {
    let windows = windows(range, days);
    if windows.len() > 20 {
        eprintln!("This takes {} requests.", windows.len());
    }
    let mut rows = Vec::new();
    for (from, to) in windows {
        rows.extend(fetch(from, to)?.unwrap_or_default());
    }
    Ok(rows)
}

fn windows((from, to): (Date, Date), days: i32) -> Vec<(Date, Date)> {
    let starts = from.series(days.days()).take_while(|start| *start <= to);
    starts
        .map(|start| (start, start.saturating_add((days - 1).days()).min(to)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn windows_cover_the_range_without_overlap() {
        let day = |d| date(2026, 1, d);
        for (from, to, days, expected) in [
            (1, 1, 10, vec![(1, 1)]),
            (1, 10, 10, vec![(1, 10)]),
            (1, 11, 10, vec![(1, 10), (11, 11)]),
            (1, 30, 10, vec![(1, 10), (11, 20), (21, 30)]),
        ] {
            let expected: Vec<_> = expected.iter().map(|&(a, b)| (day(a), day(b))).collect();
            assert_eq!(windows((day(from), day(to)), days), expected);
        }
        let leap_year = (date(2028, 1, 1), date(2028, 12, 31));
        assert_eq!(windows(leap_year, 365).len(), 2);
    }
}
