//! Step-by-step diagnostics for the marked pull-and-reversal benchmark.
#[path = "fixtures/mesh_reversal.rs"]
mod fixture;
#[path = "fixtures/mesh_spacing.rs"]
mod mesh_spacing;

fn main() {
    let steps = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(16_000);
    println!(
        "time_s,paid_m,mark_left_m,mark_right_m,extension_left_m,extension_right_m,min_rest_m,max_rest_m,min_chord_m,max_chord_m,min_node_kg,in_N,out_N,guide_N"
    );
    fixture::run(steps, false, |time, world, spans, path| {
        let q = world
            .rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m;
        let [(left, ext_left), (right, ext_right)] = fixture::marker(world, spans);
        let [a, b] = spans.map(|s| mesh_spacing::measure(world, s));
        let guide = world.guide_sample(path, 0).unwrap();
        let [incoming, outgoing] = guide.strands.map(|s| s.tension_n);
        let lightest = [a.lightest_interior_kg, b.lightest_interior_kg]
            .into_iter()
            .flatten()
            .reduce(f64::min)
            .unwrap();
        println!(
            "{time},{q},{left},{right},{ext_left},{ext_right},{},{},{},{},{lightest},{incoming},{outgoing},{}",
            a.min_rest_m.min(b.min_rest_m),
            a.max_rest_m.max(b.max_rest_m),
            a.min_chord_m.min(b.min_chord_m),
            a.max_chord_m.max(b.max_chord_m),
            guide.rope_force_n().length_and_direction().0
        );
    });
}
