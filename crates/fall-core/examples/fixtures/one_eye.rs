//! A straight two-piece rope through one movable eye on a vertical 20 cm
//! sling. Match the radial incident state of the default fall; omit wall,
//! transverse incidence and the other draws to isolate the terminal mode.
use super::{resolved_scenario, terminal_contact};
use fall_core::vec3::Vec3;
use fall_core::world::{GuideMesh, PointState, SegmentDamping, World};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);

pub fn run(input: &str) {
    let mut values = input.split_whitespace().map(|s| s.parse::<f64>().unwrap());
    let coefficients: [f64; 7] = std::array::from_fn(|_| values.next().unwrap());
    let [
        rest,
        gap,
        closing,
        feed,
        inner_rest,
        inner_kg,
        inner_load,
        tip_kg,
        eye_kg,
        axial_damping,
        transverse_damping,
        rigidity,
        dt,
    ] = std::array::from_fn(|_| values.next().unwrap());
    assert!(values.next().is_none());
    let material = resolved_scenario::fitted_material(coefficients)
        .with_damping(SegmentDamping::new(axial_damping, transverse_damping))
        .with_bending_rigidity(rigidity);
    // A guide begins at zero material speed. Prepare the required feed with
    // one known straight-guide kick: (T2-T1) H = m_slide * mean_stretch * u.
    // This uses the ordinary guide and mass-transfer code. No private guide
    // state, prepared force sample or artificial extra rope mass is injected.
    let h = 100e-6;
    let paid = feed * h;
    let r1 = rest + paid;
    let r2 = inner_rest - paid;
    let l1 = gap + closing * h;
    let density = inner_kg / inner_rest;
    let m_slide = density * (r1 + r2) / 2.0;
    let [k, p, ..] = coefficients;
    let stretch1 = l1 / r1;
    let tension1 = k * (stretch1 - 1.0).max(0.0).powf(p);
    let mut lo = 1.0;
    let mut hi = 3.0;
    for _ in 0..60 {
        let stretch: f64 = (lo + hi) / 2.0;
        let drive = k * (stretch - 1.0).powf(p) - tension1;
        if drive * h < feed * m_slide * stretch.midpoint(stretch1) {
            lo = stretch;
        } else {
            hi = stretch;
        }
    }
    let mut w = World::new();
    let tip = w
        .add_moving(tip_kg - density * rest / 2.0, -X * l1, Vec3::ZERO)
        .centre();
    let eye = w
        .add_moving(eye_kg - m_slide, Vec3::ZERO, Vec3::ZERO)
        .centre();
    let bolt = w.add_fixed(Vec3::new(0.0, 0.20, 0.0)).centre();
    w.add_static_sling([bolt, eye], 0.20).unwrap();
    let outer = w.add_fixed(X * (r2 * hi)).centre();
    let spans = [([tip, eye], r1), ([eye, outer], r2)].map(|(ends, r)| {
        w.add_straight_rope(ends, r, density, 1, material.clone())
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    w.set_guide_contact_length(path, None).unwrap(); // Phase D point-eye fixture.
    w.set_guide_mesh(path, GuideMesh::Fixed).unwrap();
    w.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
    let tip_body = w.body(tip.body_id()).unwrap();
    let launch = X * (tip_body.mass_kg.unwrap() * closing / h) - tip_body.applied_force_n;
    let hold = -w.body(eye.body_id()).unwrap().applied_force_n;
    let inner_length = inner_rest * (1.0 + (inner_load / k).powf(1.0 / p));
    w.step(h, Vec3::ZERO, |f| {
        f.add_force(tip, launch)?;
        f.add_force(eye, hold)?;
        f.prescribe_support(
            outer,
            PointState {
                position_m: X * inner_length,
                velocity_m_s: Vec3::ZERO,
            },
        )
    })
    .unwrap();
    w.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
    let piece = w.segment_sample(spans[0], 0).unwrap();
    assert!((piece.rest_length_m - rest).abs() < 1e-12);
    assert!((w.rope_path(path).unwrap().passage(0).unwrap().speed_m_s - feed).abs() < 1e-9);
    assert!((w.attachment_state(tip).unwrap().position_m.x + gap).abs() < 1e-12);
    assert!((w.attachment_state(tip).unwrap().velocity_m_s.x - closing).abs() < 1e-9);
    terminal_contact::header();
    terminal_contact::row(&w, path, "shared", "start", dt, 0.0);
    for h in [dt, dt / 2.0, dt / 4.0, dt / 8.0] {
        terminal_contact::branch(w.clone(), path, Vec3::ZERO, h, 0.0, true);
    }
}
