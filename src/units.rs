//! Shows metric values in the user's units.

use serde::{Deserialize, Serialize};

const MILE: f64 = 1609.344;
const FOOT: f64 = 0.3048;
const POUND: f64 = 0.453_592_37;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    /// Kilometres and metres
    #[default]
    Metric,
    /// Miles and feet
    Imperial,
}

impl Units {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Metric => "metric",
            Self::Imperial => "imperial",
        }
    }

    pub fn distance(self, meters: f64) -> String {
        format!("{:.2}", meters / self.long().0)
    }

    pub fn distance_with_unit(self, meters: f64) -> String {
        format!("{} {}", self.distance(meters), self.long().1)
    }

    pub fn elevation(self, meters: f64) -> String {
        match self {
            Self::Metric => format!("{meters:.0} m"),
            Self::Imperial => format!("{:.0} ft", meters / FOOT),
        }
    }

    pub fn weight(self, kilograms: f64) -> String {
        match self {
            Self::Metric => format!("{kilograms:.1} kg"),
            Self::Imperial => format!("{:.1} lb", kilograms / POUND),
        }
    }

    /// Speed and, for runners, the same as pace: 10.0 km/h (6:00 /km).
    pub fn speed(self, mps: f64) -> String {
        let (meters, unit) = self.long();
        let per_hour = match self {
            Self::Metric => "km/h",
            Self::Imperial => "mph",
        };
        let speed = format!("{:.1} {per_hour}", mps * 3600.0 / meters);
        if mps <= 0.0 {
            return speed;
        }
        let pace = (meters / mps).round() as u64;
        format!("{speed} ({}:{:02} /{unit})", pace / 60, pace % 60)
    }

    /// Metres in the unit for distances, and its symbol.
    const fn long(self) -> (f64, &'static str) {
        match self {
            Self::Metric => (1000.0, "km"),
            Self::Imperial => (MILE, "mi"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Units::{Imperial, Metric};

    #[test]
    fn values_are_converted() {
        assert_eq!(Metric.distance_with_unit(42195.0), "42.20 km");
        assert_eq!(Imperial.distance_with_unit(42195.0), "26.22 mi");
        assert_eq!(Metric.elevation(1000.0), "1000 m");
        assert_eq!(Imperial.elevation(1000.0), "3281 ft");
        assert_eq!(Metric.weight(72.04), "72.0 kg");
        assert_eq!(Imperial.weight(72.0), "158.7 lb");
    }

    #[test]
    fn speeds_have_a_pace() {
        assert_eq!(Metric.speed(10.0 / 3.6), "10.0 km/h (6:00 /km)");
        assert_eq!(Metric.speed(2.7789), "10.0 km/h (6:00 /km)");
        assert_eq!(Metric.speed(0.0), "0.0 km/h");
        // 10 miles in 80 minutes
        assert_eq!(Imperial.speed(16093.44 / 4800.0), "7.5 mph (8:00 /mi)");
    }
}
