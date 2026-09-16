use std::io::{self, BufRead};
use std::fs::File;
use serde::{Deserialize};
use polyfit::{
    ChebyshevFit,
    MonomialPolynomial as Monomial,
    plot
};

#[derive(Deserialize, Debug)]
struct TelemetryLine {
    rpm: f64,
    speed_mph: f64,
    horsepower: f64,
}

#[derive(Clone)]
pub struct Gears {
    gears: Vec<f64>,
}

impl Gears {
    pub fn new(gears: Vec<f64>) -> Self {
        Gears { gears }
    }

    pub fn new_dispersed(first_gear: f64, last_gear: f64, num_gears: usize) -> Self {
        let mut gears = Vec::new();
        let x1 = 0.0;
        let y1 = first_gear;
        let x2: f64 = (num_gears - 1) as f64;
        let y2 = last_gear;
            
        let h = (y2 * x2 - y1 * x1) / (y2 - y1);
        let a = y1 * (x1 - h);

        for i in 0..num_gears {
            let x = i as f64;
            let y = a / (x - h);
            gears.push(y);
        }
        Gears { gears }
    }

    pub fn num_gears(&self) -> usize {
        self.gears.len()
    }

    pub fn set_gear(&mut self, index: usize, ratio: f64) {
        if index < self.gears.len() {
            self.gears[index] = ratio;
        }
    }

    fn manipulate_gears(&mut self, manip_factor: f64) {
        let factor = 0.3 * manip_factor;
        let gear = rand::random_range(1..self.num_gears() - 1);
        let direction = rand::random_range(0..=1) * 2 - 1;

        self.gears[gear] += factor * direction as f64;
        if self.gears[gear + 1] > self.gears[gear] {
            self.set_gear(gear, self.gears[gear + 1] + 0.01);
        } else if self.gears[gear - 1] < self.gears[gear] {
            self.set_gear(gear, self.gears[gear - 1] - 0.01);
        }
    }

    pub fn print(&self) {
        for i in 0..self.num_gears() {
            println!("Gear {}: {:.2}", i + 1, self.gears[i]);
        }
    }
}

pub struct GearData<'a> {
    gears: Gears,
    power_curve_integral: Monomial<'a, f64>,
    min_rpm: f64,
    max_rpm: f64,
    max_hp: f64,
}

impl GearData<'_> {
    pub fn new(first_gear_ratio: f64, last_gear_ratio: f64, num_gears: usize, target_speed: usize, filename: String) -> Result<Self, io::Error> {
        let mut gears = Gears::new_dispersed(first_gear_ratio, last_gear_ratio, num_gears);
        let f = File::open(filename)?;
        let reader = io::BufReader::new(f);

        let mut power_graph: Vec<(f64, f64)> = Vec::new();
        let mut last_rpm = f64::MAX;

        let mut min_rpm = 0.0;
        let mut max_rpm = 0.0;
        let mut rpm_pass_target_speed = 0.0;

        let mut max_hp = 0.0;

        for line in reader.lines().skip(50) {
            let telemetry_line: TelemetryLine = serde_json::from_str(&line?)?;
            if telemetry_line.rpm <= last_rpm {
                last_rpm = telemetry_line.rpm;
                continue;
            }
            if min_rpm == 0.0 {
                min_rpm = telemetry_line.rpm;
            }
            if telemetry_line.rpm > max_rpm {
                max_rpm = telemetry_line.rpm;
            }
            if rpm_pass_target_speed == 0.0 && telemetry_line.speed_mph >= target_speed as f64 {
                rpm_pass_target_speed = telemetry_line.rpm;
            }
            if telemetry_line.horsepower > max_hp {
                max_hp = telemetry_line.horsepower;
            }
            power_graph.push((telemetry_line.rpm, telemetry_line.horsepower));
            last_rpm = telemetry_line.rpm;
        }

        if rpm_pass_target_speed == 0.0 {
            panic!("Target speed not reached in telemetry data");
        }

        let power_curve = ChebyshevFit::new(&power_graph, 7).expect("Failed to fit power curve");
        let power_curve_integral = power_curve
            .as_monomial()
            .expect("Failed to convert to monomial")
            .integral(Some(0.0))
            .unwrap();
        
        plot!(&power_graph);
        let current_rpm_to_speed = target_speed as f64/ rpm_pass_target_speed;
        let theoretical_rpm_to_speed = target_speed as f64/ max_rpm;
        let perfect_top_gear = current_rpm_to_speed / theoretical_rpm_to_speed * last_gear_ratio;
        gears.set_gear(num_gears - 1, perfect_top_gear);

        Ok(GearData {
            gears,
            power_curve_integral,
            min_rpm,
            max_rpm,
            max_hp,
        })
    }

    fn calculate_avg_hp(&self, current_gear: f64, next_gear: f64) -> f64 {
        let mut max_avg_hp = f64::MIN;
        let gear_ratio = next_gear / current_gear;
        
        let start_rpm = self.max_rpm * 0.6667;
        let step_size = (self.max_rpm * 0.3333) / 19.0;
    
        for i in 0..20 {
            let shift_rpm = start_rpm + (i as f64) * step_size;
            let landing_rpm = shift_rpm * gear_ratio;
    
            // Lethal penalty check
            if landing_rpm < self.min_rpm {
                return f64::MIN;
            }
    
            let shift_integral = self.power_curve_integral.y(shift_rpm);
            let landing_integral = self.power_curve_integral.y(landing_rpm);
            let area = shift_integral - landing_integral;
            let average_hp = area / (shift_rpm - landing_rpm);
            
            if average_hp > max_avg_hp {
                max_avg_hp = average_hp;
            }
        }
        max_avg_hp
    }

    fn cost_function(&self) -> f64{
        let mut sum = 0.0;
        for i in 0..(self.gears.num_gears() - 1) {
            let avg_hp = self.calculate_avg_hp(self.gears.gears[i], self.gears.gears[i + 1]);
            sum += avg_hp;
        }
        let loss = self.max_hp * self.gears.num_gears() as f64 - sum;
        loss
    }

    pub fn optimize_gears(&mut self, trials: usize, starting_temperature: usize) {
        let mut optimal_gears = self.gears.clone();
        let mut global_min_cost = self.cost_function();
        let mut current_state_cost = global_min_cost;

        // Temperature definition
        let mut current_temp = starting_temperature as f64;
        let mut manip_factor = 0.5;

        let final_temp: f64 = 0.001;
        let final_manip_factor: f64 = 0.001;

        let temp_alpha = (final_temp / current_temp).powf(1.0 / trials as f64);
        let manip_alpha = (final_manip_factor / manip_factor).powf(1.0 / trials as f64);

        for i in 0..trials {
            let current_state = if i == trials * 9 / 10 {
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
                    println!("New Max! {}", test_cost);
                    optimal_gears = self.gears.clone();
                    global_min_cost = test_cost;
                }
            }

            current_temp *= temp_alpha;
            manip_factor *= manip_alpha;
        }

        self.gears = optimal_gears.clone();
    }

    pub fn print(&self) {
        self.gears.print();
    }
}



