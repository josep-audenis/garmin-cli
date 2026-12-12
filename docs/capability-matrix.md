# Capability matrix

Every operation in Garmin's Personal API spec (OpenAPI 3.0.1, read 2026-12-12), and the command that would use it.

"Range" is the maximum stated in the spec. A dash means none is stated. All endpoints are `GET`.

## Endpoints

### Activities

| Endpoint | Range | Command | Release |
| --- | --- | --- | --- |
| `/activitylist-service/activities/search/activities` | 99 per page by default | `activities list`, all of `training`, `performance bests` | v0.1 |
| `/activity-service/activity/{activityId}` | one | `activities get` | v0.1 |
| `/activity-service/activity/activityTypes/simple` | all | `activities types`; validates `--sport` | v0.2 |
| `/download-service/files/activity/{activityId}` | one | `activities download` | v0.2 |
| `/activity-service/activity/{activityId}/workouts` | one | `activities workouts` | v0.2 |
| `/wellnessactivity-service/activity/summary/range/{fromDate}/{untilDate}` | - | `api` only. Probably Health Snapshot sessions | - |

### Health

| Endpoint | Range | Command | Release |
| --- | --- | --- | --- |
| `/usersummary-service/v2/dailysummaries` | 1 year | `health summary`, `steps`, `stress`, `body-battery`, `resting-hr`; later `respiration`, `spo2`, `hydration` | v0.1 |
| `/sleep-service/sleep/dailySleepSummariesByDate` | 31 days | `health sleep` | v0.1 |
| `/hrv-service/hrv/daily/{fromDate}/{toDate}` | - | `health hrv` | v0.1 |
| `/wellness-service/wellness/dailyHeartRate` | 1 day | `health heart-rate --date` (samples) | v0.2 |
| `/hrv-service/hrv/{calendarDate}` | 1 day | `health hrv --date --samples` | v0.2 |
| `/wellness-service/wellness/bodyBattery/reports/daily` | 31 days | `health body-battery --date --samples` | v0.2 |
| `/wellness-service/wellness/daily/spo2acclimation/{calendarDate}` | 1 day | `health spo2 --date --samples` | v0.2 |
| `/weight-service/weight/range/{startDate}/{endDate}` | - | `health weight` | v0.2 |
| `/fitnessage-service/fitnessage/v2/{calendarDate}` | 1 day | `health fitness-age` | v0.2 |
| `/nutrition-service/food/logs/{date}` | 1 day | `health nutrition` | v0.2 |
| `/goal-service/goal/user/effective/weightgoal/{startDate}/{endDate}` | - | `api` only | - |

These overlap with an endpoint above and are reachable only through `api`:

| Endpoint | Range | Why it is not used |
| --- | --- | --- |
| `/usersummary-service/stats/steps/daily/{startDate}/{endDate}` | 28 days | Daily summaries return the same values for a year at a time |
| `/usersummary-service/stats/stress/daily/{startDate}/{endDate}` | 28 days | Same |
| `/usersummary-service/stats/hydration/daily/{startDate}/{endDate}` | 31 days | Same |
| `/usersummary-service/usersummary/daily` | 1 day | v2 replaces it |
| `/sleep-service/sleep/dailySleep` | 1 day | Same schema as the range endpoint |
| `/weight-service/weight/all/{startDate}/{endDate}` | 364 days | `weight/range` with `includeAll=true` also returns every entry |

### Women's health

| Endpoint | Range | Command | Release |
| --- | --- | --- | --- |
| `/periodichealth-service/menstrualcycle/summary/{calendarDate}` | 1 day | `health cycle` | v0.2 |
| `/periodichealth-service/menstrualcycle/dayview/{calendarDate}` | 1 day | `health cycle --detail` | v0.2 |

This is the most sensitive data in the API. `sync` must never store it unless the user asks for it by name.

### Profile

| Endpoint | Range | Command | Release |
| --- | --- | --- | --- |
| `/userprofile-service/userprofile/settings` | one | `auth login` (name, default units) | v0.1 |
| `/biometric-service/heartRateZones/v2` | one | `profile zones` | v0.2 |
| `/metrics-service/metrics/maxmet/daily/{startDate}/{endDate}` | - | `performance vo2max` | v0.2 |

## Commands requested in the brief

| Requested | Verdict |
| --- | --- |
| `activities list`, `get` | Supported |
| `activities download --format fit` | Supported when the original is a FIT file. The API has no GPX or TCX conversion, so the flag offers `fit` and `zip` |
| Laps and splits | Partly. Grouped split summaries now; individual laps need FIT parsing |
| `health sleep`, `hrv`, `stress`, `body-battery`, `resting-hr` | Supported |
| Sleep stage timeline, intraday stress | Not available |
| `training summary`, `volume` | Supported, computed from the activity list |
| `training load` | Supported. Sums Garmin's `activityTrainingLoad`. Acute and chronic averages are ours and must say so |
| `training zones` | Supported, from `hrTimeInZone_1..5` in the activity list |
| `performance vo2max` | Supported |
| `performance aerobic-efficiency` | Supported in its simple form, speed divided by heart rate per activity |
| Aerobic decoupling, heart rate drift | Needs per-second data, so FIT parsing |
| Training readiness, training status, race predictions | Not available |
| `dashboard`, `sync`, `cache`, `doctor`, `config` | Local features. No API dependency |

## Derived metrics and their inputs

Definitions go in `docs/metrics.md` when the first metric is built. Each needs its formula, source, inputs, limits and a worked test case.

| Metric | Inputs | Available from |
| --- | --- | --- |
| Volume by week and sport | `distance`, `duration`, `elevationGain` | Activity list |
| Time in heart rate zones | `hrTimeInZone_1..5` | Activity list |
| Personal bests | `fastestSplit_*` | Activity list |
| Power curve | `maxAvgPower_*` | Activity list |
| Load, 7-day and 28-day averages | `activityTrainingLoad` | Activity list |
| Monotony and strain | Daily load | Activity list |
| Fitness and fatigue model | Daily load | Activity list |
| Efficiency trend | `avgGradeAdjustedSpeed` or `averageSpeed`, `averageHR` | Activity list |
| Recovery trends | Resting heart rate, HRV, sleep | Daily summaries, HRV, sleep |
| Decoupling, drift, per-lap analysis | Heart rate and speed streams | FIT file |

Two cautions:

- Zone times use the zones that were set when the activity was recorded. Changing zones makes old and new activities hard to compare.
- The ratio of acute to chronic load is contested as an injury predictor. Show the numbers without predicting injury.
