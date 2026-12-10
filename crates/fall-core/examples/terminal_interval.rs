//! Print independent positive-length trajectories and their fine explicit reference.
#[path = "fixtures/terminal_interval.rs"]
mod fixture;
#[path = "fixtures/terminal_kick.rs"]
#[allow(dead_code)]
mod terminal_kick;
use fall_core::world::GuideMesh;

fn main() {
    println!(
        "inner_stretch,method,step_us,time_s,feed_m_s,tail_rest_m,tip_x_m_s,retarded_extension_m"
    );
    for stretch in [1.12, 1.001] {
        for (mesh, method, substeps) in [
            (GuideMesh::Fixed, "explicit", 80),
            (GuideMesh::Fixed, "explicit", 40),
            (GuideMesh::Adaptive, "implicit", 1),
            (GuideMesh::Adaptive, "implicit", 2),
            (GuideMesh::Adaptive, "implicit", 4),
        ] {
            for [t, u, rest, tip, memory] in fixture::trace(stretch, mesh, substeps) {
                println!(
                    "{stretch},{method},{},{t:.12e},{u:.12e},{rest:.12e},{tip:.12e},{memory:.12e}",
                    4.0 / substeps as f64
                );
            }
        }
    }
}
