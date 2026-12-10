//! Sample the position of a free tip before and after a single right-angle draw.
#[path = "fixtures/rope_release.rs"]
mod fixture;

use fall_core::vec3::Vec3;
use fixture::{Fixture, H, X, rig};

fn main() {
    let Fixture {
        mut world,
        path,
        spans,
        at: [tip, draw, _],
    } = rig(false, false, false, 1);
    println!("time_s,tip_x_m,tip_y_m,point");
    let print = |t: f64, p: Vec3, kind: &str| println!("{t},{},{},{kind}", p.x, p.y);
    print(
        0.0,
        world.attachment_state(tip).unwrap().position_m,
        "initial",
    );
    // Cancel the compressed tail's force during approach. The same 16 N
    // remains on the tip through the remainder of this external step.
    world
        .step(H, Vec3::ZERO, |f| f.add_force(tip, X * 16.0))
        .unwrap();
    let hit = world.rope_end_events()[0];
    print(
        hit.offset_s,
        world.attachment_state(draw).unwrap().position_m,
        "eye",
    );
    assert_eq!(world.rope_path(path).unwrap().spans(), &[spans[1]]);
    print(
        H,
        world.attachment_state(tip).unwrap().position_m,
        "accepted",
    );
    for i in 1..=64 {
        let dt = H / 64.0;
        world.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
        print(
            H + f64::from(i) * dt,
            world.attachment_state(tip).unwrap().position_m,
            "accepted",
        );
    }
}
