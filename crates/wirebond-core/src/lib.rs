//! Quasi-static model for identical bond wires tied together at both ends.
//! Geometry in micrometres. Electrical results use GHz, ohms, nH and fF.
mod field;
use num_complex::Complex64 as C;
use std::f64::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Metal {
    #[default]
    Gold,
    Copper,
    Aluminium,
}
impl Metal {
    pub fn rho(self) -> f64 {
        match self {
            Self::Gold => 2.44e-8,
            Self::Copper => 1.68e-8,
            Self::Aluminium => 2.82e-8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub span: f64,
    pub rise: f64,
    pub step: f64,
    pub clearance: f64,
    pub diameter: f64,
    pub pitch: f64,
    pub count: usize,
    pub er: f64,
    pub metal: Metal,
    /// Include the inductance and coupling of ideal vertical port paths.
    pub vertical_ports: bool,
}
impl Default for Geometry {
    fn default() -> Self {
        Self {
            span: 1000.,
            rise: 150.,
            step: 75.,
            clearance: 65.,
            diameter: 25.,
            pitch: 125.,
            count: 2,
            er: 3.5,
            metal: Metal::Gold,
            vertical_ports: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Error {
    InvalidGeometry,
    Overlap,
    Singular,
    Frequency,
}

impl Geometry {
    fn check(&self) -> Result<(), Error> {
        if !(1..=6).contains(&self.count)
            || !(1.0..=12.0).contains(&self.er)
            || !(200.0..=5000.0).contains(&self.span)
            || !(0.0..=800.0).contains(&self.rise)
            || !(0.0..=500.0).contains(&self.step)
            || !(10.0..=1000.0).contains(&self.clearance)
            || !(10.0..=75.0).contains(&self.diameter)
            || !(10.0..=1000.0).contains(&self.pitch)
        {
            return Err(Error::InvalidGeometry);
        }
        if self.clearance <= self.diameter / 2. || (self.count > 1 && self.pitch <= self.diameter) {
            return Err(Error::Overlap);
        }
        Ok(())
    }
    /// Two cubic arcs with a common horizontal tangent at the crest.
    pub fn path(&self, steps: usize) -> Vec<[f64; 2]> {
        let w = self.span;
        let z = self.clearance + self.step;
        let h = z + self.rise;
        let shoulder = 0.19 * w;
        let mut pts = vec![[0., z]];
        for [a, b, c, d] in [
            [
                [0., z],
                [0., h - 0.24 * self.rise],
                [w * 0.055, h],
                [shoulder, h],
            ],
            [
                [shoulder, h],
                [0.45 * w, h],
                [0.81 * w, self.clearance + 0.40 * (h - self.clearance)],
                [w, self.clearance],
            ],
        ] {
            for i in 1..=steps {
                let t = i as f64 / steps as f64;
                let s = 1. - t;
                pts.push(std::array::from_fn(|k| {
                    s * s * s * a[k] + 3. * s * t * (s * b[k] + t * c[k]) + t * t * t * d[k]
                }));
            }
        }
        pts
    }
}
pub type Matrix = Vec<Vec<f64>>;
#[derive(Clone, Debug)]
pub struct Model {
    geometry: Geometry,
    pub length: f64,
    pub external: Matrix,
    pub capacitance: Matrix,
    pub c_total: f64,
    pub dc: f64,
}

#[derive(Debug, Clone)]
pub struct Reading {
    pub ghz: f64,
    pub skin: f64,
    pub single_r: f64,
    pub single_l: f64,
    pub r: f64,
    pub l: f64,
    pub s11: C,
    pub s21: C,
}
impl Reading {
    pub fn db(s: C) -> f64 {
        20. * s.norm().max(1e-15).log10()
    }
}

/// Complex symmetric systems here have positive definite real parts.
/// Eliminate in place, including all right-hand sides.
fn solve(mut a: Vec<Vec<C>>, mut b: Vec<Vec<C>>) -> Result<Vec<Vec<C>>, Error> {
    for k in 0..a.len() {
        let diag = a[k][k];
        if !diag.is_finite() || diag.re <= 0. {
            return Err(Error::Singular);
        }
        for x in a[k].iter_mut().chain(&mut b[k]) {
            *x /= diag;
        }
        let row = a[k].clone();
        let rhs = b[k].clone();
        for i in 0..a.len() {
            if i == k {
                continue;
            }
            let factor = a[i][k];
            for (x, y) in a[i].iter_mut().zip(&row).chain(b[i].iter_mut().zip(&rhs)) {
                *x -= factor * y;
            }
        }
    }
    Ok(b)
}

impl Model {
    pub fn new(g: Geometry) -> Result<Self, Error> {
        Self::discretize(g, 16)
    }
    fn discretize(g: Geometry, steps: usize) -> Result<Self, Error> {
        g.check()?;
        let (length, external, potential) = field::integrate(g, steps);
        let n = g.count;
        let identity = (0..n)
            .map(|i| (0..n).map(|j| C::from(f64::from(i == j))).collect())
            .collect();
        let capacitance: Matrix = solve(potential, identity)?
            .into_iter()
            .map(|row| row.into_iter().map(|x| x.re).collect())
            .collect();
        let c_total = capacitance.iter().flatten().sum();
        let dc = g.metal.rho() * length * 1e6 / (PI * (g.diameter / 2.).powi(2) * n as f64);
        Ok(Self {
            geometry: g,
            length,
            external,
            capacitance,
            c_total,
            dc,
        })
    }
    pub fn geometry(&self) -> Geometry {
        self.geometry
    }
    pub fn limit_ghz(&self) -> f64 {
        let width = self.geometry.pitch * (self.geometry.count - 1) as f64;
        let ports = if self.geometry.vertical_ports {
            2. * self.geometry.clearance + self.geometry.step
        } else {
            0.
        };
        299792.458
            / (10.
                * self.geometry.er.sqrt()
                * (self.length + ports)
                    .max(width)
                    .max(self.geometry.clearance + self.geometry.step + self.geometry.rise))
    }
    pub fn at(&self, ghz: f64) -> Result<Reading, Error> {
        if !(0.000001..=100.).contains(&ghz) {
            return Err(Error::Frequency);
        }
        let w = TAU * ghz;
        let g = self.geometry;
        let skin = (2. * g.metal.rho() / (w * 1e9 * 4e-7 * PI)).sqrt() * 1e6;
        let q = C::new(1., 1.) * (g.diameter / 2. / skin);
        // I0(q)/I1(q) via the modified Bessel recurrence, evaluated backwards.
        let mut tail = C::ZERO;
        for k in (2..=(q.norm() as usize + 32)).rev() {
            tail = q * q / (2. * k as f64 + tail);
        }
        let internal = self.dc * g.count as f64 * (1. + tail / 2.);
        let a = self
            .external
            .iter()
            .enumerate()
            .map(|(i, row)| {
                row.iter()
                    .enumerate()
                    .map(|(j, &l)| C::new(0., w * l) + if i == j { internal } else { C::ZERO })
                    .collect()
            })
            .collect();
        let currents = solve(a, vec![vec![C::ONE]; g.count])?;
        let z = C::ONE / currents.into_iter().flatten().sum::<C>();
        // Symmetric pi section, equal real 50 ohm ports.
        let y = C::new(0., w * self.c_total * 1e-6 / 2.);
        let a = 1. + z * y;
        let b = z / 50.;
        let c = 50. * y * (2. + z * y);
        let den = 2. * a + b + c;
        Ok(Reading {
            ghz,
            skin,
            single_r: internal.re,
            single_l: self.external[0][0] + internal.im / w,
            r: z.re,
            l: z.im / w,
            s11: (b - c) / den,
            s21: 2. / den,
        })
    }
    /// Touchstone 1.x, real and imaginary pairs in S11, S21, S12, S22 order.
    pub fn touchstone(&self, points: &[Reading]) -> String {
        let mut out = format!(
            "! WireBondLab symmetric pi model, vertical port inductance = {}\n# GHz S RI R 50\n",
            self.geometry.vertical_ports
        );
        for r in points.iter().filter(|r| r.ghz <= self.limit_ghz()) {
            out += &format!("{:.10e}", r.ghz);
            for s in [r.s11, r.s21, r.s21, r.s11] {
                out += &format!(" {:.10e} {:.10e}", s.re, s.im);
            }
            out.push('\n');
        }
        out
    }
    pub fn spice(&self, r: &Reading) -> String {
        format!(
            "* WireBondLab parallel bundle, fixed at {:.6} GHz, vertical port inductance = {}\n.subckt bond in out ref\nC1 in ref {:.9e}\nR1 in mid {:.9e}\nL1 mid out {:.9e}\nC2 out ref {:.9e}\n.ends bond\n",
            r.ghz,
            self.geometry.vertical_ports,
            self.c_total * 5e-16,
            r.r,
            r.l * 1e-9,
            self.c_total * 5e-16
        )
    }
    pub fn csv(&self, r: &Reading) -> String {
        let mut out = String::from("frequency_GHz,i,j,R_ohm,L_nH,C_fF\n");
        for (i, row) in self.external.iter().enumerate() {
            for (j, m) in row.iter().enumerate() {
                let (res, l) = if i == j {
                    (r.single_r, r.single_l)
                } else {
                    (0., *m)
                };
                out += &format!(
                    "{},{},{},{res:.9},{l:.9},{:.9}\n",
                    r.ghz,
                    i + 1,
                    j + 1,
                    self.capacitance[i][j]
                );
            }
        }
        out
    }
}
#[cfg(test)]
mod tests;
