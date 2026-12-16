use std::io;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum GearError {
    #[error("failed to read telemetry file: {0}")]
    Io(#[from] io::Error),

    #[error("failed to parse telemetry JSON on line {line}: {source}")]
    JsonParse {
        line: usize,
        #[source]
        source: serde_json::Error,
    },

    #[error("invalid gear configuration: {0}")]
    InvalidConfig(String),

    #[error("target speed of {target} mph was never reached (max recorded: {max_reached:.1} mph)")]
    TargetSpeedNotReached { target: usize, max_reached: f64 },

    #[error("not enough valid telemetry points to fit power curve (found {found}, need at least {required})")]
    InsufficientData { found: usize, required: usize },

    #[error("power curve math failed: {0}")]
    CurveFit(String),
}