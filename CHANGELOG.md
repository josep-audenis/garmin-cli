# Changelog

Names and units of JSON and CSV fields do not change within a major version. Before 1.0, a change to them is listed here.

## 0.4.0

Four new views of your training and recovery, computed by this tool from data Garmin sends. They also work with `--offline` on what `garmin sync` of 0.3.0 stored. Each is defined in `docs/metrics.md` with its sources and limits. None is a Garmin number or medical advice. No JSON or CSV field of 0.3.0 changed.

- `garmin training fitness`: fitness, fatigue and form per day from Garmin's training load, after the impulse-response model of Banister et al.
- `garmin training monotony`: per week, the load, its daily mean and spread, monotony and strain, after Foster (1998).
- `garmin performance efficiency`: meters per heartbeat for each activity of one sport, from Garmin's grade-adjusted speed when it sends one, after Joe Friel's efficiency factor.
- `garmin health trends`: overnight HRV and resting heart rate per day, each with its 7-day average and a band from the 60 days before, after Plews et al.

## 0.3.0

Your history on your own computer. `garmin sync` keeps a year of activities and health data in JSON files, then fetches only what is new, and `--offline` reads them with no request and no key. No JSON or CSV field of 0.2.0 changed.

- `garmin sync` keeps your activities, daily summaries, sleep, HRV, weight and VO2 max on your computer: the last 365 days at first, then only what is new, and older days with `--since`. It resumes after an interruption or a rate limit. `garmin store status` shows what is stored, and `garmin store clear` deletes it.
- `--offline` on `activities list`, `training`, `performance`, and `health` except `heart-rate` and `fitness-age`, reads what `sync` stored, sends no request and needs no key.
- `garmin store status --json` and `--csv` have new fields: `kind`, `first_date`, `last_date`, `records` and `synced_at`.
- A date that is not valid is now reported before a missing key.

## 0.2.0

Training totals, bests and VO2 max, more health data, activity file downloads, and new ways to install. No JSON or CSV field of 0.1.0 changed. Nutrition, menstrual cycle and workouts are left out, because no real data was available to check them against.

- `garmin training`: totals per sport, week or month, time in heart rate zones, and Garmin's training load with 7-day and 28-day averages. Each computed number is defined in `docs/metrics.md`.
- `garmin health respiration`, `spo2` and `hydration`, per day from the daily summaries, a year per request.
- `garmin health heart-rate`: one day's heart rate every few minutes, in local time. On a day the clocks change, times after the change are an hour off.
- `garmin profile zones`: your heart rate zones, per sport.
- `garmin health weight`, with body composition, in kilograms or pounds, and `garmin health fitness-age`.
- `garmin activities download`: saves the file each activity was recorded in, such as a FIT file, or Garmin's ZIP with `--zip`. Existing files are never replaced.
- `garmin performance vo2max`: Garmin's VO2 max estimates per day, for running and cycling.
- `garmin performance bests`: your fastest time over each distance, such as 1 km or 5 km, from Garmin's best splits. Running by default, or any sport with `--sport`.
- `garmin training summary --main-sports` counts sub-sports, such as `treadmill_running`, as their main sport.
- `garmin activities types`: every activity type, with its main sport. These are the names `--sport` takes.
- `garmin doctor` checks the key and the settings, and shows the folders it uses, without sending a request.
- `garmin completion SHELL` prints tab completion for bash, zsh, fish, PowerShell or elvish.
- Install with Homebrew (`josep-audenis/garmin-cli`) or Scoop (`josep-audenis/scoop-garmin-cli`).

## 0.1.0

The first release.

- `garmin auth`: log in with your own Garmin Personal API key, kept in the system's credential store.
- `garmin activities list` and `get`, with dates, sport and text search.
- `garmin health`: summary, sleep, HRV, resting heart rate, stress, Body Battery and steps.
- `garmin config`: metric or imperial units, and Garmin's global or China servers. The China servers are untested.
- `garmin api`: any other request to the Personal API.
- Output as tables, tab-separated columns, CSV or JSON.
