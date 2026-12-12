//! One function per endpoint. They own its limits, such as page sizes.

use jiff::civil::Date;
use serde::de::DeserializeOwned;

use super::{Client, Error, models::Activity};

/// The documented default, and the largest size known to work.
const ACTIVITIES_PER_PAGE: usize = 99;

impl Client {
    /// Newest first. Sends one request per 99 activities.
    pub fn activities(
        &self,
        range: Option<(Date, Date)>,
        limit: Option<usize>,
    ) -> Result<Vec<Activity>, Error> {
        let limit = limit.unwrap_or(usize::MAX);
        let mut activities = Vec::new();
        loop {
            let size = ACTIVITIES_PER_PAGE.min(limit - activities.len());
            let mut query = vec![
                ("start".to_owned(), activities.len().to_string()),
                ("limit".to_owned(), size.to_string()),
            ];
            if let Some((from, to)) = range {
                query.push(("startDate".to_owned(), from.to_string()));
                query.push(("endDate".to_owned(), to.to_string()));
            }
            let mut page: Vec<Activity> =
                self.get_list("/activitylist-service/activities/search/activities", &query)?;
            let last = page.len() < size;
            page.truncate(size);
            activities.append(&mut page);
            if last || activities.len() == limit {
                return Ok(activities);
            }
        }
    }

    /// An empty body means an empty list.
    fn get_list<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(String, String)],
    ) -> Result<Vec<T>, Error> {
        let body = self.get(path, query)?;
        if body.is_empty() {
            return Ok(Vec::new());
        }
        serde_json::from_slice(&body).map_err(|source| Error::Unexpected {
            path: path.to_owned(),
            source,
        })
    }
}
