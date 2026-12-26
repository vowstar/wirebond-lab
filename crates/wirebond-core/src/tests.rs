use super::*;
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() < tol * b.abs(), "{a} vs {b}")
}
fn one() -> Geometry {
    Geometry {
        count: 1,
        ..Geometry::default()
    }
}
#[test]
fn straight_wire_and_plane() {
    let g = Geometry {
        rise: 0.,
        step: 0.,
        ..one()
    };
    let m = Model::new(g).expect("valid");
    let l = g.span;
    let integral = |d: f64| 2. * (l * (l / d).asinh() - l.hypot(d) + d);
    let diff = integral(g.diameter / 2.) - integral(2. * g.clearance);
    near(m.external[0][0], 1e-4 * diff, 1e-7);
    near(
        m.c_total,
        4. * PI * 8.8541878128e-3 * g.er * l * l / diff,
        1e-7,
    );
    near(m.dc, 0.049707, 0.001);
    let r = m.at(1e-6).expect("low frequency");
    near(r.r, m.dc, 1e-7);
    near(r.l - m.external[0][0], 0.05, 1e-7);
    let high = m.at(100.).expect("high frequency");
    near(high.r, m.dc * g.diameter / (4. * high.skin), 0.02);
}
#[test]
fn pair_identity_and_maxwell_sign() {
    let m = Model::new(Geometry::default()).expect("valid");
    let r = m.at(1.).expect("valid");
    near(r.l, (r.single_l + m.external[0][1]) / 2., 1e-12);
    near(r.r, r.single_r / 2., 1e-12);
    assert!(m.capacitance[0][1] < 0.);
    near(
        m.c_total,
        2. * (m.capacitance[0][0] + m.capacitance[0][1]),
        1e-12,
    );
    assert!(m.spice(&r).contains(".ends bond"));
    assert_eq!(m.csv(&r).lines().count(), 5);
}
#[test]
fn sensitivity() {
    let l = |g| Model::new(g).expect("valid").at(1.).expect("valid").l;
    let g = Geometry::default();
    assert!(l(Geometry { pitch: 400., ..g }) < l(Geometry { pitch: 50., ..g }));
    assert!(
        l(Geometry {
            clearance: 465.,
            ..g
        }) > l(g)
    );
    assert!(l(Geometry { rise: 400., ..g }) > l(g));
    assert!(l(Geometry { diameter: 33., ..g }) < l(g));
    assert!(l(g) < l(one()) && l(g) > l(one()) / 2.);
}
#[test]
fn convergence_and_passivity() {
    for count in [1, 2, 4, 6] {
        let g = Geometry {
            count,
            pitch: 50.,
            ..Geometry::default()
        };
        let m = Model::new(g).expect("valid");
        let fine = Model::discretize(g, 32).expect("valid");
        near(m.c_total, fine.c_total, 0.002);
        for f in [0.001, 0.1, 1., 10., 100.] {
            let r = m.at(f).expect("valid");
            near(r.l, fine.at(f).expect("valid").l, 0.002);
            assert!(r.r >= m.dc && r.l > 0. && r.s11.norm_sqr() + r.s21.norm_sqr() <= 1. + 1e-12);
        }
    }
}
#[test]
fn reject_invalid() {
    let g = Geometry::default();
    for p in [
        Geometry {
            pitch: g.diameter,
            ..g
        },
        Geometry { count: 0, ..g },
        Geometry {
            clearance: 10.,
            ..g
        },
        Geometry {
            span: f64::NAN,
            ..g
        },
    ] {
        assert!(Model::new(p).is_err());
    }
    let m = Model::new(g).expect("valid");
    assert!(m.at(0.).is_err());
}

#[test]
fn vertical_port_inductance_and_mesh() {
    let g = Geometry {
        vertical_ports: true,
        rise: 120.,
        step: 0.,
        clearance: 100.,
        diameter: 30.,
        er: 1.,
        ..one()
    };
    let m = Model::new(g).expect("valid");
    let fine = Model::discretize(g, 32).expect("valid");
    let wire = Model::new(Geometry {
        vertical_ports: false,
        ..g
    })
    .expect("valid");
    assert!(m.external[0][0] > wire.external[0][0]);
    near(m.external[0][0], fine.external[0][0], 0.002);
    assert_eq!(m.dc, wire.dc);
    assert_eq!(m.c_total, wire.c_total);
}
#[test]
fn extremes_stay_finite() {
    for g in [
        Geometry {
            span: 5000.,
            diameter: 10.,
            pitch: 11.,
            clearance: 10.,
            count: 6,
            step: 0.,
            rise: 0.,
            ..Geometry::default()
        },
        Geometry {
            span: 200.,
            diameter: 75.,
            pitch: 76.,
            clearance: 38.,
            count: 6,
            step: 500.,
            rise: 800.,
            vertical_ports: true,
            ..Geometry::default()
        },
        Geometry {
            span: 5000.,
            diameter: 10.,
            pitch: 1000.,
            clearance: 1000.,
            count: 6,
            step: 500.,
            rise: 800.,
            vertical_ports: true,
            ..Geometry::default()
        },
    ] {
        let m = Model::new(g).expect("solver at boundary");
        assert!(m.c_total > 0.);
        for f in [0.001, 1., 100.] {
            let r = m.at(f).expect("finite response");
            assert!(r.r > 0. && r.l > 0. && r.s21.is_finite() && r.s11.is_finite());
        }
    }
}

#[test]
fn touchstone_keeps_only_valid_band() {
    let m = Model::new(Geometry::default()).expect("valid");
    let text = m.touchstone(&[m.at(1.).expect("1 GHz"), m.at(100.).expect("100 GHz")]);
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1], "# GHz S RI R 50");
    let row: Vec<_> = lines[2].split_whitespace().collect();
    assert_eq!(row.len(), 9);
    assert_eq!(row[1..3], row[7..9]);
    assert_eq!(row[3..5], row[5..7]);
}
