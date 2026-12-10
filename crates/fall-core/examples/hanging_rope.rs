//! Native fixtures for the sag and taut vertical checks in rope_refinement.py.
//! All material and mechanical updates run through the normal 3D world step.
use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{PointState, RopeMaterial, SegmentDamping, World};
use std::io::{self, BufWriter, Write};

const LENGTH: f64 = 0.8;
const SPAN: f64 = 0.72;
const DENSITY: f64 = 0.062;
const G: f64 = 9.807;
const COMPLIANCE: f64 = 0.000079;
const TIP_KG: f64 = 5.0;
const PULL_N: f64 = 20.0;

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [fixture, n, step_us] = args.as_slice() else {
        panic!("expected fixture, pieces, step_us")
    };
    let vertical = fixture == "vertical";
    assert!(vertical || fixture == "sag" || fixture == "hinged-sag");
    let n: usize = n.parse().unwrap();
    let h_us: usize = step_us.parse().unwrap();
    assert!(n >= 2 && n.is_multiple_of(2) && h_us > 0 && 1000_usize.is_multiple_of(h_us));
    let h = h_us as f64 / 1e6;
    let ds = LENGTH / n as f64;
    let piece_kg = DENSITY * ds;
    let mut world = World::new();
    let left = world.add_fixed(Vec3::ZERO).centre();
    let mut interior = Vec::new();
    let mut pos = Vec3::ZERO;
    for i in 1..=n {
        if vertical {
            // At rest each piece carries the weight lumped below it. The
            // bottom node includes its own half piece. Each SLS starts relaxed.
            let weight_n = G * (TIP_KG + (n - i) as f64 * piece_kg + 0.5 * piece_kg);
            let strain = weight_n * COMPLIANCE / 0.6;
            pos.y -= ds * (1.0 + strain);
        } else {
            // Two straight legs form a V, each exactly half the unloaded
            // length. Gravity and bending are free to rearrange this shape.
            let t = i as f64 / n as f64;
            let depth = 0.5 * (LENGTH * LENGTH - SPAN * SPAN).sqrt();
            pos = Vec3::new(SPAN * t, -depth * (1.0 - (2.0 * t - 1.0).abs()), 0.0);
        }
        if i < n {
            interior.push((
                PointState {
                    position_m: pos,
                    velocity_m_s: Vec3::ZERO,
                },
                piece_kg,
            ));
        }
    }
    let right = if vertical {
        world.add_moving(TIP_KG, pos, Vec3::ZERO)
    } else {
        world.add_fixed(pos)
    }
    .centre();
    let rigidity = if fixture == "hinged-sag" {
        0.0
    } else {
        RopeMaterial::REFERENCE_BENDING_N_M2
    };
    let law = RopeMaterial::from(StandardLinearSolid::from_compliance(COMPLIANCE, 0.6, 0.1))
        .with_damping(SegmentDamping::JS_BASELINE)
        .with_bending_rigidity(rigidity);
    let ends = [(left, piece_kg / 2.0), (right, piece_kg / 2.0)];
    let rope = world.add_shaped_rope(ends, LENGTH, &interior, law).unwrap();
    let nodes = world.rope(rope).unwrap().nodes().to_vec();
    let duration_us = if vertical { 600_000 } else { 8_000_000 };
    let sample_us = if vertical { 1000 } else { 10_000 };
    let gravity = Vec3::new(0.0, -G, 0.0);
    let mut out = BufWriter::new(io::stdout().lock());
    write!(
        out,
        "time_s,left_reaction_x_N,left_reaction_y_N,right_smooth_y_N,top_tension_N,min_tension_N,max_speed_m_s"
    )?;
    for i in 0..=n {
        write!(out, ",x{i}_m,y{i}_m")?;
    }
    writeln!(out)?;
    let advance = |w: &mut World, dt| {
        w.step(dt, gravity, |f| {
            if vertical {
                f.add_force(right, Vec3::new(0.0, -PULL_N, 0.0))?;
            }
            Ok(())
        })
        .unwrap()
    };
    for t_us in (0..=duration_us).step_by(h_us) {
        if t_us > 0 {
            advance(&mut world, h);
        }
        if t_us % sample_us == 0 {
            advance(&mut world, 0.0);
            let reaction = world
                .body(left.body_id())
                .unwrap()
                .support_reaction_n()
                .unwrap();
            let right_fy = world.body(right.body_id()).unwrap().applied_force_n.y;
            let tension = |i| {
                let piece = world.segment_sample(rope, i).unwrap();
                piece.axial_force_n + piece.damping.stretch_force_n
            };
            let min_tension = (0..n).map(tension).fold(f64::INFINITY, f64::min);
            let states = nodes
                .iter()
                .map(|&node| world.attachment_state(node).unwrap());
            let speed = states
                .clone()
                .map(|s| s.velocity_m_s.length_and_direction().0)
                .fold(0.0, f64::max);
            write!(
                out,
                "{},{},{},{},{},{},{}",
                t_us as f64 / 1e6,
                reaction.x,
                reaction.y,
                right_fy,
                tension(0),
                min_tension,
                speed
            )?;
            for s in states {
                write!(out, ",{},{}", s.position_m.x, s.position_m.y)?;
            }
            writeln!(out)?;
        }
    }
    out.flush()
}
