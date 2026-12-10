//! Emit the material-coordinate check and the samples used by the handbook.
#[path = "fixtures/marked_rope.rs"]
mod fixture;

fn main() {
    let steps_per_ms = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(20);
    println!("time_s,paid_m,marked_left_m,marked_right_m,mass_kg,rest_m");
    fixture::run(steps_per_ms, |t, world, spans, passage| {
        let mut marked = [0.0; 2];
        let mut mass = 0.0;
        let mut rest = 0.0;
        for (i, rope) in spans.iter().enumerate() {
            for s in world.rope(*rope).unwrap().material_sections(0).unwrap() {
                if s.origin.is_some_and(|(span, _)| span == spans[0]) && s.history().is_softened() {
                    marked[i] += s.rest_length_m;
                }
                rest += s.rest_length_m;
                mass += s.mass_kg();
            }
        }
        println!(
            "{t:.12},{:.15},{:.15},{:.15},{mass:.15},{rest:.15}",
            passage.paid_through_m, marked[0], marked[1]
        );
    });
}
