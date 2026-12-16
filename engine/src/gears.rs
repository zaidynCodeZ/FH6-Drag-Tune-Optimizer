#[derive(Clone, Debug)]
pub struct Gears {
    pub gears: Vec<f64>,
}

impl Gears {
    pub fn new(gears: Vec<f64>) -> Self {
        Gears { gears }
    }

    // Creates a new Gears instance with ratios dispersed along a hyperbolic 
    // curve between first and last
    pub fn new_dispersed(first_gear: f64, last_gear: f64, num_gears: usize) -> Self {
        let mut gears = Vec::with_capacity(num_gears);
        let x1 = 0.0;
        let y1 = first_gear;
        let x2 = (num_gears - 1) as f64;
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

    pub fn ratios(&self) -> &[f64] {
        &self.gears
    }

    pub fn set_gear(&mut self, index: usize, ratio: f64) {
        if index < self.gears.len() {
            self.gears[index] = ratio;
        }
    }

    // Randomly chooses an intermediate gear to mutate
    // and adjusts it by a factor, then bounds the gear ratio
    pub fn manipulate_gears(&mut self, manip_factor: f64) {
        let factor = 0.3 * manip_factor;
        let gear = rand::random_range(1..self.num_gears() - 1);
        let direction = rand::random_range(0..=1) * 2 - 1;

        self.gears[gear] += factor * direction as f64;
        if self.gears[gear + 1] >= self.gears[gear] {
            self.set_gear(gear, self.gears[gear + 1] + 0.01);
        } else if self.gears[gear - 1] <= self.gears[gear] {
            self.set_gear(gear, self.gears[gear - 1] - 0.01);
        }
    }

    pub fn print(&self) {
        for (i, ratio) in self.gears.iter().enumerate() {
            println!("Gear {}: {:.2}", i + 1, ratio);
        }
    }
}