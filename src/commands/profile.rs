use serde::Serialize;
use serde_json::Number;

use crate::{
    api::{Client, models},
    error::Error,
    output::{self, Column},
    units::Units,
};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// Your heart rate zones, as set in Garmin Connect, one line per sport that has its own zones
    Zones(output::Args),
}

pub fn run(client: &Client, units: Units, command: &Command) -> Result<(), Error> {
    match command {
        Command::Zones(output) => {
            let zones: Vec<_> = client
                .heart_rate_zones()?
                .into_iter()
                .map(Zones::from)
                .collect();
            output::print(output, units, &zones, &ZONES)
        }
    }
}

/// Public contract of `--json` and `--csv`. Adding a field is fine, renaming or removing is not.
#[derive(Serialize)]
struct Zones {
    /// `DEFAULT` for the zones every sport without its own uses.
    sport: Option<String>,
    training_method: Option<String>,
    zone1_floor_bpm: Option<Number>,
    zone2_floor_bpm: Option<Number>,
    zone3_floor_bpm: Option<Number>,
    zone4_floor_bpm: Option<Number>,
    zone5_floor_bpm: Option<Number>,
    max_hr_bpm: Option<Number>,
    resting_hr_bpm: Option<Number>,
    lactate_threshold_hr_bpm: Option<Number>,
}

impl From<models::HeartRateZones> for Zones {
    fn from(z: models::HeartRateZones) -> Self {
        Self {
            sport: z.sport,
            training_method: z.training_method,
            zone1_floor_bpm: z.zone1_floor,
            zone2_floor_bpm: z.zone2_floor,
            zone3_floor_bpm: z.zone3_floor,
            zone4_floor_bpm: z.zone4_floor,
            zone5_floor_bpm: z.zone5_floor,
            max_hr_bpm: z.max_heart_rate_used,
            resting_hr_bpm: z.resting_heart_rate_used,
            lactate_threshold_hr_bpm: z.lactate_threshold_heart_rate_used,
        }
    }
}

const ZONES: [Column<Zones>; 8] = [
    Column::left("SPORT", |z| z.sport.clone()),
    Column::left("METHOD", |z| z.training_method.clone()),
    Column::right("ZONE 1", |z| text(&z.zone1_floor_bpm)),
    Column::right("ZONE 2", |z| text(&z.zone2_floor_bpm)),
    Column::right("ZONE 3", |z| text(&z.zone3_floor_bpm)),
    Column::right("ZONE 4", |z| text(&z.zone4_floor_bpm)),
    Column::right("ZONE 5", |z| text(&z.zone5_floor_bpm)),
    Column::right("MAX HR", |z| text(&z.max_hr_bpm)),
];

fn text(number: &Option<Number>) -> Option<String> {
    number.as_ref().map(Number::to_string)
}
