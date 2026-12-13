//! Direct timing target for verify-performance.cjs. Build this example for
//! both targets. No clock, exported benchmark API or flags in the solver.
use fall_runner::Scenario;

/// Resolve the actual UI input, including its nonuniform segment lengths.
/// Keep even the initial force evaluation outside the measured interval.
fn prepare(input: Scenario) -> impl FnOnce() -> f64 {
    let mut rig = input.build().unwrap();
    let dt = input.run.step_s;
    let steps = (input.run.duration_s / dt).round() as usize;
    assert_eq!(input.run.settle_s, 0.0);
    assert!((dt * steps as f64 - input.run.duration_s).abs() < 1e-12);
    let climber = rig.route.last().unwrap().1;
    let gravity = rig.gravity;
    rig.world.step(0.0, gravity, |_| Ok(())).unwrap();
    move || {
        for _ in 0..steps {
            rig.world.step(dt, gravity, |_| Ok(())).unwrap();
        }
        // Check the final height against the independent recorded UI run.
        rig.world.attachment_state(climber).unwrap().position_m.y
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let json = std::io::read_to_string(std::io::stdin()).unwrap();
    for _ in 0..4 {
        let run = prepare(serde_json::from_str(&json).unwrap());
        let start = std::time::Instant::now();
        let height = run();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        println!("{ms} {height}");
    }
    // Measure the additional work of the ordinary recorder separately,
    // before native compression, HTTP progress updates and file transfer.
    let (mut run, _) =
        fall_runner::FallRun::start(serde_json::from_str(&json).unwrap(), None).unwrap();
    let mut frames = 1;
    let start = std::time::Instant::now();
    while run.running() {
        let batch = run.advance(fall_runner::MAX_STEPS, || false).unwrap();
        frames += batch.frames.len();
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(run.status()["outcome"], "completed");
    println!("{ms} {frames}");
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;

    // Keep a single fresh world between the untimed preparation and timed
    // loop. The page measures elapsed time around exactly one Wasm call.
    thread_local! {
        static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
        static NEXT: RefCell<Option<Box<dyn FnOnce() -> f64>>> = const { RefCell::new(None) };
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn bench_input(size: usize) -> *mut u8 {
        INPUT.with_borrow_mut(|bytes| {
            bytes.resize(size, 0);
            bytes.as_mut_ptr()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn bench_prepare() {
        let run = super::prepare(INPUT.with_borrow(|bytes| serde_json::from_slice(bytes).unwrap()));
        NEXT.set(Some(Box::new(run)));
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn bench_run() -> f64 {
        NEXT.take().unwrap()()
    }
}
