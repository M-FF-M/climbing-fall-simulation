//! Compare the D15a marked reversal with and without automatic node insertion.
#[path = "fixtures/mesh_reversal.rs"]
mod fixture;

fn main() {
    let mut args = std::env::args().skip(1);
    let steps = args.next().expect("step count").parse().unwrap();
    let split = match args.next().as_deref() {
        Some("automatic") => true,
        Some("fixed") => false,
        _ => panic!("choose automatic or fixed"),
    };
    println!(
        "time_s,paid_m,left_count,right_count,max_rest_m,max_chord_m,guide_N,mark_right_m,extension_right_m,extension_total_m"
    );
    fixture::run(steps, split, |t, w, spans, path| {
        let [(.., zl), (mark, zr)] = fixture::marker(w, spans);
        let mut rest = 0.0_f64;
        let mut chord = 0.0_f64;
        let counts = spans.map(|id| {
            let nodes = w.rope(id).unwrap().nodes();
            for (i, pair) in nodes.windows(2).enumerate() {
                let a = w.attachment_state(pair[0]).unwrap().position_m;
                let b = w.attachment_state(pair[1]).unwrap().position_m;
                chord = chord.max((b - a).length_and_direction().0);
                rest = rest.max(w.segment_sample(id, i).unwrap().rest_length_m);
            }
            nodes.len() - 1
        });
        let q = w
            .rope_path(path)
            .unwrap()
            .passage(0)
            .unwrap()
            .paid_through_m;
        let force = w
            .guide_sample(path, 0)
            .unwrap()
            .rope_force_n()
            .length_and_direction()
            .0;
        println!(
            "{t},{q},{},{},{rest},{chord},{force},{mark},{zr},{}",
            counts[0],
            counts[1],
            zl + zr
        );
    });
}
