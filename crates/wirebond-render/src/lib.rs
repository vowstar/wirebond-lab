//! Orthographic view of the same centreline used by the field integrals.
use egui::{
    Align2, Color32 as Color, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2,
};
use wirebond_core::{Geometry, Metal, Reading};
const INK: Color = Color::from_rgb(34, 73, 110);
const GRID: Color = Color::from_rgb(191, 216, 236);
const BLUE: Color = Color::from_rgb(32, 118, 196);
const TEAL: Color = Color::from_rgb(14, 128, 124);
const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r, g, b)
}

#[derive(Clone, Copy, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    pub elevation: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.48,
            elevation: 0.49,
        }
    }
}
fn polygon(p: &Painter, v: Vec<Pos2>, color: Color) {
    p.add(Shape::convex_polygon(v, color, Stroke::NONE));
}
fn label(p: &Painter, pt: Pos2, align: Align2, s: impl ToString) {
    p.text(pt, align, s, FontId::proportional(12.), INK);
}

// The ball is compressed against the die pad. Its circular footprint
// becomes a low dome in side view, with the wire rising from the neck.
fn ball_bond(p: &Painter, pad: Pos2, radius: f32, cam: Camera, metal: [Color; 4]) {
    let (sin_elevation, side) = cam.elevation.sin_cos();
    let ry = radius * sin_elevation.hypot(0.65 * side);
    let c = pad - vec2(0., radius * 0.59 * side);
    let ellipse = |x, y, a, b, fill| {
        p.add(Shape::ellipse_filled(
            c + vec2(x * radius, y * ry),
            vec2(a * radius, b * ry),
            fill,
        ));
    };
    ellipse(0., 0., 1., 1., metal[0]);
    ellipse(0., -0.07, 0.93, 0.84, metal[1]);
    ellipse(-0.06, -0.19, 0.83, 0.68, metal[2]);
    ellipse(-0.42, -0.43, 0.27, 0.21, metal[3]);
}

// The capillary spreads the second bond across the lead and leaves a
// crescent at the break. Cross sections run from the heel to the thin toe.
// Coordinates are local to the pad, so the imprint rotates with the wire.
fn stitch_bond(p: &Painter, at: impl Fn(f32, f32, f32) -> Pos2, metal: [Color; 4]) {
    // Axial position, half width, height, curvature of the tool mark.
    let sections = [
        (-1.05, 0.50, 1., 0.),
        (-0.65, 0.64, 0.82, 0.07),
        (-0.22, 0.94, 0.53, 0.14),
        (0.26, 1.00, 0.32, 0.22),
        (0.62, 0.92, 0.21, 0.48),
        (0.68, 0.92, 0., 0.48),
    ];
    let mut mesh = egui::Mesh::default();
    let profile = [
        (1., 0., metal[0]),
        (1., 0.42, metal[1]),
        (0.68, 0.9, metal[2]),
        (0.32, 1., metal[3]),
        (-0.4, 0.95, metal[2]),
        (-0.88, 0.6, metal[1]),
        (-1., 0., metal[0]),
    ];
    let stride = profile.len() as u32;
    for (i, (x, width, height, curve)) in sections.into_iter().enumerate() {
        for (j, (t, z, color)) in profile.into_iter().enumerate() {
            let pos = at(x + curve * t * t, t * width, height * z);
            let rim = i == sections.len() - 1;
            mesh.colored_vertex(pos, if rim { metal[0] } else { color });
            if i > 0 && j > 0 {
                let k = i as u32 * stride + j as u32;
                mesh.add_triangle(k - stride - 1, k - stride, k);
                mesh.add_triangle(k - stride - 1, k, k - 1);
            }
        }
    }
    p.add(mesh);
}

pub fn scene(ui: &mut Ui, g: Geometry, cam: &mut Camera, height: f32) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::drag());
    if response.dragged() {
        let d = response.drag_delta();
        cam.yaw = (cam.yaw - d.x * 0.008).clamp(-1.35, 1.35);
        cam.elevation = (cam.elevation + d.y * 0.008).clamp(0., std::f32::consts::FRAC_PI_2);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    let p = &ui.painter_at(rect);
    let w = g.span as f32;
    let h = g.clearance as f32;
    let z = h + g.step as f32;
    let pitch = g.pitch as f32;
    let half = pitch * (g.count - 1) as f32 * 0.5;
    let wire = g.diameter as f32;
    let pad = (pitch * 0.73).min(wire * 3.4).max(wire);
    let edge = half + pad * 0.75 + w * 0.065;
    let margin = w * 0.18;
    let (sy, cy) = cam.yaw.sin_cos();
    let (se, ce) = cam.elevation.sin_cos();
    let project = |x: f32, y: f32, z: f32| vec2(x * cy + y * sy, (x * sy - y * cy) * se - z * ce);
    let mut bounds = Rect::NOTHING;
    for x in [-margin, w + margin] {
        for y in [-edge, edge] {
            bounds.extend_with((project(x, y, 0.)).to_pos2());
            bounds.extend_with((project(x, y, if x < 0. { z } else { h })).to_pos2());
        }
    }
    let path = g.path(32);
    for &[x, v] in &path {
        for y in [-half, half] {
            bounds.extend_with(project(x as f32, y, v as f32).to_pos2());
        }
    }
    let scale = ((rect.width() - 30.) / bounds.width())
        .min((height - 46.) / bounds.height())
        .max(0.01);
    let origin = rect.center() - bounds.center().to_vec2() * scale - vec2(0., 5.);
    let at = |x, y, z| origin + project(x, y, z) * scale;
    let face = |a, b, c, d, v| vec![at(a, c, v), at(b, c, v), at(b, d, v), at(a, d, v)];
    polygon(
        p,
        face(-margin, w + margin, -edge, edge, 0.),
        rgb(224, 241, 253),
    );
    for j in 0..=16 {
        let t = j as f32 / 16.;
        let x = -margin + (w + margin * 2.) * t;
        p.line_segment([at(x, -edge, 0.), at(x, edge, 0.)], (1., GRID));
        if j % 2 == 0 {
            let y = edge * (2. * t - 1.);
            p.line_segment([at(-margin, y, 0.), at(w + margin, y, 0.)], (1., GRID));
        }
    }
    let block = |a, b, c, d, base, top, colors: [Color; 3]| {
        let x = if sy > 0. { b } else { a };
        polygon(
            p,
            vec![at(x, c, base), at(x, d, base), at(x, d, top), at(x, c, top)],
            colors[0],
        );
        polygon(
            p,
            vec![at(a, c, base), at(b, c, base), at(b, c, top), at(a, c, top)],
            colors[1],
        );
        polygon(p, face(a, b, c, d, top), colors[2]);
    };
    let die = [rgb(38, 69, 104), rgb(57, 93, 132), rgb(94, 141, 186)];
    let lead = [rgb(99, 134, 158), rgb(127, 158, 184), rgb(182, 207, 227)];
    let contact = [rgb(153, 92, 20), rgb(195, 137, 34), rgb(246, 198, 85)];
    let r = wire * 0.5;
    let seat = pad * 0.55;
    let left = (-margin).min(-seat);
    let thick = (r * 0.48).min((h - r) * 0.45);
    block(
        left,
        seat,
        -edge * 0.88,
        edge * 0.88,
        0.,
        z - r - thick,
        die,
    );
    let colors = match g.metal {
        Metal::Gold => [
            rgb(146, 84, 11),
            rgb(224, 146, 18),
            rgb(255, 200, 47),
            rgb(255, 244, 157),
        ],
        Metal::Copper => [
            rgb(126, 54, 28),
            rgb(194, 87, 39),
            rgb(230, 132, 69),
            rgb(255, 199, 147),
        ],
        Metal::Aluminium => [
            rgb(73, 96, 117),
            rgb(136, 157, 179),
            rgb(180, 201, 221),
            Color::WHITE,
        ],
    };
    let width = (wire * scale).max(2.);
    let bond = (width / scale).min(pad * 0.46).min(w * 0.32);
    let ball_radius = (1.16 * bond).min(0.49 * pad) * scale;
    // Stop the round stroke at the heel. Only the drawn tip is flattened.
    let heel = w - 0.94 * bond;
    let split = path.partition_point(|q| q[0] < f64::from(heel));
    let [x0, v0] = path[split - 1];
    let [x1, v1] = path[split];
    let heel_z = v0 + (v1 - v0) * (f64::from(heel) - x0) / (x1 - x0);
    for i in 0..g.count {
        let y = half - i as f32 * pitch;
        let (a, b) = (y - pad / 2., y + pad / 2.);
        block(-seat, seat, a, b, z - r - thick, z - r, contact);
        block(w - seat, w - left, a, b, 0., h - r - thick, lead);
        block(w - seat, w + seat, a, b, h - r - thick, h - r, contact);
        if se > 0.08 {
            p.line_segment(
                [at(seat, y, 0.), at(w - seat, y, 0.)],
                (width, Color::from_black_alpha(15)),
            );
        }
        if g.vertical_ports {
            for (x, v) in [(0., z), (w, h)] {
                p.line_segment([at(x, y, v), at(x, y, 0.)], (width.max(3.), TEAL));
                p.line_segment(
                    [at(x, y, v), at(x, y, 0.)],
                    (width * 0.35, rgb(127, 232, 225)),
                );
            }
        }
        let ball = || ball_bond(p, at(0., y, z - r), ball_radius, *cam, colors);
        // From above, the exiting wire covers the centre of the ball.
        if se > 0.75 {
            ball();
        }
        let joint = at(heel, y, heel_z as f32);
        let pts: Vec<_> = path[..split]
            .iter()
            .map(|&[x, v]| at(x as f32, y, v as f32))
            .chain([joint])
            .collect();
        for ((factor, shift), color) in [(1., 0.), (0.84, 0.), (0.61, -0.07), (0.21, -0.19)]
            .into_iter()
            .zip(colors)
        {
            let offset = vec2(0., shift * width);
            let radius = width * factor * 0.5;
            // Round the join so steep strokes meet the sloping heel.
            p.circle_filled(joint + offset, radius, color);
            if se > 0.75 {
                p.circle_filled(pts[0] + offset, radius, color);
            }
            p.add(Shape::line(
                pts.iter().map(|q| *q + offset).collect(),
                Stroke::new(width * factor, color),
            ));
        }
        if se <= 0.75 {
            ball();
        }
        stitch_bond(
            p,
            |x, dy, dz| {
                let lift = ((-x - 0.22) / 0.72).clamp(0., 1.) * (heel_z as f32 - h);
                at(w + x * bond, y + dy * bond, h - r + lift + dz * wire)
            },
            colors,
        );
    }
    if cam.yaw == 0. && (cam.elevation == 0. || (ce.abs() < 0.001 && g.count > 1)) {
        let side = cam.elevation == 0.;
        let (a, b, distance) = if side {
            (at(0., 0., z), at(0., 0., z + g.rise as f32), g.rise)
        } else {
            (at(0., half, 0.), at(0., half - pitch, 0.), g.pitch)
        };
        let end = a.x - ball_radius - 3.;
        let x = (end - 30.).max(rect.left() + 10.);
        if (a.y - b.y).abs() > 8. {
            for pt in [a, b] {
                p.line_segment([pos2(x - 3., pt.y), pos2(end, pt.y)], (1., INK));
            }
            p.line_segment([pos2(x, a.y), pos2(x, b.y)], (1., INK));
            let mid = pos2(x.max(rect.left() + 32.), (a.y + b.y) * 0.5);
            p.rect_filled(
                Rect::from_center_size(mid, vec2(58., 17.)),
                2.,
                Color::WHITE,
            );
            label(p, mid, Align2::CENTER_CENTER, format!("{distance:.0} µm"));
        }
    }
    let a = at(0., -edge, 0.) + vec2(0., 10.);
    let b = at(w, -edge, 0.) + vec2(0., 10.);
    let v = (b - a).normalized().rot90() * 4.;
    for line in [[a, b], [a - v, a + v], [b - v, b + v]] {
        p.line_segment(line, (1., INK));
    }
    let mid = a.lerp(b, 0.5);
    p.rect_filled(
        Rect::from_center_size(mid, vec2(76., 18.)),
        2.,
        Color::WHITE,
    );
    label(
        p,
        mid,
        Align2::CENTER_CENTER,
        format!("{:.3} mm", w / 1000.),
    );
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Trace {
    #[default]
    Inductance,
    Resistance,
    S11,
    S21,
}
impl Trace {
    pub fn value(self, r: &Reading) -> f64 {
        match self {
            Self::Inductance => r.l,
            Self::Resistance => r.r * 1000.,
            Self::S11 => Reading::db(r.s11),
            Self::S21 => Reading::db(r.s21),
        }
    }
    fn axis_bounds(self, low: f64, high: f64) -> (f64, f64) {
        let padding = ((high - low) * 0.08).max(0.0001);
        // Limit the padding only. Never hide an unexpected sample.
        match self {
            Self::Inductance | Self::Resistance if low >= 0. => {
                ((low - padding).max(0.), high + padding)
            }
            Self::S11 | Self::S21 if high <= 0. => (low - padding, (high + padding).min(0.)),
            _ => (low - padding, high + padding),
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Inductance => "nH",
            Self::Resistance => "mΩ",
            _ => "dB",
        }
    }
}

pub fn sweep(
    ui: &mut Ui,
    points: &[Reading],
    trace: Trace,
    limit: f64,
    reading: &Reading,
    height: f32,
) -> Option<f64> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let plot = Rect::from_min_max(rect.min + vec2(64., 12.), rect.max - vec2(26., 25.));
    if plot.width() <= 0. || plot.height() <= 0. {
        return None;
    }
    let p = &ui.painter_at(rect);
    let x = |f: f64| plot.left() + plot.width() * ((f.log10() + 3.) / 5.) as f32;
    // Leave the margins and vertical touch swipes to the scroll area.
    let touch = ui.ctx().content_rect().width() < 880. || ui.input(|i| i.has_touch_screen());
    let sense = if touch {
        Sense::click()
    } else {
        Sense::click_and_drag()
    };
    let response = ui
        .interact(plot, ui.id().with("sweep"), sense)
        .on_hover_cursor(egui::CursorIcon::Crosshair);
    let selection = if response.clicked() || response.dragged_by(egui::PointerButton::Primary) {
        response.interact_pointer_pos().map(|q| {
            let fraction = ((q.x - plot.left()) / plot.width()).clamp(0., 1.);
            10f64.powf(5. * f64::from(fraction) - 3.)
        })
    } else {
        None
    };
    let current = trace.value(reading);
    let (mut lo, mut hi) = (current, current);
    for r in points {
        lo = lo.min(trace.value(r));
        hi = hi.max(trace.value(r));
    }
    let (lo, hi) = trace.axis_bounds(lo, hi);
    let y = |v: f64| plot.bottom() - ((v - lo) / (hi - lo)) as f32 * plot.height();
    if limit < 100. {
        p.rect_filled(
            Rect::from_min_max(pos2(x(limit), plot.top()), plot.max),
            0.,
            rgb(255, 244, 222),
        );
    }
    for i in 0..=4 {
        let v = lo + (hi - lo) * i as f64 / 4.;
        p.line_segment(
            [pos2(plot.left(), y(v)), pos2(plot.right(), y(v))],
            (0.8, GRID),
        );
        label(
            p,
            pos2(plot.left() - 7., y(v)),
            Align2::RIGHT_CENTER,
            if hi - lo < 0.1 {
                format!("{v:.4}")
            } else if hi - lo < 10. {
                format!("{v:.3}")
            } else {
                format!("{v:.1}")
            },
        );
    }
    let full = ["1 MHz", "10 MHz", "100 MHz", "1 GHz", "10 GHz", "100 GHz"];
    let short = ["1M", "10M", "100M", "1G", "10G", "100G"];
    let labels = if plot.width() >= 340. { full } else { short };
    for (i, t) in labels.iter().enumerate() {
        let u = plot.left() + plot.width() * i as f32 / 5.;
        p.line_segment([pos2(u, plot.top()), pos2(u, plot.bottom())], (0.8, GRID));
        if plot.width() >= 190. || matches!(i, 0 | 2 | 5) {
            label(p, pos2(u, plot.bottom() + 6.), Align2::CENTER_TOP, t);
        }
    }
    let color = if matches!(trace, Trace::Inductance | Trace::S11) {
        BLUE
    } else {
        TEAL
    };
    // Draw the exact selected sample, including narrow dips between sweep points.
    let pt = |r: &Reading| pos2(x(r.ghz), y(trace.value(r)));
    let q = pt(reading);
    let mut line = Vec::new();
    let mut extrapolated = Vec::new();
    let boundary = x(limit);
    let mut add = |v: Pos2| {
        if v.x <= boundary {
            line.push(v);
        } else {
            if extrapolated.is_empty()
                && let Some(&prev) = line.last()
            {
                let edge = prev.lerp(v, (boundary - prev.x) / (v.x - prev.x));
                if prev.x < boundary {
                    line.push(edge);
                }
                extrapolated.push(edge);
            }
            extrapolated.push(v);
        }
    };
    let split = points.partition_point(|r| r.ghz < reading.ghz);
    for r in &points[..split] {
        add(pt(r));
    }
    add(q);
    for r in &points[split..] {
        if r.ghz > reading.ghz {
            add(pt(r));
        }
    }
    if line.len() >= 2 {
        p.add(Shape::line(line, (2.2, color)));
    }
    if extrapolated.len() >= 2 {
        p.extend(Shape::dashed_line(
            &extrapolated,
            Stroke::new(2.2, color),
            5.,
            4.,
        ));
    }
    p.line_segment([pos2(q.x, plot.top()), pos2(q.x, plot.bottom())], (1., INK));
    p.circle(q, 4.5, Color::WHITE, (2., color));
    selection
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_padding_respects_zero_without_clipping_samples() {
        assert_eq!(Trace::Resistance.axis_bounds(1., 100.).0, 0.);
        assert_eq!(Trace::S21.axis_bounds(-20., -0.002).1, 0.);
        assert!(Trace::S11.axis_bounds(-10., 0.1).1 > 0.1);
        assert!(Trace::Inductance.axis_bounds(-0.1, 3.).0 < -0.1);
        for trace in [Trace::S21, Trace::Resistance] {
            let (low, high) = trace.axis_bounds(0., 0.);
            assert!(low < high);
        }
    }
}
