//! Thin-wire Neumann and electrostatic potential integrals above a PEC plane.
use super::{C, Geometry, Matrix};
use std::f64::consts::PI;
struct Segment {
    x: f64,
    z: f64,
    ux: f64,
    uz: f64,
    len: f64,
}

// Integral of 1/R over two segments. Integrate the source analytically,
// then apply eight-point Gauss-Legendre quadrature on the observation line.
fn kernel(a: &Segment, b: &Segment, d2: f64, image: bool) -> f64 {
    if !image && std::ptr::eq(a, b) {
        let d = d2.sqrt();
        return 2. * (a.len * (a.len / d).asinh() - a.len.hypot(d) + d);
    }
    let sign = if image { -1. } else { 1. };
    let mut sum = 0.;
    for (node, weight) in [
        (0.9602898564975363, 0.1012285362903763),
        (0.7966664774136267, 0.2223810344533745),
        (0.525532409916329, 0.3137066458778873),
        (0.1834346424956498, 0.362683783378362),
    ] {
        for u in [-node, node] {
            let t = 0.5 * a.len * (1. + u);
            let x = a.x + t * a.ux - b.x;
            let z = sign * (a.z + t * a.uz) - b.z;
            let projection = x * b.ux + z * b.uz;
            let d = ((x * b.uz - z * b.ux).powi(2) + d2).sqrt();
            sum += weight * ((projection / d).asinh() + ((b.len - projection) / d).asinh());
        }
    }
    sum * a.len * 0.5
}

pub(super) fn integrate(g: Geometry, steps: usize) -> (f64, Matrix, Vec<Vec<C>>) {
    let path = g.path(steps);
    let mut segments: Vec<_> = path
        .windows(2)
        .map(|p| {
            let dx = p[1][0] - p[0][0];
            let dz = p[1][1] - p[0][1];
            let len = dx.hypot(dz);
            Segment {
                x: p[0][0],
                z: p[0][1],
                ux: dx / len,
                uz: dz / len,
                len,
            }
        })
        .collect();
    let length = segments.iter().map(|s| s.len).sum::<f64>();
    let wire_end = segments.len();
    if g.vertical_ports {
        // Each port is a current path to the plane, with the same effective
        // magnetic radius as the bond. No port loss or charge is included.
        let count = steps / 2;
        for (x, h, uz) in [(0., g.clearance + g.step, 1.), (g.span, g.clearance, -1.)] {
            let len = h / count as f64;
            for i in 0..count {
                let z = if uz > 0. {
                    i as f64 * len
                } else {
                    h - i as f64 * len
                };
                segments.push(Segment {
                    x,
                    z,
                    ux: 0.,
                    uz,
                    len,
                });
            }
        }
    }
    // Translation symmetry gives one integral per pitch offset.
    let mut bands = Vec::new();
    for k in 0..g.count {
        let gap2 = (k as f64 * g.pitch).powi(2);
        let regularized = if k == 0 {
            (g.diameter / 2.).powi(2)
        } else {
            gap2
        };
        let (mut l, mut p) = (0., 0.);
        for (i, a) in segments.iter().enumerate() {
            for (j, b) in segments.iter().enumerate() {
                let direct = kernel(a, b, regularized, false);
                let wire_pair = i < wire_end && j < wire_end;
                let mirror = kernel(a, b, if wire_pair { gap2 } else { regularized }, true);
                // A PEC reverses tangential current and preserves normal current.
                l += a.ux * b.ux * (direct - mirror) + a.uz * b.uz * (direct + mirror);
                if wire_pair {
                    p += direct - mirror;
                }
            }
        }
        bands.push((
            l * 1e-4,
            C::from(p * 1e-9 / (4. * PI * 8.8541878128e-12 * g.er * length * length)),
        ));
    }
    let n = g.count;
    let l = (0..n)
        .map(|i| (0..n).map(|j| bands[i.abs_diff(j)].0).collect())
        .collect();
    let p = (0..n)
        .map(|i| (0..n).map(|j| bands[i.abs_diff(j)].1).collect())
        .collect();
    (length, l, p)
}
