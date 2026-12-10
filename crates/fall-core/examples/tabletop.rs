//! Native recorder for the two archived tabletop setups. The Python figure
//! driver supplies the resolved numbers on stdin and reads one CSV per run.
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{GuideMesh, Plane, PointState, RopeMaterial, SegmentDamping, World};
use std::io::{self, BufWriter, Read, Write};
#[path = "fixtures/tabletop_bend.rs"]
mod tabletop_bend;

fn main() -> io::Result<()> {
    let mode = std::env::args().nth(1);
    let bend_probe = std::env::args().nth(2);
    let rigidity = match mode.as_deref() {
        Some("hinged") => 0.0,
        Some("elastic" | "elastic-adaptive") => RopeMaterial::REFERENCE_BENDING_N_M2,
        _ => panic!("expected hinged, elastic or elastic-adaptive"),
    };
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let mut lines = input.lines().map(|line| {
        line.split_whitespace()
            .map(|s| s.parse::<f64>().unwrap())
            .collect::<Vec<_>>()
    });
    let [
        dt,
        hz,
        duration,
        drive_time,
        travel,
        rest,
        floor,
        compliance,
        stretch,
        transverse,
    ] = lines.next().unwrap().try_into().expect("tabletop settings");
    let nodes: Vec<_> = lines
        .map(|row| {
            let [x, y, z, vx, vy, vz, mass] = row.try_into().expect("node state and mass");
            (
                PointState {
                    position_m: Vec3::new(x, y, z),
                    velocity_m_s: Vec3::new(vx, vy, vz),
                },
                mass,
            )
        })
        .collect();
    let mut world = World::new();
    world.add_plane(Plane::new(Vec3::new(0.0, floor, 0.0), Vec3::new(0.0, 1.0, 0.0)).unwrap());
    let last = nodes.len() - 1;
    let [left, right] = [nodes[0], nodes[last]].map(|(s, mass)| {
        assert_eq!((s.velocity_m_s, mass), (Vec3::ZERO, 0.0));
        (world.add_fixed(s.position_m).centre(), mass)
    });
    // JS linearSpringWithViscoelasticDamping defaults to p=0.6, τ=0.1 s.
    let law = RopeMaterial::from(StandardLinearSolid::from_compliance(compliance, 0.6, 0.1))
        .with_damping(SegmentDamping::new(stretch, transverse))
        .with_bending_rigidity(rigidity);
    let rope = world
        .add_shaped_rope([left, right], rest, &nodes[1..last], law)
        .unwrap();
    let ids = world.rope(rope).unwrap().nodes().to_vec();
    let check_mesh = mode.as_deref() == Some("elastic-adaptive");
    if check_mesh {
        // The tabletop has one strand and no eye. Explicitly enable the
        // same mesh policy as a routed fall to check this negative control.
        let path = world.add_rope_path(&[rope]).unwrap();
        world.set_guide_mesh(path, GuideMesh::Adaptive).unwrap();
    }
    let gravity = Vec3::new(0.0, -9.807, 0.0); // JS world constant, in m/s².
    let stride = (1.0 / (dt * hz)).round() as usize;
    let steps = (duration / dt).round() as usize;
    let mut out = BufWriter::new(io::stdout().lock());
    write!(out, "time_s,rigidity_Nm2,jaw_Fx_N")?;
    for i in 0..nodes.len() {
        write!(out, ",x{i}_m,y{i}_m,z{i}_m")?;
    }
    writeln!(out)?;
    for step in 0..=steps {
        let time = step as f64 * dt;
        if step > 0 {
            let phase = std::f64::consts::PI * (time / drive_time).min(1.0);
            let speed = if time < drive_time {
                -travel * std::f64::consts::PI * phase.sin() / (2.0 * drive_time)
            } else {
                0.0
            };
            let end = PointState {
                position_m: nodes[last].0.position_m
                    - Vec3::new(travel * (1.0 - phase.cos()) / 2.0, 0.0, 0.0),
                velocity_m_s: Vec3::new(speed, 0.0, 0.0),
            };
            world
                .step(dt, gravity, |f| f.prescribe_support(right.0, end))
                .unwrap_or_else(|e| panic!("at step {step}: {e:?}"));
            if check_mesh {
                assert_eq!(
                    world.rope(rope).unwrap().nodes(),
                    &ids,
                    "the tabletop control assumes the original ordered nodes survive"
                );
            }
        }
        if step.is_multiple_of(stride) {
            // Read force at the same instant as position, including all bend
            // and damping loads at the jaw. Its support reaction has opposite sign.
            world.step(0.0, gravity, |_| Ok(())).unwrap();
            let fx = world.body(right.0.body_id()).unwrap().applied_force_n.x;
            write!(out, "{time},{rigidity},{fx}")?;
            for &id in &ids {
                let p = world.attachment_state(id).unwrap().position_m;
                write!(out, ",{},{},{}", p.x, p.y, p.z)?;
            }
            writeln!(out)?;
        }
        if step == (drive_time / dt).round() as usize
            && let Some(file) = &bend_probe
        {
            tabletop_bend::write(
                file,
                &world,
                rope,
                right.0,
                gravity,
                dt,
                (stride, steps - step),
            )?;
        }
    }
    out.flush()
}
