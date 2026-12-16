use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;

use engine::{GearData, GearError};

#[derive(Parser, Debug)]
#[command(
    name = "forza-gear-opt",
    about = "Optimizes Forza gear ratios from top-gear JSONL telemetry"
)]
struct Cli {
    /// Path to the JSONL telemetry file
    #[arg(short, long)]
    file: PathBuf,

    /// First gear ratio (e.g., 3.20)
    #[arg(long)]
    first_gear: f64,

    /// Current top gear ratio used during the telemetry pull (e.g., 0.85)
    #[arg(long)]
    last_gear: f64,

    /// Total number of gears (must be >= 3)
    #[arg(short = 'g', long)]
    num_gears: usize,

    /// Target top speed in mph
    #[arg(short = 's', long)]
    target_speed: usize,

    /// Number of optimization iterations
    #[arg(short, long, default_value_t = 10_000)]
    trials: usize,

    /// Starting temperature for threshold acceptance
    // #[arg(long, default_value_t = 50)]
    // temp: usize,

    #[arg(long)]
    json: bool,

    #[arg(short = 'v', long)]
    verbose: bool,
}

/*
Example call:
cargo run --release -- \
  --file ../Powercurve.jsonl \
  --first-gear 3.20 \
  --last-gear 0.85 \
  --num-gears 6 \
  --target-speed 200
*/
fn run(cli: Cli) -> Result<(), GearError> {
    let mut gear_data = GearData::from_jsonl(
        cli.first_gear,
        cli.last_gear,
        cli.num_gears,
        cli.target_speed,
        &cli.file,
    )?;

    gear_data.optimize_gears(cli.trials)?;

    if cli.json {
        println!("{}", serde_json::to_string(gear_data.gears().ratios()).unwrap());
    } else if cli.verbose {
        gear_data.print_verbose();
    } else {
        println!("Optimized Gear Ratios:");
        gear_data.print();
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("Error: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
