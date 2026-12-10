//! Print the first guide-arrival forecast for a selection of known tail lengths.
#[path = "fixtures/rope_end.rs"]
mod fixture;

use fall_core::world::PathEnd;

fn main() {
    println!(
        "case,tail_m,window_s,speed_m_s,drive_n,drag_n,mean_stretch,mass_kg,arrival_s,arrival_speed_m_s"
    );
    for (name, stretch) in [("coast", [0.875, 0.875]), ("reverse", [1.1875, 1.0625])] {
        for unit in 1..=40 {
            let (w, path, spans) = fixture::after_pulse(0.0625 + f64::from(unit) / 1024.0, stretch);
            let [a, b] = w.guide_sample(path, 0).unwrap().strands;
            let [l, r] = spans.map(|id| w.segment_sample(id, 0).unwrap());
            let h = 1.0 / 32.0;
            let u = w.rope_path(path).unwrap().passage(0).unwrap().speed_m_s;
            let hits = w.predict_rope_end_arrivals(h).unwrap();
            let hit = hits.iter().find(|e| e.end == PathEnd::Start);
            let event = hit.map_or_else(
                || ",".to_owned(),
                |e| format!("{:.17},{:.15}", e.offset_s, e.outward_speed_m_s),
            );
            println!(
                "{name},{},{h},{u},{},{},{},{},{event}",
                l.rest_length_m,
                b.tension_n - a.tension_n,
                0.25 * a.tension_n.min(b.tension_n),
                a.stretch_ratio.midpoint(b.stretch_ratio),
                l.mass_kg.midpoint(r.mass_kg)
            );
        }
    }
}
