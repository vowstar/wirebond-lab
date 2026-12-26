//! Report the external PEC quantities for the openEMS comparison.
use wirebond_core::{Geometry, Model};
fn main() {
    println!("ports,span_um,rise_um,external_nH,C_fF,delta_nH,delta_fF");
    for vertical_ports in [false, true] {
        let mut reference = None;
        for (span, rise) in [(1000., 0.), (2000., 0.), (1000., 120.)] {
            let g = Geometry {
                vertical_ports,
                span,
                rise,
                step: 0.,
                clearance: 100.,
                diameter: 30.,
                count: 1,
                er: 1.,
                ..Geometry::default()
            };
            let m = Model::new(g).expect("valid fixture");
            let (l, c) = (m.external[0][0], m.c_total);
            let (l0, c0) = *reference.get_or_insert((l, c));
            println!(
                "{vertical_ports},{span},{rise},{l:.6},{c:.6},{:.6},{:.6}",
                l - l0,
                c - c0
            );
        }
    }
}
