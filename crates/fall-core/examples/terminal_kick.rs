//! Generate the two-direction fine-world comparison for the physics handbook.
#[path = "fixtures/terminal_kick.rs"]
#[allow(dead_code)]
mod fixture;

fn main() {
    println!(
        "inner_stretch,window_us,time_s,kick_feed_m_s,ref_feed_m_s,kick_mean_x_N,ref_mean_x_N,impulse_error_Ns,damping_J"
    );
    for stretch in [1.03, 1.012] {
        for micros in [100, 50, 25] {
            fixture::windows(
                stretch,
                micros as f64 * 1e-6,
                micros * 10,
                300 / micros,
                |r| {
                    print!("{stretch},{micros}");
                    for v in r {
                        print!(",{v:.15e}");
                    }
                    println!();
                },
            );
        }
    }
}
