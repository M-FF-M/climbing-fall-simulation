//! Sample the first stability-triggered edit for a range of short lengths.
#[path = "fixtures/short_piece.rs"]
mod fixture;
use fall_core::vec3::Vec3;
use fall_core::world::GuideMesh;

fn main() {
    println!("rest_m,step_s,forced,axial_jump_N,stored_change_J");
    for k in 1..=120 {
        let r = k as f64 / 1000.0;
        let (initial, _, _, _) = fixture::loaded(r, GuideMesh::Adaptive);
        for dt in std::iter::once(0.0001).chain((1..=16).map(|j| j as f64 * 0.0005)) {
            let mut w = initial.clone();
            w.step(dt, Vec3::ZERO, |_| Ok(())).unwrap();
            let report = w.forced_merges().first();
            let (f, u) = report.map_or((0.0, 0.0), |e| (e.axial_jump_n, e.stored_change_j));
            println!("{r},{dt},{},{f},{u}", u8::from(report.is_some()));
        }
    }
}
