mod errors;
mod gears;
mod telemetry;

pub use errors::GearError;
pub use gears::Gears;

use polyfit::{ChebyshevFit, MonomialPolynomial as Monomial};
use std::fs::File;
use std::io::{BufReader, BufRead};
use std::path::Path;

use telemetry::PullTelemetry;

static CHEBYSHEV_DEGREE: usize = 4; // Degree of Chebyshev polynomial to fit to the power curve
static TELEMETRY_SKIP_LINES: usize = 50; // How many lines to skip to avoid clutch slip in input file

#[derive(Debug)]
pub struct GearData<'a> {
    gears: Gears,
    power_curve_integral: Monomial<'a, f64>,
    min_rpm: f64,
    max_rpm: f64,
    max_hp: f64,
}

impl<'a> GearData<'a> {
    // Builds a GearData instance from a JSONL file containing telemetry data
    pub fn from_jsonl<P: AsRef<Path>>(
        first_gear_ratio: f64,
        last_gear_ratio: f64,
        num_gears: usize,
        target_speed: usize,
        path: P,
    ) -> Result<Self, GearError> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        Self::from_reader(
            first_gear_ratio,
            last_gear_ratio,
            num_gears,
            target_speed,
            reader,
        )
    }

    // Builds a GearData instance from a BufRead reader of telemetry data
    pub fn from_reader<R: BufRead>(
        first_gear_ratio: f64,
        last_gear_ratio: f64,
        num_gears: usize,
        target_speed: usize,
        reader: R,
    ) -> Result<Self, GearError> {
        Self::validate_config(first_gear_ratio, last_gear_ratio, num_gears, target_speed)?;

        let telemetry = PullTelemetry::from_reader(reader, target_speed)?;
        let power_curve_integral = Self::integrate_power_curve(&telemetry.power_graph)?;

        let calibrated_top_gear = Self::calibrate_top_gear(
            last_gear_ratio,
            target_speed,
            telemetry.rpm_at_target_speed,
            telemetry.max_rpm,
        );
        if first_gear_ratio <= calibrated_top_gear {
            return Err(GearError::InvalidConfig(
                "calibrated top gear exceeds first_gear_ratio".into(),
            ));
        }
        let gears = Gears::new_dispersed(first_gear_ratio, calibrated_top_gear, num_gears);
        
        Ok(GearData {
            gears,
            power_curve_integral,
            min_rpm: telemetry.min_rpm,
            max_rpm: telemetry.max_rpm,
            max_hp: telemetry.max_hp,
        })
    }

    // Optimizes the gear ratios using threshold acceptance to find
    // the gear configuration that minimizes the cost function
    pub fn optimize_gears(&mut self, trials: usize) -> Result<(), GearError> {
        if trials == 0 {
            return Err(GearError::InvalidConfig("trials must be a positive integer".into()));
        }

        let mut optimal_gears = self.gears.clone();
        let mut global_min_cost = self.cost_function();
        let mut current_state_cost = global_min_cost;
        
        let mut manip_factor = 0.5;
        let starting_temperature = self.estimate_initial_temp(manip_factor, 100);
        let mut current_temp = starting_temperature as f64;

        let final_temp: f64 = 0.001;
        let final_manip_factor: f64 = 0.001;

        let temp_alpha = (final_temp / current_temp).powf(1.0 / trials as f64);
        let manip_alpha = (final_manip_factor / manip_factor).powf(1.0 / trials as f64);

        for i in 0..trials {
            let current_state = if i == trials * 9 / 10 {
                self.gears = optimal_gears.clone();
                current_state_cost = global_min_cost;
                optimal_gears.clone()
            } else {
                self.gears.clone()
            };

            self.gears.manipulate_gears(manip_factor);

            let test_cost = self.cost_function();
            if test_cost > current_state_cost + current_temp {
                self.gears = current_state;
            } else {
                current_state_cost = test_cost;

                if test_cost < global_min_cost {
                    // println!("New Max! {}", test_cost);
                    optimal_gears = self.gears.clone();
                    global_min_cost = test_cost;
                }
            }

            current_temp *= temp_alpha;
            manip_factor *= manip_alpha;
        }

        self.gears = optimal_gears;
        Ok(())
    }

    pub fn gears(&self) -> &Gears {
        &self.gears
    }

    pub fn print(&self) {
        self.gears.print();
    }

    pub fn print_verbose(&self) {
        println!("Min RPM: {:.1}", self.min_rpm);
        println!("Max RPM: {:.1}", self.max_rpm);
        println!("Max HP: {:.1}", self.max_hp);
        println!("Power Curve Integral: {:?}", self.power_curve_integral);
        self.gears.print();
    }

    fn estimate_initial_temp(&mut self, initial_step: f64, samples: usize) -> f64 {
        let base_gears = self.gears.clone();
        let base_cost = self.cost_function();
        let max_penalty = self.max_hp * (self.gears.num_gears() - 1) as f64;
        let mut uphill_deltas = Vec::with_capacity(samples);

        for _ in 0..samples {
            self.gears.manipulate_gears(initial_step);

            let cost = self.cost_function();
            let delta = cost - base_cost;

            if delta > 0.0 && cost < max_penalty {
                uphill_deltas.push(delta);
            }

            self.gears = base_gears.clone();
        }

        if uphill_deltas.is_empty() {
            return 0.05 * self.max_hp;
        }

        uphill_deltas.sort_by(|a, b| a.total_cmp(b));
        let idx = ((uphill_deltas.len() - 1) as f64 * 0.85) as usize;
        uphill_deltas[idx]
    }



    // Validates the gear configuration parameters
    fn validate_config(
        first_gear_ratio: f64,
        last_gear_ratio: f64,
        num_gears: usize,
        target_speed: usize,
    ) -> Result<(), GearError> {
        if num_gears < 3 {
            return Err(GearError::InvalidConfig(
                "num_gears must be at least 3".into(),
            ));
        }
        if first_gear_ratio <= 0.0 || last_gear_ratio <= 0.0 {
            return Err(GearError::InvalidConfig(
                "gear ratios must be positive".into(),
            ));
        }
        if first_gear_ratio <= last_gear_ratio {
            return Err(GearError::InvalidConfig(
                "first_gear_ratio must be greater than last_gear_ratio".into(),
            ));
        }
        if target_speed == 0 {
            return Err(GearError::InvalidConfig(
                "target_speed must be greater than 0".into(),
            ));
        }
        Ok(())
    }

    // Integrates the power curve using Chebyshev polynomial fitting and returns the integral as a monomial
    fn integrate_power_curve(power_graph: &[(f64, f64)]) -> Result<Monomial<'a, f64>, GearError> {
        let power_curve = ChebyshevFit::new(power_graph, CHEBYSHEV_DEGREE)
            .map_err(|e| GearError::CurveFit(format!("Chebyshev fit failed: {e:?}")))?;

        power_curve
            .as_monomial()
            .map_err(|e| GearError::CurveFit(format!("monomial conversion failed: {e:?}")))?
            .integral(Some(0.0))
            .map_err(|e| GearError::CurveFit(format!("integration failed: {e:?}")))
    }

    // Adjusts the top gear ratio based on the target speed and RPMs
    fn calibrate_top_gear(
        last_gear_ratio: f64,
        target_speed: usize,
        rpm_at_target_speed: f64,
        max_rpm: f64,
    ) -> f64 {
        let current_rpm_to_speed = target_speed as f64 / rpm_at_target_speed;
        let theoretical_rpm_to_speed = target_speed as f64 / max_rpm;
        current_rpm_to_speed / theoretical_rpm_to_speed * last_gear_ratio
    }

    // Calculates the average horsepower between two gears based on the power curve integral
    pub fn calculate_avg_hp(&self, current_gear: f64, next_gear: f64) -> Option<f64> {
        let mut max_avg_hp = f64::MIN;
        let gear_ratio = next_gear / current_gear;

        let start_rpm = self.max_rpm * 0.6667;
        let step_size = (self.max_rpm * 0.3333) / 19.0;

        for i in 0..20 {
            let shift_rpm = start_rpm + (i as f64) * step_size;
            let landing_rpm = shift_rpm * gear_ratio;

            if landing_rpm < self.min_rpm {
                continue;
            }

            let shift_integral = self.power_curve_integral.y(shift_rpm);
            let landing_integral = self.power_curve_integral.y(landing_rpm);
            let area = shift_integral - landing_integral;
            let average_hp = area / (shift_rpm - landing_rpm);

            if average_hp > max_avg_hp {
                max_avg_hp = average_hp;
            }
        }
        if max_avg_hp == f64::MIN {
            None
        } else {
            Some(max_avg_hp)
        }
    }

    // Calculates the cost function based on the average horsepower between gears
    // versus the maximum possible horsepower, lower difference = better
    fn cost_function(&self) -> f64 {
        let mut sum = 0.0;
        for i in 0..(self.gears.num_gears() - 1) {
            if let Some(avg_hp) = self.calculate_avg_hp(self.gears.gears[i], self.gears.gears[i + 1]) {
                sum += avg_hp;
            } else {
                sum = 0.0;
                break;
            }
        }
        self.max_hp * (self.gears.num_gears() - 1) as f64 - sum
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Builds synthetic JSONL telemetry:
    /// - 50 skipped clutch-slip lines
    /// - a brief post-launch RPM dip (3000 -> 2500)
    /// - a clean pull from 2600 to 8000 RPM with a quadratic HP curve peaking at 6500 RPM
    fn mock_telemetry_jsonl() -> String {
        let mut lines = Vec::new();

        // 50 lines skipped by TELEMETRY_SKIP_LINES
        for _ in 0..TELEMETRY_SKIP_LINES {
            lines.push(r#"{"rpm": 4000.0, "speed_mph": 10.0, "horsepower": 100.0}"#.to_string());
        }

        // Post-launch RPM settling down to trough
        lines.push(r#"{"rpm": 3000.0, "speed_mph": 30.0, "horsepower": 150.0}"#.to_string());
        lines.push(r#"{"rpm": 2500.0, "speed_mph": 35.0, "horsepower": 160.0}"#.to_string());

        // Clean pull: 2600 -> 8000 RPM (step 200)
        for step in 0..=27 {
            let rpm = 2600.0 + (step as f64) * 200.0;
            let speed = rpm * 0.025; // Hits 200 mph at 8000 RPM
            // Parabola peaking at 500 HP around 6500 RPM
            let hp = 500.0 - 0.000015 * (rpm - 6500.0).powi(2);
            lines.push(format!(
                r#"{{"rpm": {rpm}, "speed_mph": {speed}, "horsepower": {hp}}}"#
            ));
        }

        // Simulated rev-limiter bounce at the end
        lines.push(r#"{"rpm": 7800.0, "speed_mph": 198.0, "horsepower": 10.0}"#.to_string());
        lines.push(r#"{"rpm": 7950.0, "speed_mph": 199.0, "horsepower": 450.0}"#.to_string());

        lines.join("\n")
    }

    #[test]
    fn dispersed_gears_are_strictly_descending() {
        let gears = Gears::new_dispersed(3.2, 0.85, 6);
        let ratios = gears.ratios();

        assert_eq!(ratios.len(), 6);
        assert!((ratios[0] - 3.2).abs() < 1e-6);
        assert!((ratios[5] - 0.85).abs() < 1e-6);
        assert!(ratios.windows(2).all(|w| w[0] > w[1]));
    }

    #[test]
    fn telemetry_ignores_clutch_slip_trough_and_rev_limiter() {
        let data = mock_telemetry_jsonl();
        let telemetry = PullTelemetry::from_reader(Cursor::new(data), 180).unwrap();

        assert_eq!(telemetry.min_rpm, 2600.0);
        assert_eq!(telemetry.max_rpm, 8000.0);
        // 28 clean points; bounce lines at 7800 and 7950 must be excluded
        assert_eq!(telemetry.power_graph.len(), 28);
    }

    #[test]
    fn rejects_invalid_config_and_unreached_speed() {
        let data = mock_telemetry_jsonl();

        let err = GearData::from_reader(3.0, 0.9, 2, 180, Cursor::new(&data)).unwrap_err();
        assert!(matches!(err, GearError::InvalidConfig(_)));

        let err = GearData::from_reader(3.0, 0.9, 6, 250, Cursor::new(&data)).unwrap_err();
        assert!(matches!(err, GearError::TargetSpeedNotReached { .. }));
    }

    #[test]
    fn optimizer_improves_or_preserves_cost_and_keeps_gears_ordered() {
        let data = mock_telemetry_jsonl();
        let mut gear_data = GearData::from_reader(3.2, 0.85, 6, 180, Cursor::new(data)).unwrap();

        let initial_cost = gear_data.cost_function();
        if let Err(_) = gear_data.optimize_gears(500) {
            panic!("Failed to optimize gears");
        }
        let final_cost = gear_data.cost_function();

        assert!(final_cost <= initial_cost);
        assert!(gear_data.gears().ratios().windows(2).all(|w| w[0] > w[1]));
    }
}
