//! Static guide-load sweep used by docs/physics/plots/rope_guides.py.
//! Each span has four pieces at uniform strain and an equilibrated SLS.

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::World;

fn main() {
    let x = Vec3::new(1.0, 0.0, 0.0);
    println!("turn_deg,measured_turn_rad,incoming_N,outgoing_N,guide_N,support_N");
    for outgoing_n in [100.0, 50.0] {
        for degrees in (0..=180).step_by(15) {
            let radians = f64::from(degrees).to_radians();
            let direction = match degrees {
                90 => Vec3::new(0.0, 1.0, 0.0),
                180 => -x,
                _ => Vec3::new(radians.cos(), radians.sin(), 0.0),
            };
            let mut world = World::new();
            let start = world.add_fixed(-x * 1.125).centre();
            let guide = world.add_fixed(Vec3::ZERO).centre();
            let end = world
                .add_fixed(direction * (1.0 + outgoing_n / 800.0))
                .centre();
            let spans = [[start, guide], [guide, end]].map(|ends| {
                let law = StandardLinearSolid::from_compliance(0.001, 0.8, 0.05);
                world.add_straight_rope(ends, 1.0, 0.064, 4, law).unwrap()
            });
            let path = world.add_rope_path(&spans).unwrap();
            world.step(0.0, Vec3::ZERO, |_| Ok(())).unwrap();
            let sample = world.guide_sample(path, 0).unwrap();
            let reaction = world
                .body(guide.body_id())
                .unwrap()
                .support_reaction_n()
                .unwrap();
            println!(
                "{degrees},{:.15},{:.12},{:.12},{:.12},{:.12}",
                sample.turning_angle_rad().unwrap(),
                sample.strands[0].tension_n,
                sample.strands[1].tension_n,
                sample.tension_resultant_n().length_and_direction().0,
                reaction.length_and_direction().0
            );
        }
    }
}
