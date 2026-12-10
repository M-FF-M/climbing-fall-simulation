use std::f64::consts::FRAC_PI_2;

use fall_core::sls::StandardLinearSolid;
use fall_core::vec3::Vec3;
use fall_core::world::{
    Attachment, GuideFriction, GuidePassage, Plane, PointState, RopeId, RopePathId, StepError,
    World,
};

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const MASS: f64 = 0.064; // each 1 m span initially weighs 64 g
const H: f64 = 0.001;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 5e-12, "{a} vs {b}");
}

fn friction() -> GuideFriction {
    // At 90 degrees static contact sustains twice the lower pull, and the
    // kinetic friction force equals one quarter of that lower pull.
    GuideFriction::new(2.0_f64.ln() / FRAC_PI_2, 1.25_f64.ln() / FRAC_PI_2).unwrap()
}

struct Rig {
    w: World,
    at: [Attachment; 3],
    spans: [RopeId; 2],
    path: RopePathId,
}

impl Rig {
    fn new(left_m: f64, right: Vec3, boost: Option<Vec3>) -> Self {
        let mut w = World::new();
        let at = [-X * left_m, Vec3::ZERO, right].map(|p| match boost {
            None => w.add_fixed(p).centre(),
            Some(v) => w.add_moving(1.0, p, v).centre(),
        });
        let spans = [0, 1].map(|i| {
            let law = StandardLinearSolid::from_compliance(1.0 / 800.0, 1.0, 0.05);
            w.add_straight_rope([at[i], at[i + 1]], 1.0, MASS, 1, law)
                .unwrap()
        });
        let path = w.add_rope_path(&spans).unwrap();
        w.set_guide_friction(path, 0, friction()).unwrap();
        Self { w, at, spans, path }
    }

    fn state(&self) -> GuidePassage {
        self.w.rope_path(self.path).unwrap().passage(0).unwrap()
    }

    fn step(&mut self, h: f64) {
        self.w.step(h, Vec3::ZERO, |_| Ok(())).unwrap();
    }

    // The current step uses the initial forces. These positions set the
    // geometry for sampling a new pair of pulls at the next step boundary.
    fn place_ends(&mut self, left_m: f64, right_m: f64) {
        self.w
            .step(H, Vec3::ZERO, |f| {
                for (at, p) in [(self.at[0], -X * left_m), (self.at[2], Y * right_m)] {
                    f.prescribe_support(
                        at,
                        PointState {
                            position_m: p,
                            velocity_m_s: Vec3::ZERO,
                        },
                    )?;
                }
                Ok(())
            })
            .unwrap();
    }

    fn check_material(&self) {
        let q = self.state().paid_through_m;
        for (span, change) in self.spans.into_iter().zip([-q, q]) {
            let cell = self.w.segment_sample(span, 0).unwrap();
            near(cell.rest_length_m, 1.0 + change);
            near(cell.mass_kg, MASS * (1.0 + change));
        }
    }
}

#[test]
fn each_guide_has_its_own_validated_coefficients() {
    for (s, k) in [
        (f64::INFINITY, 0.0),
        (0.1, f64::NAN),
        (0.1, -0.1),
        (0.1, 0.2),
    ] {
        assert!(GuideFriction::new(s, k).is_none());
    }
    assert_eq!(GuideFriction::new(0.0, 0.0), Some(GuideFriction::default()));
    let mut w = World::new();
    let at = [-X * 1.125, Vec3::ZERO, Y * 1.1875, Y * 1.1875 + X * 1.125]
        .map(|p| w.add_fixed(p).centre());
    let spans = [0, 1, 2].map(|i| {
        w.add_straight_rope(
            [at[i], at[i + 1]],
            1.0,
            MASS,
            1,
            StandardLinearSolid::from_compliance(1.0 / 800.0, 1.0, 0.05),
        )
        .unwrap()
    });
    let id = w.add_rope_path(&spans).unwrap();
    assert!(w.set_guide_friction(id, 2, friction()).is_none());
    w.set_guide_friction(id, 0, friction()).unwrap();
    w.step(H, Vec3::ZERO, |_| Ok(())).unwrap();
    let path = w.rope_path(id).unwrap();
    assert_eq!(path.passage(0).unwrap(), GuidePassage::default());
    let other = path.passage(1).unwrap();
    assert!(other.speed_m_s < 0.0);
    assert_eq!(other.friction_loss_j, 0.0);
}

#[test]
fn static_capstan_bound_holds_in_both_directions_including_equality() {
    for sign in [-1.0, 1.0] {
        for high in [1.12499, 1.125, 1.12501] {
            let (left, right) = if sign > 0.0 {
                (1.0625, high)
            } else {
                (high, 1.0625)
            };
            let mut r = Rig::new(left, Y * right, None);
            r.step(H);
            let state = r.state();
            if high <= 1.125 {
                assert_eq!(state, GuidePassage::default());
            } else {
                assert!(sign * state.speed_m_s > 0.0 && state.friction_loss_j > 0.0);
            }
        }
    }
    // Doubling the wrap squares the admissible tension ratio, from 2 to 4.
    let mut folded = Rig::new(1.0625, -X * 1.1875, None);
    folded.step(H);
    assert_eq!(folded.state(), GuidePassage::default()); // 150 N against 50 N
}

#[test]
fn a_subthreshold_pull_can_sustain_motion_after_breakaway() {
    let mut held = Rig::new(1.125, Y * 1.1875, None);
    held.step(H);
    assert_eq!(held.state(), GuidePassage::default());
    // Apply the same 100/150 N loads to a rope already moving to the right.
    let mut moving = Rig::new(1.0625, Y * 1.1875, None);
    let q1 = 0.5 * (100.0 - 12.5) * H * H / (MASS * 1.125);
    moving.place_ends(1.125 * (1.0 - q1), 1.1875 * (1.0 + q1));
    let initial = moving.state();
    moving.step(H);
    let gain = (50.0 - 25.0) * H / (MASS * (1.125 + 1.1875) * 0.5);
    near(moving.state().speed_m_s - initial.speed_m_s, gain);
}

#[test]
fn sliding_work_balances_the_frozen_tension_work_and_change_in_kinetic_energy() {
    let mut r = Rig::new(1.0625, Y * 1.1875, None); // 50 and 150 N
    r.step(H);
    let s = r.state();
    let stretch = 1.125;
    let surface_speed = (100.0 - 12.5) * H / MASS;
    near(s.speed_m_s, surface_speed / stretch);
    near(s.paid_through_m, 0.5 * s.speed_m_s * H);
    let distance = stretch * s.paid_through_m;
    near(s.friction_loss_j, 12.5 * distance);
    near(
        100.0 * distance - s.friction_loss_j,
        0.5 * MASS * surface_speed.powi(2),
    );
    r.check_material();
}

#[test]
fn an_opposing_pull_stops_and_reverses_the_rope_within_one_step() {
    let mut r = Rig::new(1.0625, Y * 1.1875, None);
    r.place_ends(1.25, 1.04);
    let initial = r.state();
    let [a, b] = r.w.guide_sample(r.path, 0).unwrap().strands;
    let drive = b.tension_n - a.tension_n;
    let drag = b.tension_n * 0.25;
    let stretch = a.stretch_ratio.midpoint(b.stretch_ratio);
    let stop = initial.speed_m_s * MASS * stretch / (drag - drive);
    assert!(0.0 < stop && stop < H);
    let out = 0.5 * initial.speed_m_s * stop;
    let u = (drive + drag) * (H - stop) / (MASS * stretch);
    let back = 0.5 * u * (H - stop);
    r.step(H);
    let end = r.state();
    near(end.speed_m_s, u);
    near(end.paid_through_m - initial.paid_through_m, out + back);
    let heat = end.friction_loss_j - initial.friction_loss_j;
    near(heat, drag * stretch * (out - back));
    assert!(heat > drag * stretch * (out + back).abs());
    near(
        drive * stretch * (out + back) - heat,
        0.5 * MASS * stretch.powi(2) * (u.powi(2) - initial.speed_m_s.powi(2)),
    );
    r.check_material();
}

#[test]
fn sliding_stops_at_equal_tensions_and_stays_stuck() {
    let mut r = Rig::new(1.0625, Y * 1.1875, None);
    let q1 = 0.5 * (100.0 - 12.5) * H * H / (MASS * 1.125);
    r.place_ends(1.125 * (1.0 - q1), 1.125 * (1.0 + q1));
    let initial = r.state();
    let speed = initial.speed_m_s * 1.125;
    r.step(0.01); // enough time for the kinetic drag of 25 N to arrest the rope
    let end = r.state();
    assert_eq!(end.speed_m_s, 0.0);
    near(
        end.friction_loss_j - initial.friction_loss_j,
        0.5 * MASS * speed.powi(2),
    );
    assert!(end.paid_through_m > initial.paid_through_m);
    r.step(0.01);
    assert_eq!(end, r.state());
}

#[test]
fn slack_strand_or_straight_route_has_frictionless_passage() {
    for (left, right) in [(1.0625, X * 1.1875), (0.99, Y * 1.1875), (1.1875, Y * 0.99)] {
        let mut with = Rig::new(left, right, None);
        let mut without = Rig::new(left, right, None);
        without
            .w
            .set_guide_friction(without.path, 0, GuideFriction::default())
            .unwrap();
        with.step(H);
        without.step(H);
        assert_eq!(with.state(), without.state());
        assert_ne!(with.state().speed_m_s, 0.0);
    }
    let mut r = Rig::new(1.0625, Y * 1.1875, None);
    r.place_ends(0.8, 0.9);
    let flowing = r.state();
    r.step(H);
    assert_eq!(r.state().speed_m_s, flowing.speed_m_s);
    assert_eq!(r.state().friction_loss_j, flowing.friction_loss_j);
    near(
        r.state().paid_through_m - flowing.paid_through_m,
        flowing.speed_m_s * H,
    );
}

#[test]
fn a_freely_accelerating_guide_has_the_same_work_in_two_inertial_frames() {
    let boost = Vec3::new(2.0, -3.0, 4.0);
    let mut a = Rig::new(1.0625, Y * 1.1875, Some(Vec3::ZERO));
    let mut b = Rig::new(1.0625, Y * 1.1875, Some(boost));
    for i in 1..=15 {
        let at = a.at[1].body_id();
        let sample = a.w.guide_sample(a.path, 0).unwrap();
        a.step(H);
        b.step(H);
        let guide = a.w.body(at).unwrap();
        near(
            (guide.applied_force_n - sample.rope_force_n())
                .length_and_direction()
                .0,
            0.0,
        );
        assert_ne!(guide.centre.velocity_m_s, Vec3::ZERO);
        let shift =
            b.w.body(b.at[1].body_id()).unwrap().centre.position_m - guide.centre.position_m;
        near(
            (shift - boost * (H * f64::from(i)))
                .length_and_direction()
                .0,
            0.0,
        );
        near(a.state().speed_m_s, b.state().speed_m_s);
        near(a.state().paid_through_m, b.state().paid_through_m);
        near(a.state().friction_loss_j, b.state().friction_loss_j);
    }
    assert!(a.state().friction_loss_j > 0.0);
}

#[test]
fn a_midstep_contact_uses_the_accelerating_material_coordinate() {
    let mut r = Rig::new(1.0625, Y * 1.1875, None);
    r.w.add_plane(Plane::new(-Y, Y).unwrap());
    r.w.add_moving(1.0, -Y * (1.0 - H / 2.0), -Y);
    r.step(H);
    near(r.w.constraint_events()[0].offset_s, H / 2.0);
    // Starting from rest at constant acceleration gives q(h/2) = q(h)/4.
    let strain = 1.0625 / (1.0 - 0.25 * r.state().paid_through_m) - 1.0;
    let z = 0.0625 + (strain - 0.0625) * (-(-H / (2.0 * 0.05)).exp_m1());
    near(
        r.w.segment_sample(r.spans[0], 0)
            .unwrap()
            .history
            .retarded_strain(),
        z,
    );
}

#[test]
fn impacts_before_and_after_a_turn_see_the_correct_material_excursion() {
    for event in [0.0002, 0.0008] {
        let mut with = Rig::new(1.0625, Y * 1.1875, None);
        let mut without = Rig::new(1.0625, Y * 1.1875, None);
        with.w.add_plane(Plane::new(-Y, Y).unwrap());
        with.w.add_moving(1.0, -Y * (1.0 - H - event), -Y);
        for r in [&mut with, &mut without] {
            r.place_ends(1.25, 1.04);
        }
        let [a, b] = with.w.guide_sample(with.path, 0).unwrap().strands;
        let initial = with.state();
        let drive = b.tension_n - a.tension_n;
        let inertia = MASS * a.stretch_ratio.midpoint(b.stretch_ratio);
        let drag = b.tension_n * 0.25;
        let stop = initial.speed_m_s * inertia / (drag - drive);
        assert!(0.0002 < stop && stop < 0.0008);
        let before = event.min(stop);
        let after = event - before;
        let incoming =
            initial.speed_m_s * before + 0.5 * (drive - drag) / inertia * before * before;
        let returned = 0.5 * (drive + drag) / inertia * after * after;
        let at_event = 1.25 / (1.0 - initial.paid_through_m - incoming - returned) - 1.0;
        with.step(H);
        without.step(H);
        near(with.w.constraint_events()[0].offset_s, event);
        let z = |r: &Rig| {
            r.w.segment_sample(r.spans[0], 0)
                .unwrap()
                .history
                .retarded_strain()
        };
        // The extra material update at impact replaces the initial SLS
        // driving strain by the instantaneous strain for the remaining time.
        near(
            z(&with) - z(&without),
            (at_event - (a.stretch_ratio - 1.0)) * (-(-(H - event) / 0.05).exp_m1()),
        );
    }
}

#[test]
fn a_rejected_transfer_discards_friction_work_and_can_be_retried() {
    let mut r = Rig::new(1.0625, Y * 1.1875, None);
    let mut control = Rig::new(1.0625, Y * 1.1875, None);
    r.step(H);
    control.step(H);
    let original = r.state();
    assert_eq!(
        r.w.step(0.2, Vec3::ZERO, |_| Ok(())),
        Err(StepError::UnresolvedRopePassage)
    );
    r.step(0.0);
    assert_eq!(original, r.state());
    r.step(H);
    control.step(H);
    assert_eq!(control.state(), r.state());
    r.check_material();
}
