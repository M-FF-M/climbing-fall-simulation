//! Two equal 10 cm strands initially turn through 90° at a fixed eye.
//! Pull both free ends towards a 175° turn, or let the slack rope straighten.
//! The velocity drag is confined to this relaxation experiment.
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{GuideFriction, GuideMesh, RopeMaterial, SegmentDamping, World};

fn run(pieces: usize, bending: bool, pull_n: f64, h: f64, profiles: bool) {
    let mut w = World::new();
    let directions = |half_angle: f64| {
        let (s, c) = half_angle.to_radians().sin_cos();
        [Vec3::new(-c, -s, 0.0), Vec3::new(c, -s, 0.0)]
    };
    let eye = w.add_fixed(Vec3::ZERO).centre();
    let ends = directions(45.0).map(|d| w.add_moving(0.01, d * 0.1, Vec3::ZERO).centre());
    // At equilibrium K_axial = 800 N per unit strain. Disable velocity losses
    // internal to this rope to keep the numerical settling aid explicit.
    let material = RopeMaterial::from(StandardLinearSolid::from_compliance(1.0 / 800.0, 1.0, 0.1))
        .with_damping(SegmentDamping::OFF)
        .with_bending_rigidity(RopeMaterial::REFERENCE_BENDING_N_M2);
    let spans = [[ends[0], eye], [eye, ends[1]]].map(|pair| {
        w.add_straight_rope(pair, 0.1, 0.064, pieces, material.clone())
            .unwrap()
    });
    let path = w.add_rope_path(&spans).unwrap();
    w.set_guide_mesh(path, GuideMesh::Fixed).unwrap();
    w.set_guide_friction(path, 0, GuideFriction::new(0.125, 0.125).unwrap())
        .unwrap();
    if !bending {
        w.set_guide_contact_length(path, None).unwrap();
    }
    let drag: Vec<_> = spans
        .iter()
        .flat_map(|id| w.rope(*id).unwrap().nodes())
        .filter_map(|&node| {
            w.body(node.body_id())
                .unwrap()
                .mass_kg
                .map(|m| (node, 12.0 * m))
        })
        .collect();
    let pulls = directions(87.5).map(|d| d * pull_n);
    let stride = (0.05 / h).round() as usize;
    for k in 0..=120 * stride {
        if !profiles && k % stride == 0 {
            let sample = w.guide_sample(path, 0).unwrap();
            let [a, b] = ends.map(|e| w.attachment_state(e).unwrap().position_m);
            let end_angle = a.cross(b).length_and_direction().0.atan2(-a.dot(b));
            println!(
                "{pieces},{bending},{pull_n},{h},{:.3},{:.8},{:.8},{:.9}",
                k as f64 * h,
                sample.turning_angle_rad().unwrap().to_degrees(),
                end_angle.to_degrees(),
                sample.strands[1].tension_n
            );
        }
        if k == 120 * stride {
            if profiles {
                for (i, id) in spans.iter().enumerate() {
                    for at in w.rope(*id).unwrap().nodes().iter().skip(i) {
                        let p = w.attachment_state(*at).unwrap().position_m;
                        println!("{bending},{pull_n},{:.7},{:.7}", p.x, p.y);
                    }
                }
            }
            break;
        }
        w.step(h, Vec3::ZERO, |f| {
            for (&end, force) in ends.iter().zip(pulls) {
                f.add_force(end, force)?;
            }
            for &(node, c) in &drag {
                f.add_force(node, f.state(node)?.velocity_m_s * -c)?;
            }
            Ok(())
        })
        .unwrap();
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--profiles") {
        println!("bending,pull_n,x_m,y_m");
        for (on, pull) in [(false, 0.0), (true, 0.0), (true, 0.02), (true, 2.0)] {
            run(8, on, pull, 0.000025, true);
        }
        return;
    }
    println!("pieces,bending,pull_n,step_s,time_s,eye_deg,end_deg,tension_n");
    for pull in [0.0, 0.02, 2.0] {
        for bending in [false, true] {
            run(1, bending, pull, 0.0001, false);
        }
    }
    for pieces in [4, 8] {
        for pull in [0.02, 2.0] {
            run(pieces, true, pull, 0.000025, false);
        }
    }
    run(8, true, 2.0, 0.0000125, false);
}
