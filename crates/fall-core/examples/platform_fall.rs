//! Native/Wasm comparison on the same release. The offline hosts supply the
//! validated fixture and own timing, output copying and storage.
#[path = "fixtures/fall_observables.rs"]
mod fall_observables;
#[path = "fixtures/resolved_scenario.rs"]
mod resolved_scenario;

use fall_core::vec3::Vec3;
use fall_core::world::{BodyId, RopePathId, SlingId, World};
use fall_observables::{climber_force, intervals};
use std::cell::RefCell;

struct Fall {
    world: World,
    gravity: Vec3,
    path: RopePathId,
    climber: BodyId,
    belayer: BodyId,
    slings: Vec<SlingId>,
    dt: f64,
    stride: usize,
    frames: usize,
    output: Vec<f64>,
}

impl Fall {
    fn new(input: &str) -> Self {
        let scene = resolved_scenario::read(input);
        assert_eq!(scene.planes.len(), 2);
        assert_eq!(scene.attachments.len(), 7);
        assert_eq!(scene.run.force_average_s, 0.05);
        let mut world = scene.world;
        let climber = world.named_attachment("climber").unwrap().body_id();
        let belayer = world.named_attachment("belayer").unwrap().body_id();
        world.step(0.0, scene.gravity, |_| Ok(())).unwrap();
        let dt = scene.run.step_s;
        Self {
            world,
            gravity: scene.gravity,
            path: scene.path,
            climber,
            belayer,
            slings: scene.slings.into_iter().map(Option::unwrap).collect(),
            dt,
            stride: intervals(scene.run.capture_interval_s, dt),
            frames: intervals(scene.run.duration_s, scene.run.capture_interval_s) + 1,
            output: Vec::new(),
        }
    }

    fn sample(&mut self, step: usize, force: f64, bolt_impulses: &[Vec3]) {
        self.output.push(step as f64 * self.dt);
        for id in [self.climber, self.belayer] {
            let p = self.world.body(id).unwrap().centre.position_m;
            self.output.extend([p.x, p.y, p.z]);
        }
        self.output.push(force);
        let window = self.stride as f64 * self.dt;
        for (i, impulse) in bolt_impulses.iter().enumerate() {
            let guide = self.world.guide_sample(self.path, i).unwrap();
            let p = self
                .world
                .attachment_state(guide.attachment)
                .unwrap()
                .position_m;
            self.output.extend([
                p.x,
                p.y,
                p.z,
                guide.rope_force_n().length_and_direction().0,
                impulse.length_and_direction().0 / window,
            ]);
        }
    }

    /// An independent observed run locates the first two turns and the raw
    /// peak at solver cadence, and copies a physical frame every millisecond.
    fn capture(&mut self) {
        let mut impulses = vec![Vec3::ZERO; self.slings.len()];
        let initial_force = climber_force(&self.world, self.climber, self.gravity);
        self.sample(0, initial_force, &impulses);
        let mut peak = [0.0, initial_force];
        let mut turns = Vec::new();
        let mut last_vy = self.world.body(self.climber).unwrap().centre.velocity_m_s.y;
        for step in 1..=(self.frames - 1) * self.stride {
            self.world.step(self.dt, self.gravity, |_| Ok(())).unwrap();
            let body = self.world.body(self.climber).unwrap().centre;
            let vy = body.velocity_m_s.y;
            let t = step as f64 * self.dt;
            for (impulse, &id) in impulses.iter_mut().zip(&self.slings) {
                *impulse = *impulse + self.world.sling(id).unwrap().load.impulse_on_a_n_s;
            }
            let observing_catch = turns.len() < 2;
            if (turns.is_empty() && last_vy < 0.0 && vy >= 0.0)
                || (turns.len() == 1 && last_vy > 0.0 && vy <= 0.0)
            {
                turns.push([t, body.position_m.y]);
            }
            last_vy = vy;
            let frame = step % self.stride == 0;
            if observing_catch || frame {
                let force = climber_force(&self.world, self.climber, self.gravity);
                if observing_catch && force > peak[1] {
                    peak = [t, force];
                }
                if frame {
                    self.sample(step, force, &impulses);
                    impulses.fill(Vec3::ZERO);
                }
            }
        }
        assert_eq!(turns.len(), 2);
        self.output.extend(peak);
        self.output.extend(turns.into_iter().flatten());
    }
}

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static FALL: RefCell<Option<Fall>> = const { RefCell::new(None) };
}

/// Reserve bytes for the resolved UTF-8 input of this trusted offline fixture.
#[unsafe(no_mangle)]
pub extern "C" fn bench_input(bytes: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|v| {
        v.resize(bytes, 0);
        v.as_mut_ptr()
    })
}

/// Reset from exactly the same bytes before each measured or observed run.
#[unsafe(no_mangle)]
pub extern "C" fn bench_reset() {
    INPUT.with_borrow(|v| FALL.set(Some(Fall::new(std::str::from_utf8(v).unwrap()))));
}

/// Only World::step runs inside the timed loop. The returned height lets the
/// host check that this pass reached exactly the final state seen in capture.
#[unsafe(no_mangle)]
pub extern "C" fn bench_integrate() -> f64 {
    FALL.with_borrow_mut(|run| {
        let r = run.as_mut().unwrap();
        for _ in 0..(r.frames - 1) * r.stride {
            r.world.step(r.dt, r.gravity, |_| Ok(())).unwrap();
        }
        r.world.body(r.climber).unwrap().centre.position_m.y
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bench_capture() -> usize {
    FALL.with_borrow_mut(|run| {
        let r = run.as_mut().unwrap();
        r.capture();
        r.output.len()
    })
}

/// The returned doubles remain available until the next reset.
#[unsafe(no_mangle)]
pub extern "C" fn bench_output() -> *const f64 {
    FALL.with_borrow(|run| run.as_ref().unwrap().output.as_ptr())
}
