//! One function per endpoint. They own its limits, such as page sizes.

use jiff::civil::Date;
use serde::de::DeserializeOwned;

use super::{
    Client, Error,
    models::{Activity, ActivityDetail},
};

/// The documented default, and the largest size known to work.
const ACTIVITIES_PER_PAGE: usize = 99;

/// Garmin's activity types without a parent, on 2026-12-12. The other 139 are below one of these.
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
            let page: Result<Option<Vec<Activity>>, Error> = self.get_json(path, &query);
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

    pub fn activity(&self, id: u64) -> Result<Option<ActivityDetail>, Error> {
        self.get_json(&format!("/activity-service/activity/{id}"), &[])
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
