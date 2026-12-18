# Metrics

`garmin training`, `garmin performance bests` and `garmin performance efficiency` compute some numbers themselves from Garmin's activity list, and `garmin health trends` from Garmin's daily HRV and resting heart rate. They are calculated by this tool, not by Garmin, and Garmin Connect may show different numbers for similar ideas. They describe what you recorded. They are not medical or training advice.

They read lists that cover many days in one request, so they cost few requests.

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

## Fitness and fatigue: `training fitness`

| Field | Definition |
| --- | --- |
| `training_load` | Sum of Garmin's `activityTrainingLoad` for the activities that started that day. 0 on a day without activities |
| `fitness` | The day's load, plus the loads of earlier days, each weighted by e^(-days ago / 42), scaled so that the same load every day gives that load |
| `fatigue` | The same, with 7 days instead of 42 |
| `form` | `fitness` minus `fatigue` |

Each day: fitness = previous fitness + (1 - e^(-1/42)) × (load - previous fitness), and the same for fatigue with 7. Both start at 0 on the 126th day before the range, which this tool also fetches, so what came before that day weighs at most e^(-3), about 5%.

Source: the impulse-response model of Banister et al. (1975, *Australian Journal of Sports Medicine* 7(3):57-61) and Calvert et al. ([1976](https://doi.org/10.1109/TSMC.1976.5409179)). In it, each day's training adds to a fitness component and a fatigue component that decay exponentially, and performance is modelled as fitness minus fatigue, each multiplied by a gain fitted to the athlete.

Limits:

- The model was fitted per athlete. This tool fits nothing: it uses 42 and 7 days for everyone, and fixed gains instead of fitted ones. Each component is divided by its total weight, so the same load every day gives a form of 0. In the model's terms, a day's load counts about 5.7 times as much toward fatigue as toward fitness. The 42 and 7 days are not Banister's; they are nominal values that later coaching software chose. Different people respond with different time constants.
- Its input was a training impulse the authors defined, not Garmin's training load, which Garmin does not document.
- The model's parameters are hard to estimate reliably even from good data ([Hellard et al., 2006](https://doi.org/10.1080/02640410500244697)), the fatigue component improved the fit in only some athletes ([Busso et al., 1991](https://doi.org/10.1152/jappl.1991.71.5.2044)), and the response to training changes with the training itself ([Busso, 2003](https://doi.org/10.1249/01.MSS.0000074465.13621.37)).
- Activities without a training load from Garmin count as rest, which lowers fatigue and raises form.
- Days before your first activity, and offline the days before what `garmin sync` stored, count as 0. Fitness then starts low and takes about 126 days to settle. Offline, a warning names the first missing day.
- Today is not over, so its fatigue can still rise and its form can still fall. Days after today count as rest: they show the values decaying, not a forecast.
- So the numbers describe how your recent load compares with your longer-term load. They do not predict performance, and they are not Garmin's training status.

Example: a load of 100 on 2 March and 80 on 4 March 2026, and nothing in the 126 days before, give these values for 4 March: fitness = (1 - e^(-1/42)) × (100 × e^(-2/42) + 80) = 4.13, fatigue = (1 - e^(-1/7)) × (100 × e^(-2/7) + 80) = 20.65, and form = -16.53, from the unrounded values.

## Monotony and strain: `training monotony`

One line per week, from Monday. The range is extended back to the Monday of its first week, and ends today at the latest.

| Field | Definition |
| --- | --- |
| `week_start` | The Monday of the week |
| `days` | The days counted: 7, or fewer in the week the range ends in, such as the current week |
| `training_load` | Sum of Garmin's `activityTrainingLoad` over those days |
| `daily_load_mean` | `training_load` divided by `days`. A day without activities counts as 0 |
| `daily_load_sd` | Population standard deviation of the daily loads: the square root of the mean squared difference from `daily_load_mean` |
| `monotony` | `daily_load_mean` divided by `daily_load_sd`. Empty for a week of fewer than 7 days, and when every day had the same load, as on a week of rest |
| `strain` | `training_load` times `monotony`. Empty when `monotony` is |

High monotony means the days were alike; low monotony means hard days alternated with easy ones.

Source: [Foster (1998)](https://doi.org/10.1097/00005768-199807000-00023), who defined monotony as the mean daily load of a week divided by its standard deviation, and strain as the weekly load times monotony.

Limits:

- Foster's load was the session rating of perceived exertion times its duration. This tool uses Garmin's training load, which Garmin does not document.
- Counting rest days as 0 and using the population standard deviation are this tool's choices. It is not verified which Foster used, and other tools differ, which changes the numbers.
- Monotony ignores what the training was, and it is dominated by session duration ([Afonso et al., 2021](https://doi.org/10.3389/fspor.2021.661200)).
- Activities without a training load from Garmin count as rest.
- A week of fewer than 7 days has no monotony or strain, because they would not compare with full weeks: one session in a 2-day week gives a monotony of 1.00, and 0.41 once the week is over. Today's load can still grow.
- This tool shows no threshold and makes no prediction about illness or overtraining.

Example: a load of 100 on Monday 2 March and 80 on Wednesday 4 March 2026, and nothing else that week, give a `training_load` of 180, a `daily_load_mean` of 180 / 7 = 25.71, a `daily_load_sd` of 41.01, a `monotony` of 0.63 and a `strain` of 112.87.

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

## Efficiency: `performance efficiency`

One line per activity of the chosen sport that has an average heart rate and a speed, oldest first. The sport is `running` by default, which includes trail and treadmill runs.

| Field | Definition |
| --- | --- |
| `date`, `sport`, `activity_id`, `activity_name` | The activity |
| `duration_s` | Garmin's `duration` |
| `average_hr_bpm` | Garmin's `averageHR`, in beats per minute |
| `average_speed_m_s` | Garmin's `averageSpeed`, in meters per second |
| `grade_adjusted_speed_m_s` | Garmin's `avgGradeAdjustedSpeed`, its average speed adjusted for the gradient. Empty when Garmin sends none or 0, as for treadmill runs and rides |
| `efficiency_m_per_beat` | `grade_adjusted_speed_m_s`, or `average_speed_m_s` without it, times 60, divided by `average_hr_bpm`: the meters covered per heartbeat |

Higher means more distance for each heartbeat.

Source: Joe Friel, [Efficiency Factor and Decoupling](https://www.trainingpeaks.com/blog/efficiency-factor-and-decoupling/), on the TrainingPeaks blog. Friel defines efficiency as the distance or power produced per heartbeat, and says the ratio is reliable only across quite similar workouts. The article cites no study, and no peer-reviewed definition was found.

Limits:

- Friel divides TrainingPeaks' own normalized speed or power by heart rate. This tool divides Garmin's grade-adjusted or average speed, and Garmin does not document how it adjusts for gradient, so the numbers differ from Friel's.
- Only similar activities compare: steady, easy efforts on similar terrain and in similar conditions. Intervals, races, heat, altitude, fatigue and caffeine all change heart rate.
- One list can mix grade-adjusted and plain speeds, as with outdoor and treadmill runs. On a treadmill, the watch estimates the speed.
- For cycling, speed depends on terrain, wind and position more than on the rider. Friel uses power for cycling, which this tool does not read.
- Heart rate lags behind speed, so a short activity, such as a warm-up saved on its own, gives a higher ratio.
- Indoor rides and pool swims have a speed that the device estimates or that Garmin derives, and a heart rate taken in water can be unreliable. How Garmin fills them was not checked.
- Errors in the heart rate or speed from the device go straight into the ratio.
- Friel says a rising efficiency over similar steady workouts may indicate improved aerobic fitness. This tool claims nothing more, and makes no prediction.

Example: a grade-adjusted speed of 3.0 m/s at an average of 144 beats per minute gives 3.0 × 60 / 144 = 1.25 m per beat.

## Recovery trends: `health trends`

One line per day of the range, which ends today at the latest. The 66 days before the range are read too, for the averages and bands of its first days.

| Field | Definition |
| --- | --- |
| `date` | The day |
| `hrv_ms` | Garmin's `lastNightAvg` for that day: its average overnight HRV, in milliseconds |
| `hrv_7d_avg_ms` | The mean of `hrv_ms` over that day and the 6 before it. Empty with fewer than 3 values in those 7 days |
| `hrv_band_low_ms`, `hrv_band_high_ms` | The mean of `hrv_7d_avg_ms` over the 60 days before that day, minus and plus half the population standard deviation of those averages. Empty with fewer than 30 averages |
| `resting_hr_bpm` | Garmin's resting heart rate for that day, from its daily summary |
| `resting_hr_7d_avg_bpm`, `resting_hr_band_low_bpm`, `resting_hr_band_high_bpm` | As for HRV, from `resting_hr_bpm` |

A value of 0 counts as missing. A 7-day average outside its band means that the last week differs from the two months before it by more than half a standard deviation of their weekly averages. This tool claims nothing more.

Sources:

- [Plews et al. (2013)](https://doi.org/10.1123/ijspp.8.6.688) found that, in 10 runners who responded to training, resting heart rate and HRV averaged over a week correlated more strongly with changes in performance than values from a single day.
- [Plews et al. (2014)](https://doi.org/10.1123/ijspp.2013-0455) concluded that HRV needs at least 3 valid days a week. That is why an average needs 3 values. Applying the same minimum to resting heart rate is this tool's choice.
- [Buchheit (2014)](https://doi.org/10.3389/fphys.2014.00073) recommends reading changes in HRV and resting heart rate against their measurement error and the smallest worthwhile change. It puts that change at about 3% for HRV and 2% for resting heart rate, for positive adaptation and from group data, and describes using half the coefficient of variation of daily values as another such change.
- [Nuuttila et al. (2022)](https://doi.org/10.1123/ijspp.2022-0145) found overnight heart rate and HRV highly reliable from night to night in recreational runners.

Limits:

- The band is this tool's choice. It resembles Buchheit's half the coefficient of variation, but it uses the spread of 7-day averages, not of daily values. It is not Garmin's HRV baseline, which `health hrv` shows and Garmin does not document.
- The band is narrow on purpose. Weekly averages vary less than days, and half a standard deviation covers well under half of them, so even in a steady period most days fall outside it. Being outside is not unusual by itself. Resting heart rate comes in whole beats, so a steady history can give a band almost without width.
- The band of a day includes the averages of the 6 days before it, which share days with its own average. A change that started a few days ago shifts its own band a little.
- Those studies used the natural log of rMSSD, mostly measured in the morning. Garmin does not document how it computes `lastNightAvg`, and this tool uses it as sent, without a log.
- None of these numbers is a threshold for anything. This tool does not say whether you are recovered, ill or overtrained.
- Alcohol, illness, travel, heat, a late meal and a missing or loose watch all change overnight values. A night without data lowers how many days an average has.
- The first days of a history have no average or band until enough days are recorded.

Example: an HRV of 58 and 62 ms on alternate days gives 7-day averages of 59.71 and 60.29 in turn. Over 60 days their mean is 60.0 and their standard deviation 0.29, so the band is 59.86 to 60.14 ms, and every 7-day average falls outside it.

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
- **Distance, elevation and speed.** JSON and CSV are always metric, with speed in m/s. With imperial units the table uses 1 mile = 1,609.344 m and 1 foot = 0.3048 m. Tables show speed in km/h or mph, each with the pace at that speed: the time for one kilometre or mile. Efficiency stays in meters per heartbeat in every format.
- **Start and end times** (activities and sleep). Garmin sends each time both in local time and in GMT. The offset shown, such as `+01:00`, is their difference. Without a GMT time, the time is shown without an offset.
- **Heart rate samples** (`health heart-rate`). Garmin sends each sample in GMT, plus the start of the day in GMT and in local time. The difference between those two is applied to every sample of the day. Without those two times, samples are shown in GMT, with a `Z`. Garmin sends no time zone, so on a day the clocks change, or you change time zones, local times after the change are off by that change. The moment itself is right.
