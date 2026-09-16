use gear_opt_rewrite::*;

fn main() {
    let mut gears = GearData::new(4.17, 0.62, 7, 290, "Powercurve.jsonl".to_string()).unwrap();
    gears.optimize_gears(100000, 500);
    gears.print();
}