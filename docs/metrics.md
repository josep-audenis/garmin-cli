# Metrics

`garmin training` and `garmin performance bests` compute some numbers themselves from Garmin's activity list. They are calculated by this tool, not by Garmin, and Garmin Connect may show different numbers for similar ideas. They describe what you recorded. They are not medical or training advice.

All of them come from one list of activities, so they cost few requests.

Every other number is Garmin's, shown as Garmin sends it. The last section lists those, and the unit conversions this tool makes.

## Common rules

- **Day.** An activity belongs to the day it started, in the local time of the activity.
- **Missing values.** A value Garmin does not send adds nothing to a total. An activity with no distance still counts as an activity.
- **Sport.** Garmin's activity type, such as `running` or `trail_running`. By default each type is separate: a trail run is not counted as a run. With `training summary --main-sports`, each type is counted as its main sport, as Garmin's list of activity types gives it, so `trail_running` and `treadmill_running` count as `running`. Types missing from that list stay as they are.

## Volume: `training summary` and `training volume`

For each sport (`summary`) or each period (`volume`):

| Field | Definition |
| --- | --- |
| `activities` | Number of activities |
| `distance_m` | Sum of `distance` |
| `duration_s` | Sum of `duration` |
| `elevation_gain_m` | Sum of `elevationGain` |
| `training_load` | Sum of `activityTrainingLoad` |

Source: the fields of the activity list in Garmin's Personal API.

A week starts on Monday. `volume` begins with the week or month that contains the first day of the range, so its first period can include days before that day. Periods without activities are listed with zeros.

Example: a 10 km run and a 30 km ride in the week of Monday 2 March 2026 give `2026-03-02` with 2 activities and 40,000 m.

## Time in heart rate zones: `training zones`

| Field | Definition |
| --- | --- |
| `duration_s` | Sum of `hrTimeInZone_N` over the activities, for zones 1 to 5 |
| `share_pct` | `duration_s` divided by the time in all five zones, times 100 |

Source: Garmin's `hrTimeInZone_1` to `hrTimeInZone_5`, the seconds in each zone.

Limits:

- Each activity uses the zones that were set when it was recorded. If you changed your zones, old and new activities are not directly comparable.
- Time below zone 1, and activities without heart rate, are not included.

Example: 1,400, 3,000, 3,000, 500 and 100 seconds give shares of 17.5, 37.5, 37.5, 6.25 and 1.25 percent.

## Load averages: `training load`

| Field | Definition |
| --- | --- |
| `training_load` | Sum of Garmin's `activityTrainingLoad` for the activities that started that day. 0 on a day without activities |
| `load_7d_avg` | Sum of `training_load` over the day and the 6 days before it, divided by 7 |
| `load_28d_avg` | Sum of `training_load` over the day and the 27 days before it, divided by 28 |

Garmin does not document how it computes `activityTrainingLoad`. The averages are plain rolling averages. They are not Garmin's acute load, chronic load or training status, which Garmin computes differently.

Source: the 7-day and 28-day rolling averages follow the acute and chronic workload windows used by Hulin et al. ([2014](https://doi.org/10.1136/bjsports-2013-092524)) and Gabbett ([2016](https://doi.org/10.1136/bjsports-2015-095788)).

Limits:

- Days before your first recorded activity count as 0, so the 28-day average is low for your first four weeks.
- Today is not over, so its numbers can still grow.
- The ratio of the two averages has been proposed as a predictor of injury. That use is disputed ([Impellizzeri et al., 2020](https://doi.org/10.1123/ijspp.2019-0864)), so this tool does not show the ratio or make any prediction.

Example: a load of 100 on 2 March and 80 on 4 March 2026, and nothing else, give these values for 10 March: a load of 0, a 7-day average of 80 / 7 = 11.43, and a 28-day average of 180 / 28 = 6.43.

## Bests: `performance bests`

| Field | Definition |
| --- | --- |
| `distance_m` | One of the distances Garmin records a best split for, in meters. The yard and mile distances are converted exactly: 100 yards is 91.44 m |
| `duration_s` | The smallest of Garmin's `fastestSplit_N` over the activities, for that distance |
| `date`, `sport`, `activity_id`, `activity_name` | The activity with that time |

Source: Garmin's `fastestSplit_N` fields, each the time of the fastest stretch of that distance within one activity.

Limits:

- Only the chosen sport, `running` by default. Running includes trail runs.
- These are the fastest times within the date range, the last 365 days by default. They are not Garmin's personal records, which Garmin keeps separately.
- Garmin fills these fields for some activities and not others. On one account checked, it filled them for outdoor and trail runs but not treadmill runs.
- A time of 0 is ignored. If two activities have the same time, the older one is shown.
- A distance without a time in any activity is left out.

Example: 1 km times of 200 s on 5 March and again on 20 March, and 210 s on 10 March, give 200 s on 5 March.

## Garmin's numbers

These are computed by Garmin, on the watch or on its servers. This tool does not recompute or adjust them, and Garmin does not publish how most of them are made:

- VO2 max (`performance vo2max`) and Fitness Age (`health fitness-age`). VO2 max is Garmin's precise value when it sends one, such as 52.4, so it can differ from the whole number Garmin Connect shows.
- Training load per activity (`activityTrainingLoad`), which `training summary`, `training volume` and `training load` add up.
- Sleep score, HRV, Body Battery, stress level, resting heart rate, respiration and SpO2 (`garmin health`).
- Heart rate zones (`profile zones`) and the time in each zone per activity.
- Body composition from a scale (`health weight`): BMI, body fat, body water, muscle mass and bone mass.

Garmin can revise these numbers later, for example after a device syncs. Two runs of the same command can then differ.

## Conversions

These change only the unit or the clock. JSON and CSV keep the full value. Tables round for display: for example, the shares in `training zones` are shown as whole numbers, so they can add up to 99 or 101.

- **Weight, muscle mass and bone mass.** Garmin sent grams on the account checked; its spec gives no unit. JSON and CSV show kilograms, grams divided by 1,000. With imperial units the table shows pounds, with 1 lb = 0.45359237 kg.
- **Durations.** Garmin sends some durations, such as stress durations, in milliseconds. They are shown in seconds.
- **Distance, elevation and speed.** JSON and CSV are always metric, with speed in m/s. With imperial units the table uses 1 mile = 1,609.344 m and 1 foot = 0.3048 m. Tables show speed in km/h or mph, each with the pace at that speed: the time for one kilometre or mile.
- **Start and end times** (activities and sleep). Garmin sends each time both in local time and in GMT. The offset shown, such as `+01:00`, is their difference. Without a GMT time, the time is shown without an offset.
- **Heart rate samples** (`health heart-rate`). Garmin sends each sample in GMT, plus the start of the day in GMT and in local time. The difference between those two is applied to every sample of the day. Without those two times, samples are shown in GMT, with a `Z`. Garmin sends no time zone, so on a day the clocks change, or you change time zones, local times after the change are off by that change. The moment itself is right.
