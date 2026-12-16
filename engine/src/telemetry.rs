use std::io::BufRead;

use crate::GearError;

use serde::Deserialize;



#[derive(Deserialize, Debug)]
struct TelemetryLine {
    rpm: f64,
    speed_mph: f64,
    horsepower: f64,
}

// Get telemetry data from a JSONL file and store it 
// in a struct
pub struct PullTelemetry {
    pub power_graph: Vec<(f64, f64)>,
    pub min_rpm: f64,
    pub max_rpm: f64,
    pub max_hp: f64,
    pub rpm_at_target_speed: f64,
}

impl PullTelemetry {
    // Initialize struct using a BufRead reader of the JSONL file
    pub fn from_reader<R: BufRead>(reader: R, target_speed: usize) -> Result<Self, GearError> {
        let mut power_graph = Vec::new();
        let mut last_rpm = f64::MAX;

        let mut min_rpm = 0.0;
        let mut max_rpm = 0.0;
        let mut max_speed = 0.0;
        let mut rpm_at_target_speed = 0.0;
        let mut max_hp = 0.0;

        for (idx, line) in reader.lines().enumerate().skip(crate::TELEMETRY_SKIP_LINES) {
            let line = line?;
            let entry: TelemetryLine =
                serde_json::from_str(&line).map_err(|source| GearError::JsonParse {
                    line: idx + 1,
                    source,
                })?;

            if power_graph.is_empty() {
                if entry.rpm <= last_rpm {
                    last_rpm = entry.rpm;
                    continue;
                }
            } else if entry.rpm <= max_rpm {
                continue;
            }

            if min_rpm == 0.0 {
                min_rpm = entry.rpm;
            }
            if entry.rpm > max_rpm {
                max_rpm = entry.rpm;
            }
            if entry.speed_mph > max_speed {
                max_speed = entry.speed_mph;
            }
            if rpm_at_target_speed == 0.0 && entry.speed_mph >= target_speed as f64 {
                rpm_at_target_speed = entry.rpm;
            }
            if entry.horsepower > max_hp {
                max_hp = entry.horsepower;
            }

            power_graph.push((entry.rpm, entry.horsepower));
        }

        if power_graph.len() <= crate::CHEBYSHEV_DEGREE {
            return Err(GearError::InsufficientData {
                found: power_graph.len(),
                required: crate::CHEBYSHEV_DEGREE + 1,
            });
        }

        if rpm_at_target_speed == 0.0 {
            return Err(GearError::TargetSpeedNotReached {
                target: target_speed,
                max_reached: max_speed,
            });
        }

        Ok(Self {
            power_graph,
            min_rpm,
            max_rpm,
            max_hp,
            rpm_at_target_speed,
        })
    }
}