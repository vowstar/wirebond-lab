//! Time a complete rebuild versus selecting a cached geometry.
use std::hint::black_box;
use std::time::Instant;
use wirebond_core::{Geometry, Model};
fn main() {
    for count in [1, 2, 6] {
        let geometry = Geometry {
            count,
            vertical_ports: true,
            ..Geometry::default()
        };
        let start = Instant::now();
        for _ in 0..20 {
            let m = Model::new(black_box(geometry)).expect("valid geometry");
            for i in 0..=160 {
                black_box(
                    m.at(10f64.powf(i as f64 / 32. - 3.))
                        .expect("valid frequency"),
                );
            }
        }
        let elapsed = start.elapsed() / 20;
        let m = Model::new(geometry).expect("valid geometry");
        let start = Instant::now();
        for i in 1..=1000 {
            black_box(m.at(i as f64 * 0.01).expect("valid frequency"));
        }
        println!(
            "{count} wires, geometry + 161 points {elapsed:?}, one cached point {:?}",
            start.elapsed() / 1000
        );
    }
}
