//! Export the centreline and transmitted load of one sling through engagement.
//! Run with `cargo run --offline -p fall-core --example sling_shape`.

use fall_core::vec3::Vec3;
use fall_core::world::World;

fn main() {
    let mut world = World::new();
    let anchor = world.add_fixed(Vec3::ZERO).centre();
    let end = world
        .add_moving(0.5, Vec3::new(0.2, 0.0, 0.0), Vec3::ZERO)
        .centre();
    let sling = world.add_static_sling([anchor, end], 0.3).unwrap();
    let gravity = Vec3::new(0.0, -9.81, 0.0);
    let h = 0.002;
    println!("time_ms,point,x_m,y_m,z_m,mean_tension_n");
    for step in -2000..=125 {
        if step >= 0 {
            let s = world.sling(sling).unwrap();
            for (i, p) in s.centreline_m().iter().enumerate() {
                println!(
                    "{},{i},{:.12},{:.12},{:.12},{:.12}",
                    step * 2,
                    p.x,
                    p.y,
                    p.z,
                    s.load.mean_tension_n
                );
            }
        }
        if step < 125 {
            // Balance the end mass's weight so it can move horizontally.
            // At t = 0 start a constant 4 N pull. Gravity still acts on the sling.
            let pull = if step >= 0 { 4.0 } else { 0.0 };
            world
                .step(h, gravity, |f| {
                    f.add_force(end, Vec3::new(pull, 0.0, 0.0) - gravity * 0.5)
                })
                .unwrap();
        }
    }
}
