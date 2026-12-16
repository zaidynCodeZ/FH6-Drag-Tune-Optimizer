# Forza Gear Ratio Optimizer

A hybrid Python + Rust tool that captures live Forza UDP telemetry during a top-gear acceleration pull and optimizes your transmission's gear ratios to maximize average horsepower across shifts.

## Features

* **Live Telemetry Capture:** Listens to Forza's "Data Out" UDP stream (`port 9999`) and logs `rpm`, `speed_mph`, and `horsepower` to a `.jsonl` file.
* **Automatic Top-Gear Calibration:** Scales your final gear ratio so the car hits your target top speed right at redline.
* **Self-Tuning Optimizer:** Fits and integrates the engine's power curve, initializes intermediate gears along a hyperbolic curve, and optimizes them using threshold acceptance with automatic initial temperature estimation.
* **Standalone CLI & JSON Output:** Run the Rust optimizer directly from the command line, inspect verbose curve diagnostics, or output raw JSON for scripting.

## Project Structure

```text
.
├── powercurve_gen.py   # Captures Forza UDP telemetry and invokes the optimizer
└── src/
    ├── main.rs         # Clap CLI entrypoint
    ├── lib.rs          # GearData, power-curve integration, threshold acceptance, and tests
    ├── telemetry.rs    # JSONL parser with clutch-slip and rev-limiter filtering
    ├── gears.rs        # Gear ratio representation, hyperbolic dispersion, and mutation
    └── errors.rs       # Structured error handling (thiserror)
```

## Prerequisites

* **Rust** (latest stable toolchain with `cargo`)
* **Python 3** (standard library only—no external pip packages required)
* **Forza** with **Data Out** enabled in the in-game HUD/Gameplay settings:
  * **Data Out IP Address:** Your machine's local IP (or `127.0.0.1` if running locally)
  * **Data Out IP Port:** `9999`

## Usage

### 1. Automated Workflow (Forza + Python)

1. Tune your car's **1st gear** for launch and your **top gear** long enough to reach your desired target speed.
2. Run the telemetry script:

   ```bash
   python3 powercurve_gen.py
   ```
3. Enter your first gear ratio, current top gear ratio, and target top speed (mph) when prompted.
4. On a long straightaway in your car's **top gear**, hold full throttle until RPM peaks, then release.
5. The script saves the pull to `Powercurve.jsonl`, runs the Rust optimizer, and prints your optimized gear ratios.

### 2. Standalone CLI (Rust)

You can also run the optimizer directly against any existing `.jsonl` telemetry file:

```bash
cargo run --release -- \
  --file Powercurve.jsonl \
  --first-gear 4.17 \
  --last-gear 0.70 \
  --num-gears 6 \
  --target-speed 200
```

#### CLI Options

| Flag | Description | Default |
| :--- | :--- | :--- |
| `-f, --file <PATH>` | Path to the JSONL telemetry file | *(required)* |
| `--first-gear <FLOAT>` | First gear ratio (e.g., `3.20`) | *(required)* |
| `--last-gear <FLOAT>` | Top gear ratio used during the telemetry pull (e.g., `0.85`) | *(required)* |
| `-g, --num-gears <INT>` | Total number of gears (must be $\ge 3$) | *(required)* |
| `-s, --target-speed <INT>` | Target top speed in mph | *(required)* |
| `-t, --trials <INT>` | Number of optimization iterations | `10000` |
| `--json` | Print optimized gear ratios as a JSON array | `false` |
| `-v, --verbose` | Print RPM/HP bounds and polynomial coefficients alongside ratios | `false` |

## How It Works

1. **Telemetry Filtering:** Skips the first 50 packets to avoid initial clutch slip, waits for post-launch RPMs to bottom out, and records strictly increasing RPM points to ignore rev-limiter bounces.
2. **Power Curve Modeling:** Fits a 4th-degree Chebyshev polynomial to the `(rpm, horsepower)` pull and computes its monomial integral for fast average-horsepower evaluation over any RPM band.
3. **Top-Gear Calibration:** Adjusts the final gear ratio using the recorded RPM at `target_speed` relative to `max_rpm`, then disperses intermediate gears along a hyperbolic curve.
4. **Optimization:** Estimates an initial acceptance threshold empirically from 100 sample mutations, then runs threshold acceptance with exponential decay on both temperature and mutation step size.

## Running Tests

Run the Rust unit test suite (uses in-memory synthetic telemetry via `io::Cursor`):

```bash
cargo test
```

## Roadmap

* \[ \] Clean up and harden `powercurve_gen.py` telemetry recording
* \[ \] Replace Chebyshev polynomial fitting with a cumulative trapezoidal integral to eliminate curve overshoot
* \[ \] Upgrade the cost function to a time-weighted $\Delta(v^2) / \text{avg\_hp}$ model to weight taller gears by acceleration time