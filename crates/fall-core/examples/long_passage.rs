//! CSV for the handbook's long passage and guide-load check.
#[path = "fixtures/long_passage.rs"]
mod fixture;

fn main() {
    let steps = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(8000);
    println!("time_s,paid_m,marked_right_m,mass_kg,rest_m,in_N,out_N,remaps,remap_jump_N");
    fixture::run(steps, false, |s| {
        assert!(s.right_mark <= fixture::CELL_M + 1e-12);
        println!(
            "{:.9},{:.15},{:.15},{:.15},{:.15},{:.10},{:.10},{},{:.12}",
            s.time,
            s.paid,
            s.right_mark,
            s.total_mass,
            s.total_rest,
            s.pulls[0],
            s.pulls[1],
            s.remaps,
            s.jump
        );
    });
}
